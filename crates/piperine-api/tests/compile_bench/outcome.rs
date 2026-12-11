//! What became of one case: measured, skipped over its budget, or failed; and the process that runs it.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::gate::CaseResult;
use crate::report::CompileLine;

/// What became of a case.
#[derive(Clone, Debug)]
pub enum CaseOutcome {
    /// The case ran and printed its line.
    Measured {
        /// The case's name.
        case: String,
        /// The `COMPILE` line it printed.
        line: String,
    },
    /// The case was stopped over its budget: not measured, and not passed.
    Skipped {
        /// The case's name.
        case: String,
        /// Why.
        reason: String,
    },
    /// The case did not finish: killed, or panicked.
    Failed {
        /// The case's name.
        case: String,
        /// How it ended and how far it got.
        reason: String,
    },
}

impl CaseOutcome {
    /// The case's name.
    pub fn case(&self) -> &str {
        match self {
            CaseOutcome::Measured { case, .. } | CaseOutcome::Skipped { case, .. } | CaseOutcome::Failed { case, .. } => case,
        }
    }

    /// What the gates read of the outcome.
    pub fn result(&self) -> CaseResult {
        match self {
            CaseOutcome::Measured { line, .. } => CompileLine::read(line).map_or_else(|| CaseResult::Failed(format!("the line does not read: {line}")), CaseResult::Measured),
            CaseOutcome::Skipped { reason, .. } => CaseResult::Skipped(reason.clone()),
            CaseOutcome::Failed { reason, .. } => CaseResult::Failed(reason.clone()),
        }
    }

    /// The line the outcome prints.
    pub fn line(&self) -> String {
        match self {
            CaseOutcome::Measured { line, .. } => line.clone(),
            CaseOutcome::Skipped { case, reason } => CompileLine::refused(case, "SKIPPED", reason),
            CaseOutcome::Failed { case, reason } => CompileLine::refused(case, "FAILED", reason),
        }
    }

    /// Whether the case was measured: a skipped or failed case is never a pass.
    pub fn passed(&self) -> bool {
        matches!(self, CaseOutcome::Measured { .. })
    }

    /// Whether the case failed (a skip is not a failure, and is not a pass either).
    pub fn failed(&self) -> bool {
        matches!(self, CaseOutcome::Failed { .. })
    }
}

/// A case run in a process of its own, with a wall budget.
pub struct CaseProcess {
    case: String,
    command: Command,
    budget: Duration,
}

impl CaseProcess {
    /// The process that runs `case` as this binary's `the_compile_bench_case`, within `budget_seconds`.
    pub fn new(case: &str, budget_seconds: f64) -> CaseProcess {
        let mut command = Command::new(std::env::current_exe().expect("this binary's path"));
        command.args(["--exact", "the_compile_bench_case", "--nocapture", "--test-threads=1"]).env("COMPILE_BENCH_CASE", case);
        CaseProcess { case: case.to_string(), command, budget: Duration::from_secs_f64(budget_seconds) }
    }

    /// A process that is any `command`, for a case that is not this binary's: the tests of the budget use it.
    pub fn running(case: &str, command: Command, budget_seconds: f64) -> CaseProcess {
        CaseProcess { case: case.to_string(), command, budget: Duration::from_secs_f64(budget_seconds) }
    }

    /// Runs the process: its `COMPILE` line is the outcome; the budget kills it; any other end is a failure.
    pub fn run(mut self) -> CaseOutcome {
        let started = Instant::now();
        let mut child = self.command.stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().expect("the case's process starts");
        let (sender, lines) = mpsc::channel();
        let stdout = child.stdout.take().expect("the case's output");
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        let status = loop {
            if let Some(status) = child.try_wait().expect("the case's status") {
                break Some(status);
            }
            if started.elapsed() > self.budget {
                break None;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let Some(status) = status else {
            let _ = child.kill();
            let _ = child.wait();
            return CaseOutcome::Skipped { case: self.case, reason: format!("budget: over {} s", self.budget.as_secs_f64()) };
        };
        let printed: Vec<String> = std::iter::from_fn(|| lines.recv_timeout(Duration::from_secs(2)).ok()).collect();
        self.outcome(status, &printed, started.elapsed())
    }

    /// The outcome of a process that ended with `status` after `elapsed`, having printed `printed`.
    fn outcome(self, status: std::process::ExitStatus, printed: &[String], elapsed: Duration) -> CaseOutcome {
        let line = printed.iter().find(|line| CompileLine::read(line).is_some_and(|measurement| measurement.case == self.case));
        match (status.success(), line) {
            (true, Some(line)) => CaseOutcome::Measured { case: self.case, line: line[line.find("COMPILE ").unwrap_or(0)..].to_string() },
            _ => CaseOutcome::Failed { case: self.case, reason: format!("{status} after {:.0} s", elapsed.as_secs_f64()) },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::CaseProcess;

    #[test]
    fn a_case_over_budget_is_skipped_and_not_passed() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let outcome = CaseProcess::running("flops1000", command, 0.3).run();
        assert!(!outcome.passed(), "a case over its budget is not a pass");
        assert!(!outcome.failed(), "and not a failure either: it was stopped");
        assert!(outcome.line().starts_with("COMPILE flops1000 SKIPPED (budget"), "{}", outcome.line());
    }

    #[test]
    fn a_case_that_ends_without_its_line_fails() {
        let mut command = Command::new("true");
        command.arg("--help");
        let outcome = CaseProcess::running("flops1000", command, 30.0).run();
        assert!(outcome.failed(), "{}", outcome.line());
        assert!(outcome.line().starts_with("COMPILE flops1000 FAILED"), "{}", outcome.line());
    }
}
