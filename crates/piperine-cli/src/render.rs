//! `render`: the text a user reads. Each renderer lays out one kind of value and writes it to
//! the stream it is given; none decides what is shown (that is `piperine-api`'s). The CSV table, the JSON record and the
//! text of a cell, which a run also writes to a file as it goes, are `piperine-api`'s too.
//!
//! - [`batch`]: the lines of a batch.
//! - [`svg`]: a plot as an SVG document.
//! - [`table`]: a result table as aligned text.
//! - [`gradients`]: the table of a run's gradients.
//! - [`record`]: an `emit` record as one line.
//! - [`diagnostic`]: a failure with its code, file, line and excerpt.

pub mod batch;
pub mod diagnostic;
pub mod gradients;
pub mod record;
pub mod svg;
pub mod table;
