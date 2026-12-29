//! `CheckCommand`: `piperine check`. Every stage before the design is built, for every run;
//! the `ok` line, or every diagnostic of every run and exit 1.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Project, Resolution};

use crate::cli::Out;
use crate::commands::{Locate, Warnings};
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine check`: the project, or a lone file.
pub struct CheckCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// Single source file to check instead of the package.
    pub target: Option<PathBuf>,
    /// Treat every warning as an error.
    pub deny_warnings: bool,
}

impl CheckCommand {
    /// Exit 0 with `ok: <package> (<c> crates, <r> runs)` when every stage passes, else exit 1 with every diagnostic on standard error and no `ok` line (AC 3). Runs
    /// that share a source report the same diagnostic once.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let project = match &self.target {
            Some(file) => Project::file_with(file, self.resolution),
            None => Locate::package(self.project.as_deref(), self.resolution),
        };
        let checked = match project {
            Ok(mut project) => {
                project.set_deny_warnings(self.deny_warnings);
                project.check()
            }
            Err(failure) => Err(vec![failure]),
        };
        match checked {
            Ok(checked) => {
                Warnings::write(&checked.warnings, err);
                let line = format!("ok: {} ({} crates, {} runs)", checked.package, checked.crates, checked.runs);
                let mut out = out.borrow_mut();
                let wrote = writeln!(out, "{line}").and_then(|()| out.flush());
                match wrote {
                    Ok(()) => CliExit::Done,
                    Err(error) => {
                        let _ = writeln!(err, "error: cannot write to standard output: {error}");
                        CliExit::Failed
                    }
                }
            }
            Err(failures) => {
                let mut seen: Vec<Vec<u8>> = Vec::new();
                for failure in &failures {
                    let mut text = Vec::new();
                    // a vector takes every write
                    let _ = DiagnosticReport::write(failure, &mut text);
                    if !seen.contains(&text) {
                        // a closed standard error leaves nothing to tell; the command fails either way
                        let _ = err.write_all(&text);
                        seen.push(text);
                    }
                }
                CliExit::Failed
            }
        }
    }
}
