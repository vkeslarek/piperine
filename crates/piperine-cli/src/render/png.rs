//! `PngPlot`: a plot as a PNG image, the geometry of the SVG drawn on a canvas of pixels.

use std::io::{self, Write};

use piperine_api::Plot;

/// A plot laid out as an image.
pub struct PngPlot;

impl PngPlot {
    /// The whole image, `plot.width` by `plot.height` pixels.
    pub fn write(_plot: &Plot, _out: &mut dyn Write) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "a PNG plot is not built yet (cli-packages T29)"))
    }
}
