//! The scratch directory of one ngspice run.

use std::path::Path;

use tempfile::TempDir;

/// A directory created for one run and removed when dropped, so two runs (two tests on two
/// threads) never share an export file and nothing is left behind, a failing run included.
#[derive(Debug)]
pub struct ScratchDirectory {
    directory: TempDir,
}

impl ScratchDirectory {
    /// Creates an isolated directory for a fixture, panicking if creation fails.
    pub fn create(fixture: &str) -> Self {
        let directory = tempfile::Builder::new()
            .prefix(&format!("piperine-parity-{fixture}-"))
            .tempdir()
            .unwrap_or_else(|error| panic!("{fixture}: cannot create a scratch directory: {error}"));
        ScratchDirectory { directory }
    }

    /// The directory in which the reference run writes exports.
    pub fn path(&self) -> &Path {
        self.directory.path()
    }
}
