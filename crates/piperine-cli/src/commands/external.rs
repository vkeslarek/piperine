//! `ExternalCommand`: `piperine <name>` for a name the binary does not have, which runs the program `piperine-<name>` of
//! `PATH`.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::error::ErrorKind;
use piperine_api::{Failure, Packages};

use crate::cli::{Cli, Out};
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// The variable that names the package of the working directory to the program.
const ROOT: &str = "PIPERINE_ROOT";

/// `piperine <name> [args]`: the name and what was written after it.
pub struct ExternalCommand {
    /// The command's name.
    pub name: String,
    /// The arguments of the program.
    pub arguments: Vec<OsString>,
}

impl ExternalCommand {
    /// Runs `piperine-<name>` and exits with its code.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let Some(program) = ExternalPrograms::find(&self.name, &path) else { return self.unknown(err) };
        let mut command = Command::new(&program);
        command.args(&self.arguments);
        // outside a package there is none, also when the caller's environment has one
        match Packages::root(None) {
            Ok(root) => command.env(ROOT, root),
            Err(_) => command.env_remove(ROOT),
        };
        match command.status() {
            Ok(status) => match status.code() {
                Some(code) => CliExit::Code(code),
                None => {
                    // a closed standard error leaves nothing to tell; the command fails either way
                    let _ = writeln!(err, "error: `piperine-{}` was ended by a signal", self.name);
                    CliExit::Failed
                }
            },
            Err(error) => {
                // as above
                let _ = DiagnosticReport::write(&Failure::Io { path: program, error }, err);
                CliExit::Failed
            }
        }
    }

    /// The usage error of a name that is neither a command of the binary nor a program of `PATH`.
    fn unknown(&self, err: &mut dyn Write) -> CliExit {
        let mut tree = Cli::command();
        let built_in: Vec<&str> = tree.get_subcommands().map(clap::Command::get_name).collect();
        let message = format!("no such command: `{}`; the commands are {}", self.name, built_in.join(", "));
        let error = tree.error(ErrorKind::InvalidSubcommand, message);
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = write!(err, "{}", error.render());
        CliExit::Usage
    }
}

/// The `piperine-*` programs of `PATH`.
pub struct ExternalPrograms;

impl ExternalPrograms {
    /// What the file of an external command starts with.
    const PREFIX: &str = "piperine-";

    /// The file `piperine-<name>` (with the platform's executable suffix) in the first directory of `path` that holds it
    /// as an executable file. A name with a path separator names no command: it would leave the directory.
    pub fn find(name: &str, path: &OsStr) -> Option<PathBuf> {
        if name.is_empty() || name.chars().any(std::path::is_separator) {
            return None;
        }
        let file = format!("{}{name}{}", ExternalPrograms::PREFIX, std::env::consts::EXE_SUFFIX);
        ExternalPrograms::directories(path).map(|directory| directory.join(&file)).find(|program| ExternalPrograms::is_program(program))
    }

    /// Every command name `piperine-*` gives in `path`, once, sorted.
    pub fn names(path: &OsStr) -> Vec<String> {
        let mut names = BTreeSet::new();
        for directory in ExternalPrograms::directories(path) {
            // a directory of `PATH` that cannot be listed holds no program anyone can be told of
            let Ok(entries) = std::fs::read_dir(&directory) else { continue };
            for entry in entries.flatten() {
                let file = entry.file_name();
                let name = file
                    .to_str()
                    .and_then(|file| file.strip_prefix(ExternalPrograms::PREFIX))
                    .and_then(|file| file.strip_suffix(std::env::consts::EXE_SUFFIX))
                    .filter(|name| !name.is_empty());
                if let Some(name) = name
                    && ExternalPrograms::is_program(&entry.path())
                {
                    names.insert(name.to_string());
                }
            }
        }
        names.into_iter().collect()
    }

