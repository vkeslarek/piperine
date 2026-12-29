//! What a run shows a Python sink. The session's worker runs the analysis and cannot call Python, so its `RunSink` sends each
//! observation to the calling thread, which calls the sink with the GIL and answers: the run waits, so the sink sees the
//! observations in the order of the run and its exception ends the run.

use std::sync::mpsc::{Receiver, Sender};

use piperine_api::{Progress, Record, RunSink, TableCell};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::record::NativeRecord;
use crate::session::Answer;
use crate::signal_wait::SignalWait;
use crate::value::PythonValue;

/// One thing a run shows its sink.
pub(crate) enum Observation {
    /// The columns of the table whose rows follow.
    Columns(Vec<String>),
    /// A row of the table.
    Row(Vec<TableCell>),
    /// A record.
    Record(Record),
    /// An accepted step.
    Progress(Progress),
}

/// Which observations the Python sink takes: the others are not sent.
#[derive(Clone, Copy, Default)]
pub(crate) struct Wanted {
    /// The sink takes the columns.
    columns: bool,
    /// The sink takes rows.
    row: bool,
    /// The sink takes records.
    record: bool,
    /// The sink takes progress.
    progress: bool,
}

/// The sink of the worker: it keeps every record and sends the Python sink what it takes.
pub(crate) struct RelaySink {
    /// The records delivered during this call, in order.
    pub(crate) delivered: Vec<Record>,
    /// What is sent.
    wanted: Wanted,
    /// The channel of the call, which carries the observations before the answer.
    answer: Sender<Answer>,
    /// The calling thread's word that the sink returned.
    returned: Receiver<()>,
}

impl RelaySink {
    /// The sink of one call.
    pub(crate) fn new(wanted: Wanted, answer: Sender<Answer>, returned: Receiver<()>) -> RelaySink {
        RelaySink { delivered: Vec::new(), wanted, answer, returned }
    }

    /// Sends `observation` and waits until the sink returned; a calling thread that is gone ends the wait.
    fn show(&mut self, observation: Observation) {
        if self.answer.send(Answer::Observed(observation)).is_ok() {
            let _ = self.returned.recv();
        }
    }
}

impl RunSink for RelaySink {
    /// Keeps the record and shows it.
    fn record(&mut self, record: &Record) {
        self.delivered.push(record.clone());
        if self.wanted.record {
            self.show(Observation::Record(record.clone()));
        }
    }

    /// Shows the columns.
    fn columns(&mut self, columns: &[String]) {
        if self.wanted.columns {
            self.show(Observation::Columns(columns.to_vec()));
        }
    }

    /// Shows the row.
    fn row(&mut self, row: &[TableCell]) {
        if self.wanted.row {
            self.show(Observation::Row(row.to_vec()));
        }
    }

    /// Shows the step.
    fn progress(&mut self, progress: &Progress) {
        if self.wanted.progress {
            self.show(Observation::Progress(*progress));
        }
    }
}

/// The callables of the facade for one call, which stay on the calling thread.
pub(crate) struct PythonSink {
    /// Takes a row as a tuple of values.
    row: Option<Py<PyAny>>,
    /// Takes a native record.
    record: Option<Py<PyAny>>,
    /// Takes the time, the microstep, the stop and the steps.
    progress: Option<Py<PyAny>>,
    /// Takes the column names as a tuple.
    columns: Option<Py<PyAny>>,
}

/// The `(row, record, progress, columns)` callables of the facade.
pub(crate) type SinkCallables = (Option<Py<PyAny>>, Option<Py<PyAny>>, Option<Py<PyAny>>, Option<Py<PyAny>>);

impl PythonSink {
    /// The sink of the facade's callables.
    pub(crate) fn new((row, record, progress, columns): SinkCallables) -> PythonSink {
        PythonSink { row, record, progress, columns }
    }

    /// What the worker sends for these callables.
    pub(crate) fn wanted(&self) -> Wanted {
        Wanted { columns: self.columns.is_some(), row: self.row.is_some(), record: self.record.is_some(), progress: self.progress.is_some() }
    }

    /// Hands `observation` to its callable, unless the sink already raised. The first exception of a signal handler or of the
    /// sink is held by `wait`, which cancels the run; after a signal's the sink is still handed what the run makes until it
    /// stops, so it misses no row of the table.
    pub(crate) fn deliver(&self, py: Python<'_>, wait: &mut SignalWait, observation: Observation) {
        wait.read_signals(py);
        if wait.sink_raised() {
            return;
        }
        if let Err(error) = self.call(py, observation) {
            wait.hold_of_sink(error);
        }
    }

    /// Calls the callable of `observation`.
    fn call(&self, py: Python<'_>, observation: Observation) -> PyResult<()> {
        match observation {
            Observation::Columns(columns) => {
                let Some(callable) = &self.columns else { return Ok(()) };
                callable.call1(py, (PyTuple::new(py, columns)?,))?;
            }
            Observation::Row(cells) => {
                let Some(row) = &self.row else { return Ok(()) };
                let values = cells.iter().map(|cell| PythonValue::of_cell(py, cell)).collect::<PyResult<Vec<_>>>()?;
                row.call1(py, (PyTuple::new(py, values)?,))?;
            }
            Observation::Record(record) => {
                let Some(callable) = &self.record else { return Ok(()) };
                callable.call1(py, (Py::new(py, NativeRecord { record })?,))?;
            }
            Observation::Progress(progress) => {
                let Some(callable) = &self.progress else { return Ok(()) };
                callable.call1(py, (progress.at.time, progress.at.microstep, progress.stop, progress.steps))?;
            }
        }
        Ok(())
    }
}
