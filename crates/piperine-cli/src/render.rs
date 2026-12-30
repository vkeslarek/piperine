//! `render`: the text a user reads. Each renderer lays out one kind of value and writes it to
//! the stream it is given; none decides what is shown (that is `piperine-api`'s). The CSV table, the JSON record and the
//! text of a cell, which a run also writes to a file as it goes, are `piperine-api`'s too.
//!
//! - [`batch`]: the lines of a batch.
//! - [`delivery`]: an output sent to the file its key names, or to standard output.
//! - [`plot_output`]: a plot written where the run says, as SVG, PNG or text.
//! - [`svg`]: a plot as an SVG document.
//! - [`png`]: a plot as an image; [`raster`]: its canvas; [`bitmap_font`]: the glyphs drawn on it.
//! - [`text_plot`]: a plot in characters.
//! - [`table`]: a result table as aligned text.
//! - [`gradients`]: the table of a run's gradients.
//! - [`live_csv`]: the CSV of a run on standard output, a row at a time.
//! - [`record`]: an `emit` record as one line.
//! - [`status_line`]: the line that says where a run is, on a terminal.
//! - [`diagnostic`]: a failure with its code, file, line and excerpt.

pub mod batch;
pub mod bitmap_font;
pub mod delivery;
pub mod diagnostic;
pub mod gradients;
pub mod live_csv;
pub mod plot_output;
pub mod png;
pub mod raster;
pub mod record;
pub mod status_line;
pub mod svg;
pub mod table;
pub mod text_plot;
