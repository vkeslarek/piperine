//! `TestCommand`: `piperine test`. Every run of the project, or the runs
//! named, is executed and judged by its `checks` records: a `PASS` or `FAIL` line each, the
//! failing records under a `FAIL`, then one `targets:` line with the margins (which are no
//! check and never fail a run), no table and no other record, then the count line. A run that called `fatal` is
//! `FAIL <name> (fatal at <t>: <msg>)`. A run with a batch key is judged by `BatchCommand`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Resolution, Batch, CancelToken, FastReport, Failure, Project, RunSpec, Session, Verdict};
use piperine_transpile::Settings;

use crate::cli::Out;
use crate::commands::batch::BatchCommand;
use crate::commands::run::RunCommand;
use crate::commands::{Locate, Select, Warnings};
use crate::exit::CliExit;
use crate::interrupt::Interrupt;
use crate::render::batch::BatchLines;
use crate::render::diagnostic::DiagnosticReport;
use crate::render::record::RecordLine;

/// `piperine test`: the project and the runs named (all when none).
pub struct TestCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// Run names; an empty list selects all runs.
    pub runs: Vec<String>,
    /// Treat every warning as an error.
    pub deny_warnings: bool,
}

impl TestCommand {
    /// Exit 0 when every run passed (and when there is none), 1 when a run failed or did not
    /// run, 2 for a run name that is none, 130 when an interrupt stopped the runs: the one that was going is not judged and
    /// those after it are not run.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let selected = Locate::package(self.project.as_deref(), self.resolution).and_then(|project| Select::runs(&project, &self.runs).map(|specs| (project, specs)));
        let (mut project, specs) = match selected {
            Ok(found) => found,
            Err(failure) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = DiagnosticReport::write(&failure, err);
                return if matches!(failure, Failure::NoRun { .. }) { CliExit::Usage } else { CliExit::Failed };
            }
        };
        project.set_deny_warnings(self.deny_warnings);
        let interrupt = match Interrupt::handled() {
            Ok(interrupt) => interrupt,
            Err(failure) => {
                let _ = DiagnosticReport::write(&failure, err);
                return CliExit::Failed;
            }
        };
        let _watched = interrupt.watch();
        let count = match self.run_each(&project, &specs, &interrupt.token(), out, err) {
            Ok(count) => count,
            Err(exit) => return exit,
        };
        if let Err(error) = Self::print(out, count.summary(specs.len()).as_bytes()) {
            let _ = writeln!(err, "error: cannot write to standard output: {error}");
            return CliExit::Failed;
        }
        count.exit()
    }

    /// Runs and judges each of `specs` in order until `stop` is cancelled. `Err` is an exit that ends the command with
    /// no summary.
    fn run_each(&self, project: &Project, specs: &[RunSpec], stop: &CancelToken, out: &Out, err: &mut dyn Write) -> Result<RunCount, CliExit> {
        let settings = Settings::from_environment().map_err(|e| Failure::Backend(e.to_string()));
        let mut count = RunCount::default();
        for spec in specs {
            if stop.is_cancelled() {
                count.stopped = Some(None);
                break;
            }
            let spec = Self::without_outputs(spec, stop.clone());
            match Self::run_one(project, &spec, &settings, stop, out, err)? {
                TestRunEnd::Judged(true) => count.passed += 1,
                TestRunEnd::Judged(false) => count.failed += 1,
                TestRunEnd::Interrupted => {
                    count.stopped = Some(Some(spec.name.clone()));
                    break;
                }
            }
        }
        Ok(count)
    }

    /// Runs and judges one run, and prints what was judged.
    fn run_one(project: &Project, spec: &RunSpec, settings: &Result<Settings, Failure>, stop: &CancelToken, out: &Out, err: &mut dyn Write) -> Result<TestRunEnd, CliExit> {
        // a run whose batch keys or settings are at fault is reported below, as a run that did not run
        if let (Ok(Some(batch)), Ok(settings)) = (Batch::of(spec), settings) {
            let command = BatchCommand { project, spec, batch: &batch, settings, base: project.directory(), judge: true, cancel: Some(stop.clone()), standard: out };
            return Ok(match command.run(out, err) {
                CliExit::Done => TestRunEnd::Judged(true),
                CliExit::Interrupted => TestRunEnd::Interrupted,
                _ => TestRunEnd::Judged(false),
            });
        }
        let verdict = settings.as_ref().map_err(|e| Failure::Backend(e.to_string())).and_then(|settings| Self::judge(project, spec, settings, err));
        let (held, text) = match verdict {
            Ok(verdict) => (verdict.fatal().is_none() && verdict.passed(), Self::judged_lines(spec, &verdict)),
            // a run the interrupt stopped, or whose build it ended, has no verdict
            Err(_) if stop.is_cancelled() => return Ok(TestRunEnd::Interrupted),
            Err(failure) => {
                let _ = DiagnosticReport::write(&failure, err);
                (false, format!("FAIL {} (did not run)\n", spec.name).into_bytes())
            }
        };
        if let Err(error) = Self::print(out, &text) {
            let _ = writeln!(err, "error: cannot write to standard output: {error}");
            return Err(CliExit::Failed);
        }
        Ok(TestRunEnd::Judged(held))
    }

    /// What `test` prints of a run that was judged: its `PASS` or `FAIL` line, the records that failed and the margins
    /// of its targets.
    fn judged_lines(spec: &RunSpec, verdict: &Verdict) -> Vec<u8> {
        let fast = RunCommand::fast_label(spec);
        let mut text = Vec::new();
        let _ = if let Some(fatal) = verdict.fatal() {
            writeln!(text, "FAIL {} ({}){fast}", spec.name, RunCommand::fatal_line(fatal))
        } else if verdict.passed() {
            writeln!(text, "PASS {} ({} checks){fast}", spec.name, verdict.checks())
        } else {
            writeln!(text, "FAIL {} ({} of {} checks failed){fast}", spec.name, verdict.failed().len(), verdict.checks())
        };
        // a verdict that passed has no failed record
        for record in verdict.failed() {
            let _ = RecordLine::write(record, &mut text);
        }
        // HII-16 AC 2: a target only informs, whatever its sign (decision X3)
        let margins: Vec<(String, f64)> = verdict.targets().iter().map(|target| (target.label(), target.margin)).collect();
        if !margins.is_empty() {
            let _ = writeln!(text, "  {}", BatchLines::targets(&margins));
        }
        text
    }

    /// Writes and flushes a verdict or summary, returning any output error.
    fn print(out: &Out, text: &[u8]) -> std::io::Result<()> {
        let mut out = out.borrow_mut();
        out.write_all(text)?;
        out.flush()
    }

    /// `spec` as it is judged: its own output keys do not apply, so no file is written, and the stream filter is cleared
    /// so that every check reaches the verdict.
    fn without_outputs(spec: &RunSpec, stop: CancelToken) -> RunSpec {
        let mut spec = spec.clone();
        spec.options.cancel = Some(stop);
        spec.csv = None;
        spec.records = None;
        spec.plot = None;
        spec.raw = None;
        spec.streams = Vec::new();
        spec
    }

    /// One run executed and judged.
    fn judge(project: &Project, spec: &RunSpec, settings: &Settings, err: &mut dyn Write) -> Result<Verdict, Failure> {
        Batch::of(spec)?;
        let mut session = Session::open_announced(project, spec, settings, &mut |top, step| RunCommand::announce(err, &spec.name, top, step, settings))?;
        Warnings::write(session.warnings(), err);
        let mut verdict = Verdict::new();
        let ran = session.run(&mut verdict);
        // a `fatal` ends the run with a verdict of its own; any other failure is a run that did not run
        if verdict.fatal().is_none() {
            ran?;
        }
        if let Some(warning) = session.outcome().fast.as_ref().and_then(FastReport::warning) {
            // a closed standard error leaves nothing to tell
            let _ = writeln!(err, "warning: run `{}`: {warning}", spec.name);
        }
        Ok(verdict)
    }
}

