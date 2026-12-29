//! `ListCommand`: `piperine --list`, the built-in commands and the external ones.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::PathBuf;

use piperine_api::Failure;

use crate::cli::{Cli, Out};
use crate::commands::external::ExternalPrograms;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine --list`.
pub struct ListCommand;

impl ListCommand {
    /// Prints every command.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let written = self.write(&path, &mut *out.borrow_mut());
        match written {
            Ok(()) => CliExit::Done,
            Err(error) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = DiagnosticReport::write(&Failure::Io { path: PathBuf::from("standard output"), error }, err);
                CliExit::Failed
            }
        }
    }

    /// The built-in commands as `--help` orders them, each with its line of help, then the programs `path` gives but those
    /// a built-in command shadows, which cannot be run by their name.
    fn write(&self, path: &OsStr, out: &mut dyn Write) -> io::Result<()> {
        let tree = Cli::command();
        let width = tree.get_subcommands().map(|command| command.get_name().len()).max().unwrap_or(0);
        for command in tree.get_subcommands() {
            let about = command.get_about().map(ToString::to_string).unwrap_or_default();
            writeln!(out, "{:width$}  {about}", command.get_name())?;
        }
        for name in ExternalPrograms::names(path).into_iter().filter(|name| tree.find_subcommand(name).is_none()) {
            writeln!(out, "{name}  (piperine-{name})")?;
        }
        out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_commands_come_first_in_help_order() {
        let mut out = Vec::new();
        // no directory, so no external command
        ListCommand.write(OsStr::new(""), &mut out).expect("a vector takes writes");
        let text = String::from_utf8(out).expect("text");
        let names: Vec<&str> = text.lines().filter_map(|line| line.split_whitespace().next()).collect();
        assert_eq!(names, ["check", "build", "run", "test", "new", "clean", "fmt", "info", "add", "remove", "tree", "update", "repl", "abi-check", "py"], "{text}");
        assert!(text.lines().any(|line| line.starts_with("clean ") && line.ends_with("Remove the project's target directory")), "{text}");
    }
}
