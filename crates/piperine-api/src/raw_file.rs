//! `RawPlot`: a run's table as one ngspice raw plot, and the two forms of the file that holds it.

use std::io::{self, Write};
use std::time::SystemTime;

use crate::failure::Failure;
use crate::probe::Probe;
use crate::request::{RawFormat, RequestAnalysis};
use crate::session::Session;
use crate::table::Table;

/// The type ngspice gives a vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind {
    /// Seconds: the scale of a transient.
    Time,
    /// Hertz: the scale of a frequency sweep.
    Frequency,
    /// A potential.
    Voltage,
    /// A flow.
    Current,
    /// Any other value.
    NoType,
}

/// One vector of a raw plot.
#[derive(Debug, Clone, PartialEq)]
pub struct RawVariable {
    /// The vector's name.
    pub name: String,
    /// The vector's type.
    pub kind: RawKind,
}

/// A run's table as one ngspice raw plot.
#[derive(Debug, Clone, PartialEq)]
pub struct RawPlot {
    /// The `Title:` line.
    pub title: String,
    /// The `Plotname:` line.
    pub plot_name: &'static str,
    /// Whether each value has an imaginary part.
    pub complex: bool,
    /// The scale first.
    pub variables: Vec<RawVariable>,
    /// One row per point, one `[real, imaginary]` per variable; the imaginary part of a real plot is 0.
    pub points: Vec<Vec<[f64; 2]>>,
}

impl RawPlot {
    /// The plot of a session that ran: `P0010` for a text leaf (naming the signal), and before the run the refusal
    /// `Session::plot` gives.
    pub fn of(_session: &Session) -> Result<RawPlot, Failure> {
        Err(RawPlot::unbuilt("the raw plot of a session is not built yet (cli-packages T21)"))
    }

    /// The plot of `table`, the result of `analysis` printed through `probes`, titled `title`.
    pub fn of_table(_title: &str, _analysis: &RequestAnalysis, _probes: &[Probe], _table: &Table) -> Result<RawPlot, Failure> {
        Err(RawPlot::unbuilt("the raw plot of a table is not built yet (cli-packages T21)"))
    }

    /// The file: the header, then `Values:` or `Binary:`.
    pub fn write(&self, _format: RawFormat, _date: &str, _out: &mut dyn Write) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "writing a raw file is not built yet (cli-packages T22)"))
    }

    /// The refusal of an operation that is not built.
    fn unbuilt(message: &str) -> Failure {
        Failure::Host { code: "P0001", message: message.to_string() }
    }
}

/// The date line of a raw file.
pub struct RawDate;

impl RawDate {
    /// `time` in UTC as `Thu Dec 24 03:15:02 2026`, computed from the seconds since the epoch.
    pub fn utc(_time: SystemTime) -> String {
        // not built yet (cli-packages T22): the writer that takes the date refuses before then
        String::new()
    }
}
