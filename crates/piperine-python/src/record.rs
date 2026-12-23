//! The native records of a run: the collector the session hands to the Rust `RecordSink`, and the
//! Python mirror of one delivered record. The collector owns the records in delivery order, so a
//! failed run keeps the prefix it received and a snapshot never consumes them.

use piperine_api::{Record, RecordSink, SideAnalysisKind};
use pyo3::prelude::*;

use crate::value::PythonValue;

/// The host's sink: every record the solver delivers, in order.
#[derive(Default)]
pub(crate) struct RecordCollector {
    /// The records in delivery order.
    records: Vec<Record>,
}

impl RecordCollector {
    /// An empty collector.
    pub(crate) fn new() -> RecordCollector {
        RecordCollector::default()
    }

    /// The records delivered so far.
    pub(crate) fn records(&self) -> &[Record] {
        &self.records
    }
}

impl RecordSink for RecordCollector {
    /// Keeps the record as the solver delivered it.
    fn record(&mut self, record: &Record) {
        self.records.push(record.clone());
    }
}

/// The native mirror of one delivered record.
#[pyclass(module = "piperine._piperine", name = "_Record")]
pub(crate) struct NativeRecord {
    /// The Rust record this object owns.
    pub(crate) record: Record,
}

impl NativeRecord {
    /// Registers the record class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeRecord>()
    }

    /// The analysis name of a record: the request's own `op` and `transient`.
    fn analysis_name(record: &Record) -> PyResult<Option<&'static str>> {
        record
            .analysis
            .map(|analysis| match analysis {
                SideAnalysisKind::OperatingPoint => "op",
                SideAnalysisKind::Transient => "transient",
            })
            .map(Ok)
            .transpose()
    }
}

#[pymethods]
impl NativeRecord {
    /// The simulation time of the observation, in seconds; `None` at a point of a `dc` sweep.
    #[getter]
    fn time(&self) -> Option<f64> {
        self.record.time
    }

    /// The swept param and its value at the point of the `dc` sweep that wrote the record.
    #[getter]
    fn point(&self) -> Option<(String, f64)> {
        self.record.point.as_ref().map(|point| (point.name.to_string(), point.value))
    }

    /// The microstep of the instant in which the record was written.
    #[getter]
    fn microstep(&self) -> u32 {
        self.record.microstep
    }

    /// The path of the emitting instance.
    #[getter]
    fn instance(&self) -> &str {
        &self.record.instance
    }

    /// The name of the emitted stream.
    #[getter]
    fn stream(&self) -> &str {
        &self.record.stream
    }

    /// The named fields in source order.
    #[getter]
    fn fields(&self, py: Python<'_>) -> PyResult<Vec<(String, Py<PyAny>)>> {
        self.record.fields.iter().map(|(name, field)| Ok((name.clone(), PythonValue::of_field(py, field)?))).collect()
    }

    /// The Newton iteration that wrote the record, when it is a trace.
    #[getter]
    fn iteration(&self) -> Option<u32> {
        self.record.iteration
    }

    /// The analysis that wrote the record, when the solver names it.
    #[getter]
    fn analysis(&self) -> PyResult<Option<&'static str>> {
        NativeRecord::analysis_name(&self.record)
    }

    /// A readable summary of the record.
    fn __repr__(&self) -> String {
        format!("Record(at={:?}, instance={:?}, stream={:?}, fields={})", self.record.stamp(), self.record.instance, self.record.stream, self.record.fields.len())
    }
}

/// Converts one Rust record into its Python value.
pub(crate) struct NativeRecords;

impl NativeRecords {
    /// The native mirrors of `records`, in order.
    pub(crate) fn of(py: Python<'_>, records: &[Record]) -> PyResult<Vec<Py<NativeRecord>>> {
        records.iter().map(|record| Py::new(py, NativeRecord { record: record.clone() })).collect()
    }
}
