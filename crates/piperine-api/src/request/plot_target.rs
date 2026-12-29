//! `PlotTarget`: what a `plot` key asks for, read from the path the user wrote.

use std::path::{Path, PathBuf};

/// What a `plot` key asks for (Q3 (a)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlotTarget {
    /// An SVG document at this path.
    Svg(PathBuf),
    /// A PNG image at this path.
    Png(PathBuf),
    /// A plot drawn as text on the terminal.
    Terminal,
}

impl PlotTarget {
    /// The path that asks for a text plot.
    const TERMINAL: &'static str = "-";

    /// `-` is the terminal; a path ending in `.svg` or `.png` (ASCII case ignored) is that file; any other is the message
    /// of the `P0010`.
    pub fn read(path: &Path) -> Result<PlotTarget, String> {
        if path.as_os_str() == PlotTarget::TERMINAL {
            return Ok(PlotTarget::Terminal);
        }
        let text = path.to_string_lossy().to_ascii_lowercase();
        if text.ends_with(".svg") {
            Ok(PlotTarget::Svg(path.to_path_buf()))
        } else if text.ends_with(".png") {
            Ok(PlotTarget::Png(path.to_path_buf()))
        } else {
            Err(format!("`plot` takes a path ending in `.svg` or `.png`, or `-` for a text plot, found `{}`", path.display()))
        }
    }
}
