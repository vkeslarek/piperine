//! `TextPlot`: a plot drawn in characters on a terminal.

use std::io::{self, Write};

use piperine_api::Plot;

/// A plot laid out as lines of text.
pub struct TextPlot;

impl TextPlot {
    /// Every panel, lane and legend line, none longer than 100 characters.
    pub fn write(_plot: &Plot, _out: &mut dyn Write) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "a text plot is not built yet (cli-packages T31)"))
    }
}