    /// The directories of `path`, in order. An empty entry, which a shell reads as the working directory, is none: a
    /// command is not taken from wherever `piperine` happens to run.
    fn directories(path: &OsStr) -> impl Iterator<Item = PathBuf> {
        std::env::split_paths(path).filter(|directory| !directory.as_os_str().is_empty())
    }

    /// Whether `file` is a file someone may execute.
    #[cfg(unix)]
    fn is_program(file: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        file.metadata().is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    }

    /// Whether `file` is a file; the suffix of its name says that it is a program.
    #[cfg(not(unix))]
    fn is_program(file: &Path) -> bool {
        file.is_file()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Directories of a `PATH`, each with files of stated permissions.
    struct Directories {
        root: tempfile::TempDir,
    }

    impl Directories {
        fn new() -> Directories {
            Directories { root: tempfile::tempdir().expect("tmp") }
        }

        /// The directory `name`, made.
        fn directory(&self, name: &str) -> PathBuf {
            let directory = self.root.path().join(name);
            std::fs::create_dir_all(&directory).expect("mkdir");
            directory
        }

        /// The file `file` of the directory `directory`, with `mode`.
        fn file(&self, directory: &str, file: &str, mode: u32) -> PathBuf {
            let path = self.directory(directory).join(file);
            std::fs::write(&path, "").expect("write");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("chmod");
            path
        }

        /// The `PATH` of the directories `names`, in order.
        fn path(&self, names: &[&str]) -> OsString {
            std::env::join_paths(names.iter().map(|name| self.directory(name))).expect("a PATH")
        }
    }

    #[test]
    fn find_takes_the_first_directory_that_holds_it() {
        let at = Directories::new();
        let first = at.file("one", "piperine-x", 0o755);
        at.file("two", "piperine-x", 0o755);
        assert_eq!(ExternalPrograms::find("x", &at.path(&["none", "one", "two"])), Some(first));
        assert_eq!(ExternalPrograms::find("y", &at.path(&["none", "one", "two"])), None);
    }

    #[test]
    fn find_skips_a_file_that_is_not_executable() {
        let at = Directories::new();
        at.file("plain", "piperine-x", 0o644);
        // a directory of that name has the executable bits and is no program
        at.directory("folder/piperine-x");
        let program = at.file("program", "piperine-x", 0o755);
        assert_eq!(ExternalPrograms::find("x", &at.path(&["plain", "folder", "program"])), Some(program));
        assert_eq!(ExternalPrograms::find("x", &at.path(&["plain", "folder"])), None);
    }

    #[test]
    fn a_name_with_a_separator_does_not_leave_the_directory() {
        let at = Directories::new();
        at.file("one/piperine-sub", "tool", 0o755);
        at.file("", "outside", 0o755);
        assert_eq!(ExternalPrograms::find("sub/tool", &at.path(&["one"])), None);
        assert_eq!(ExternalPrograms::find("sub/../../outside", &at.path(&["one"])), None);
    }

    #[test]
    fn names_are_sorted_and_given_once() {
        let at = Directories::new();
        at.file("one", "piperine-zeta", 0o755);
        at.file("one", "piperine-alpha", 0o755);
        at.file("two", "piperine-alpha", 0o755);
        at.file("two", "piperine-mid", 0o755);
        // none of these is a command
        at.file("two", "piperine-plain", 0o644);
        at.file("two", "piperine-", 0o755);
        at.file("two", "other", 0o755);
        at.directory("two/piperine-folder");
        assert_eq!(ExternalPrograms::names(&at.path(&["one", "missing", "two"])), ["alpha", "mid", "zeta"]);
    }

    #[test]
    fn an_empty_path_finds_nothing() {
        assert_eq!(ExternalPrograms::find("x", OsStr::new("")), None);
        assert_eq!(ExternalPrograms::names(OsStr::new("")), Vec::<String>::new());
        assert_eq!(ExternalPrograms::directories(OsStr::new(":/a::/b:")).collect::<Vec<_>>(), [PathBuf::from("/a"), PathBuf::from("/b")]);
    }
}
