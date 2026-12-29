//! The commands: one struct per command, each calling `piperine-api` and writing to the two
//! streams it is given.
//!
//! - [`abi_check`]: `piperine abi-check`.
//! - [`add`]: `piperine add`.
//! - [`remove`]: `piperine remove`.
//! - [`tree`]: `piperine tree`.
//! - [`update`]: `piperine update`.
//! - [`external`]: `piperine <name>`, the program `piperine-<name>`.
//! - [`list`]: `piperine --list`.
//! - [`repl`]: `piperine repl`; [`repl_line`]: one line of it.
//! - [`run`]: `piperine run`.
//! - [`batch`]: a run with a batch key, under `run` and `test`.
//! - [`check`]: `piperine check`.
//! - [`build`]: `piperine build`.
//! - [`clean`]: `piperine clean`.
//! - [`fmt`]: `piperine fmt`.
//! - [`info`]: `piperine info`.
//! - [`new`]: `piperine new`.
//! - [`py`]: `piperine py`.
//! - [`test`]: `piperine test`.

pub mod abi_check;
pub mod add;
pub mod batch;
pub mod build;
pub mod check;
pub mod clean;
pub mod external;
pub mod fmt;
pub mod info;
pub mod list;
pub mod new;
pub mod py;
pub mod remove;
pub mod repl;
pub mod repl_line;
pub mod run;
pub mod test;
pub mod tree;
pub mod update;

use std::path::{Path, PathBuf};

use piperine_api::{Failure, Packages, RequestOverrides, Project, Resolution, RunSpec};

/// Where a command finds its project.
pub struct Locate;

impl Locate {
    /// The package at `dir`, else the nearest one upward from the working directory, its dependencies resolved no further
    /// than `resolution` allows.
    pub fn package(dir: Option<&Path>, resolution: Resolution) -> Result<Project, Failure> {
        match dir {
            Some(dir) => Project::at_with(dir, resolution),
            None => {
                let here = std::env::current_dir().map_err(|error| Failure::Io { path: ".".into(), error })?;
                Project::discover_with(&here, resolution)
            }
        }
    }

    /// The directory of that package, with nothing resolved.
    pub fn root(dir: Option<&Path>) -> Result<PathBuf, Failure> {
        Packages::root(dir)
    }
}

/// The warnings of a checked design as a command prints them.
pub struct Warnings;

impl Warnings {
    /// Each rendered warning on standard error.
    pub fn write(warnings: &[String], err: &mut dyn std::io::Write) {
        for warning in warnings {
            // a closed standard error leaves nothing to tell; a warning changes no result
            let _ = writeln!(err, "{warning}");
        }
    }
}

/// Which runs of a project a command works on.
pub struct Select;

impl Select {
    /// The runs named, in the order given, or every run in manifest order when none is named.
    /// A name that is no run is `Failure::NoRun` (a usage error); a malformed run table is its
    /// first fault.
    pub fn runs(project: &Project, names: &[String]) -> Result<Vec<RunSpec>, Failure> {
        if names.is_empty() {
            if let Some(first) = project.faults().into_iter().next() {
                return Err(first);
            }
            return Ok(project.runs().to_vec());
        }
        names.iter().map(|name| project.request(Some(name), &RequestOverrides::default())).collect()
    }
}
