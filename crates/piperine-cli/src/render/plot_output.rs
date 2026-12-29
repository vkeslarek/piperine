//! `PlotOutput`: a plot written where the run's `plot` key says, in the format it says.

use std::io::Write;
use std::path::Path;

use piperine_api::{Failure, Plot, PlotTarget};

use crate::commands::run::{CommandRunStop, RunCommand};
use crate::render::png::PngPlot;
use crate::render::svg::SvgPlot;
use crate::render::text_plot::TextPlot;

/// A plot written where its target says.
pub(crate) struct PlotOutput;

impl PlotOutput {
    /// An SVG or a PNG replaces the file under `base` and the line `wrote <file>` follows; a text plot is written to `out`.
    pub(crate) fn write(plot: &Plot, target: &PlotTarget, base: &Path, out: &mut dyn Write) -> Result<(), CommandRunStop> {
        let mut bytes = Vec::new();
        let file = match target {
            PlotTarget::Svg(file) => {
                SvgPlot::write(plot, &mut bytes).map_err(|error| Failure::Io { path: file.clone(), error })?;
                file
            }
            PlotTarget::Png(file) => {
                PngPlot::write(plot, &mut bytes).map_err(|error| Failure::Io { path: file.clone(), error })?;
                file
            }
            PlotTarget::Terminal => return Ok(TextPlot::write(plot, out)?),
        };
        RunCommand::replace(base, file, &bytes)?;
        writeln!(out, "wrote {}", file.display())?;
        Ok(())
    }
}
