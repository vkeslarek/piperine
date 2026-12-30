//! `RunStatus` and `RunSummary`: what a run says of itself while a person waits for it, and after. A host draws the
//! status where a person sees it (the command: standard error, when it is a terminal) and the summary after the run; the
//! words are here.

use piperine_transpile::OwnLinkerReason;
use std::time::{Duration, Instant};

use piperine_solver::prelude::Seconds;
use piperine_transpile::BuildStep;

use crate::compile_timing::CompileStage;
use crate::run_control::Progress;
use crate::session::Session;

/// What a run is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RunPhase {
    /// Loading, checking and elaborating the design.
    #[default]
    Checking,
    /// Building the device runtime, which the cache keeps for every design after this one.
    BuildingRuntime,
    /// Building the design.
    Compiling {
        /// The run's name.
        run: String,
        /// The top module's name.
        top: String,
        /// Why the build is linked by the compiler's own linker; `None` when the system's links it.
        own_linker: Option<OwnLinkerReason>,
    },
    /// The analysis is running.
    Running,
}

/// Where a run is.
#[derive(Debug, Default)]
pub struct RunStatus {
    phase: RunPhase,
    progress: Option<Progress>,
    /// When the build of the device runtime began, and how long it took.
    runtime_since: Option<Instant>,
    runtime: Option<Duration>,
    /// What [`BuildStep::Started`] told of the linker.
    own_linker: Option<OwnLinkerReason>,
}

impl RunStatus {
    /// The build of `run` of `top` tells `step`.
    pub fn building(&mut self, run: &str, top: &str, step: BuildStep) {
        match step {
            BuildStep::Runtime => {
                self.runtime_since.get_or_insert_with(Instant::now);
                self.phase = RunPhase::BuildingRuntime;
            }
            BuildStep::Started { own_linker } => {
                self.own_linker = own_linker;
                self.compiling(run, top);
            }
            BuildStep::Design => {
                self.runtime = self.runtime_since.map(|since| since.elapsed());
                self.compiling(run, top);
            }
        }
    }

    /// The phase of the design's own build.
    fn compiling(&mut self, run: &str, top: &str) {
        self.phase = RunPhase::Compiling { run: run.to_string(), top: top.to_string(), own_linker: self.own_linker };
    }

    /// The design is open: the analysis runs.
    pub fn running(&mut self) {
        self.phase = RunPhase::Running;
    }

    /// A transient got to `progress`.
    pub fn reach(&mut self, progress: &Progress) {
        self.progress = Some(*progress);
    }

    /// The status as one line, `elapsed` since the run was asked.
    pub fn line(&self, elapsed: Duration) -> String {
        let seconds = RunSummary::seconds(elapsed);
        match &self.phase {
            RunPhase::Checking => format!("checking, {seconds}"),
            RunPhase::BuildingRuntime => format!("building the device runtime (once for this cache), {seconds}"),
            RunPhase::Compiling { run, top, own_linker } => {
                format!("compiling run `{run}` (top {top}) with rustc{}, {seconds}", OwnLinkerReason::note(*own_linker))
            }
            RunPhase::Running => match &self.progress {
                Some(progress) => format!(
                    "running, {seconds}: {} of {}, {} steps",
                    Seconds(progress.at.time),
                    Seconds(progress.stop),
                    progress.steps
                ),
                None => format!("running, {seconds}"),
            },
        }
    }
}

/// How a run that ended went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunSummary {
    check: Duration,
    compile: Duration,
    /// The part of `compile` that built the device runtime, when this run built it.
    runtime: Option<Duration>,
    run: Duration,
    /// The accepted and rejected steps of a transient.
    steps: Option<(u64, usize)>,
}

impl RunSummary {
    /// The summary of `session`, whose open `status` followed and whose analysis took `run`.
    pub fn of(status: &RunStatus, session: &Session, run: Duration) -> RunSummary {
        let timing = session.compile_timing();
        let check = [CompileStage::Load, CompileStage::Check, CompileStage::Elaborate].into_iter().map(|stage| timing.stage(stage)).sum();
        let steps = session.outcome().statistics.as_ref().map(|counts| (counts.steps().accepted(), counts.analog().steps_rejected));
        RunSummary { check, compile: timing.total().saturating_sub(check), runtime: status.runtime, run, steps }
    }

    /// The summary as one line.
    pub fn line(&self) -> String {
        let runtime = match self.runtime {
            Some(runtime) => format!(" ({} of it the device runtime, built once for this cache)", RunSummary::seconds(runtime)),
            None => String::new(),
        };
        let steps = match self.steps {
            Some((accepted, rejected)) => format!("; {accepted} steps accepted, {rejected} rejected"),
            None => String::new(),
        };
        format!(
            "check {}, compile {}{runtime}, run {}{steps}",
            RunSummary::seconds(self.check),
            RunSummary::seconds(self.compile),
            RunSummary::seconds(self.run)
        )
    }

    /// A wait as a person reads it, in tenths of a second.
    fn seconds(duration: Duration) -> String {
        format!("{:.1} s", duration.as_secs_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run_control::Instant as RunInstant;

    #[test]
    fn a_run_says_its_phase_and_how_it_went() {
        let mut status = RunStatus::default();
        let at = Duration::from_millis(3200);
        assert_eq!(status.line(at), "checking, 3.2 s");
        status.building("step", "Step", BuildStep::Started { own_linker: None });
        assert_eq!(status.line(at), "compiling run `step` (top Step) with rustc, 3.2 s");
        status.building("step", "Step", BuildStep::Runtime);
        assert_eq!(status.line(at), "building the device runtime (once for this cache), 3.2 s");
        status.building("step", "Step", BuildStep::Design);
        assert!(status.runtime.is_some(), "the runtime's build is timed");
        status.running();
        assert_eq!(status.line(at), "running, 3.2 s");
        status.reach(&Progress { at: RunInstant { time: 32.5e-6, microstep: 0 }, stop: 100e-6, steps: 1443 });
        assert_eq!(status.line(at), "running, 3.2 s: 32.5 us of 100 us, 1443 steps");
        let second = Duration::from_secs(1);
        let summary = RunSummary { check: second, compile: second * 9, runtime: Some(second * 8), run: second * 2, steps: Some((31975, 12)) };
        assert_eq!(summary.line(), "check 1.0 s, compile 9.0 s (8.0 s of it the device runtime, built once for this cache), run 2.0 s; 31975 steps accepted, 12 rejected");
        let summary = RunSummary { runtime: None, steps: None, ..summary };
        assert_eq!(summary.line(), "check 1.0 s, compile 9.0 s, run 2.0 s");
    }
}
