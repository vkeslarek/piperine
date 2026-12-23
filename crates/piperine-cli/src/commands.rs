//! The commands: one struct per command, each calling `piperine-api` and writing to the two
//! streams it is given.
//!
//! - [`run`]: `piperine run`.
//! - [`check`]: `piperine check`.
//! - [`build`]: `piperine build`.
//! - [`clean`]: `piperine clean`.
//! - [`fmt`]: `piperine fmt`.
//! - [`info`]: `piperine info`.
//! - [`new`]: `piperine new`.
//! - [`py`]: `piperine py`.
//! - [`test`]: `piperine test`.

pub mod build;
pub mod check;
pub mod clean;
pub mod fmt;
pub mod info;
pub mod new;
pub mod py;
pub mod run;
pub mod test;

use std::path::Path;

use piperine_api::{Failure, RequestOverrides, ApiProject, RunSpec};

/// Where a command finds its project.
pub struct Locate;

impl Locate {
    /// The package at `dir`, else the nearest one upward from the working directory.
    pub fn package(dir: Option<&Path>) -> Result<ApiProject, Failure> {
        match dir {
            Some(dir) => ApiProject::at(dir),
            None => {
                let here = std::env::current_dir().map_err(|error| Failure::Io { path: ".".into(), error })?;
                ApiProject::discover(&here)
            }
        }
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
    pub fn runs(project: &ApiProject, names: &[String]) -> Result<Vec<RunSpec>, Failure> {
        if names.is_empty() {
            if let Some(first) = project.faults().into_iter().next() {
                return Err(first);
            }
            return Ok(project.runs().to_vec());
        }
        names.iter().map(|name| project.request(Some(name), &RequestOverrides::default())).collect()
    }
}
