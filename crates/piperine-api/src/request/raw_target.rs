//! `RawTarget`: what a `raw` key asks for, read from the path the user wrote.

use std::path::{Path, PathBuf};

/// Where the raw file of a run goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawTarget {
    /// A file at this path.
    File(PathBuf),
    /// Standard output, which then holds the raw file and nothing else.
    StandardOutput,
}

impl RawTarget {
    /// The path that asks for standard output, as a `plot` asks for the terminal.
    const STANDARD_OUTPUT: &'static str = "-";

    /// `-` is standard output; any other path is that file.
    pub fn read(path: &Path) -> RawTarget {
        if path.as_os_str() == RawTarget::STANDARD_OUTPUT {
            RawTarget::StandardOutput
        } else {
            RawTarget::File(path.to_path_buf())
        }
    }
}
