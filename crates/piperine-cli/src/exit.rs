//! `CliExit`: how a command ends (spec "Exit codes": Cargo's and clap's convention).

/// The outcome of a command, as the process reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliExit {
    /// The command did what it was asked: 0.
    Done,
    /// The design, the run or a test failed: 1.
    Failed,
    /// The command line is wrong: 2.
    Usage,
    /// An interrupt stopped the run, and what it made was written: 130, as a shell names a process ended by `SIGINT`.
    Interrupted,
    /// The code of an external command (`piperine-<name>`), passed on as it is.
    Code(i32),
}

impl CliExit {
    /// The process exit code.
    pub fn code(&self) -> i32 {
        match self {
            CliExit::Done => 0,
            CliExit::Failed => 1,
            CliExit::Usage => 2,
            CliExit::Interrupted => 130,
            CliExit::Code(code) => *code,
        }
    }
}
