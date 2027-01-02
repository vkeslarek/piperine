//! `ProjectCheck`: one check of a whole project (`Project::check`). It gathers what every run finds, and keeps each design
//! it reads in the project it hands over, so that a run after the check reads no file again.

use std::sync::Arc;

use piperine_ir::Ir;
use piperine_language::pom::Design;
use piperine_language::types::Types;
use piperine_plan::CircuitFault;

use crate::circuit_report::{CircuitFaultText, DesignFaults};
use crate::failure::Failure;
use crate::project::{Checked, Project, Reading};
use crate::request::{RequestOverrides, RunSpec};
use crate::session::Session;

/// What a check of one project has found so far.
pub(crate) struct ProjectCheck<'p> {
    /// The project checked.
    project: &'p Project,
    /// The project handed over, which holds each design read: once for each bench.
    read: Project,
    /// Every warning found, each once.
    warnings: Vec<String>,
    /// Every failure found.
    failures: Vec<Failure>,
    /// The islands with no path to `gnd`, which warn.
    islands: Vec<CircuitFault>,
}

impl<'p> ProjectCheck<'p> {
    /// The check of `project`, which starts at the faults of its run table.
    pub(crate) fn of(project: &'p Project) -> ProjectCheck<'p> {
        ProjectCheck { project, read: project.clone(), warnings: Vec::new(), failures: project.faults(), islands: Vec::new() }
    }

    /// Every stage of the check: what it covered, or every failure.
    pub(crate) fn run(mut self) -> Result<Checked, Vec<Failure>> {
        let mut covered = 0;
        if self.project.is_lone() {
            let request = RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() };
            self.elaborate(RunSpec::from_flags(self.project.name(), &request));
        } else if self.project.declared_runs().is_empty() && self.failures.is_empty() {
            self.type_library();
        } else {
            covered = self.project.declared_runs().len();
            for run in self.project.declared_runs() {
                let spec = self.project.request(Some(&run.name), &RequestOverrides::default());
                self.elaborate(spec);
            }
        }
        self.finish(covered)
    }

    /// The front end of the run `spec`, and the circuit it elaborates.
    fn elaborate(&mut self, spec: Result<RunSpec, Failure>) {
        match spec.and_then(|spec| Session::elaborate(&self.read, &spec)) {
            Ok(front) => {
                self.read.keep(front.reading);
                self.judge_circuit(&front.ir);
                for warning in front.warnings {
                    // runs that share a source find the same warning
                    if !self.warnings.contains(&warning) {
                        self.warnings.push(warning);
                    }
                }
            }
            Err(failure) => self.failures.push(failure),
        }
    }

    /// A package with no run has no top to reach: every item of it is typed (S3).
    fn type_library(&mut self) {
        let Some(graph) = self.project.package_graph() else { return };
        let design = Design::load_crates(graph.clone());
        if !design.diagnostics().is_empty() {
            self.failures.push(Failure::from_load(design));
            return;
        }
        let found = match Types::review_model(&design) {
            Ok(found) => found,
            Err(found) => {
                self.failures.push(Failure::Diagnostics { stage: "typeck", design: Box::new(design), found });
                return;
            }
        };
        match Session::warned(design, found.clone(), self.project.denies_warnings()) {
            Ok((design, rendered)) => {
                self.warnings.extend(rendered);
                self.read.keep(Reading { bench: None, design: Arc::new(design), typing_warnings: found });
            }
            Err(failure) => self.failures.push(failure),
        }
    }

    /// The faults of the circuit `ir`: a certain loop is a failure, an island a warning, or a failure when warnings are
    /// denied. Runs that share a design find a fault once.
    fn judge_circuit(&mut self, ir: &Ir) {
        let found = DesignFaults::of(ir);
        let mut errors = found.certain;
        if self.project.denies_warnings() {
            errors.extend(found.islands);
        } else {
            for island in found.islands {
                if !self.islands.contains(&island) {
                    self.islands.push(island);
                }
            }
        }
        if !errors.is_empty() {
            self.failures.push(Failure::Circuit { faults: errors });
        }
    }

    /// The failures, or what a check that found none covered over `runs` runs.
    fn finish(self, runs: usize) -> Result<Checked, Vec<Failure>> {
        if !self.failures.is_empty() {
            return Err(self.failures);
        }
        let mut warnings = self.warnings;
        warnings.extend(self.islands.iter().map(|fault| format!("warning: E0503: {}", CircuitFaultText(fault))));
        let crates = self.project.package_graph().map_or(2, |graph| graph.crates().len() + 1);
        Ok(Checked::new(self.project.name().to_string(), crates, runs, warnings, self.islands, self.read))
    }
}