/// How one run of `test` ended.
enum TestRunEnd {
    /// It was judged, and whether it passed.
    Judged(bool),
    /// An interrupt stopped it before its verdict.
    Interrupted,
}

/// The runs of `test` counted so far.
#[derive(Default)]
struct RunCount {
    /// The runs that passed.
    passed: usize,
    /// The runs that failed or did not run.
    failed: usize,
    /// `Some` when an interrupt stopped the command, with the run it cut, if it cut one.
    stopped: Option<Option<String>>,
}

impl RunCount {
    /// The last lines of the command, for `total` runs selected.
    fn summary(&self, total: usize) -> String {
        let (passed, failed) = (self.passed, self.failed);
        match &self.stopped {
            None => format!("{total} runs, {passed} passed, {failed} failed\n"),
            Some(running) => {
                // the run the interrupt cut is named above and counted apart from those that never began
                let (cut, stopped) = running.as_ref().map_or_else(|| (String::new(), 0), |name| (format!("interrupted: run `{name}` has no verdict\n"), 1));
                let not_run = total - passed - failed - stopped;
                format!("{cut}{total} runs, {passed} passed, {failed} failed, {stopped} interrupted, {not_run} not run\n")
            }
        }
    }

    /// The exit of the command.
    fn exit(&self) -> CliExit {
        match self.stopped {
            Some(_) => CliExit::Interrupted,
            None if self.failed == 0 => CliExit::Done,
            None => CliExit::Failed,
        }
    }
}
