//! `OutputDestination`: where the output a path key asks for goes, read from the path the user wrote.

use std::path::{Path, PathBuf};

/// Where the output of a `csv`, `records` or `raw` key goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputDestination {
    /// A file at this path.
    File(PathBuf),
    /// Standard output, which then holds this output and nothing else.
    StandardOutput,
}

impl OutputDestination {
    /// The path that asks for standard output, as a `plot` asks for the terminal.
    const STANDARD_OUTPUT: &'static str = "-";

    /// `-` is standard output; any other path is that file.
    pub fn read(path: &Path) -> OutputDestination {
        if path.as_os_str() == OutputDestination::STANDARD_OUTPUT {
            OutputDestination::StandardOutput
        } else {
            OutputDestination::File(path.to_path_buf())
        }
    }
}
