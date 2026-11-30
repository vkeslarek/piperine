//! The native session: one Rust `Session` opened from a project, a run selection and the Python
//! keyword overrides. The backend keyword, the environment, the run table's key and `rust` are
//! read in that order through the host's own selection (T5), and the selected backend is written
//! back into the request before the session opens, exactly as the command line does.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiVerdict, ParamValue, Record, RuntimeSelection, SelectionError, Session};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt};

use crate::analyses::NativeNoiseReport;
use crate::failure::FailureMap;
use crate::metadata::NativeMetadata;
use crate::record::{NativeRecord, NativeRecords, RecordCollector};
use crate::request::KeywordOverrides;
use crate::source::NativeNodeSource;
use crate::table::NativeTable;
use crate::verdict::NativeVerdict;

/// The native session, opened once and used by the facade.
#[pyclass(module = "piperine._piperine", name = "_Session", unsendable)]
pub(crate) struct NativeSession {
    /// The Rust session; `None` once closed.
    session: Option<Session>,
    /// The top module's name, kept after `close`.
    top: String,
    /// The selected backend's name, kept after `close`.
    backend: String,
    /// The records the run delivered, in order; kept after `close`.
    records: Vec<Record>,
    /// The verdict of the completed run; `None` before one and after a failed one.
    verdict: Option<ApiVerdict>,
}

impl NativeSession {
    /// Registers the session class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeSession>()
    }

    /// Opens the run `run` (or the sole or named package run) with `keywords` over the request.
    pub(crate) fn open(py: Python<'_>, project: &ApiProject, run: Option<String>, keywords: &Bound<'_, PyDict>) -> PyResult<NativeSession> {
        let keyword = KeywordOverrides::read(py, keywords)?;
        let spec = project.request(run.as_deref(), &keyword.overrides).map_err(|failure| FailureMap::keyword(py, &failure))?;
        let selection = RuntimeSelection::from_environment(keyword.backend.as_deref(), spec.backend.as_deref()).map_err(|error| match error {
            SelectionError::Flag(failure) => FailureMap::keyword(py, &failure),
            SelectionError::Other(failure) => FailureMap::raised(py, &failure),
        })?;
        let mut spec = spec;
        spec.backend = Some(selection.backend.name().to_string());
        let session = Session::open(project, &spec, &selection.settings).map_err(|failure| FailureMap::raised(py, &failure))?;
        let top = session.top().to_string();
        let backend = session.backend().name().to_string();
        Ok(NativeSession { session: Some(session), top, backend, records: Vec::new(), verdict: None })
    }

    /// The `ParamValue` a Python drive value spells: a bool, an integer or a real.
    fn drive_value(value: &Bound<'_, PyAny>) -> PyResult<ParamValue> {
        if value.is_instance_of::<PyBool>() {
            return value.extract::<bool>().map(ParamValue::Bool);
        }
        if value.is_instance_of::<PyInt>() {
            let integer: i64 = value.extract().map_err(|_| PyTypeError::new_err("drive() takes an integer of at most 64 bits"))?;
            return Ok(ParamValue::Integer(integer));
        }
        if value.is_instance_of::<PyFloat>() {
            return value.extract::<f64>().map(ParamValue::Real);
        }
        Err(PyTypeError::new_err("drive() takes a bool, an integer or a real"))
    }
}

#[pymethods]
impl NativeSession {
    /// The top module's name.
    #[getter]
    fn top(&self) -> &str {
        &self.top
    }

    /// The backend the design runs on.
    #[getter]
    fn backend(&self) -> &str {
        &self.backend
    }

    /// Whether `close` has released the Rust session.
    #[getter]
    fn closed(&self) -> bool {
        self.session.is_none()
    }

    /// Releases the Rust session once; a second close is a no-op.
    fn close(&mut self) {
        self.session = None;
    }

    /// The records the run delivered, in delivery order; a snapshot never consumes them.
    #[getter]
    fn records(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeRecord>>> {
        NativeRecords::of(py, &self.records)
    }

    /// Runs the selected analysis once and returns its typed table. The records delivered so far
    /// stay available whether the run succeeds or fails; a second run is the Rust refusal.
    fn run(&mut self, py: Python<'_>) -> PyResult<NativeTable> {
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        let collector = Rc::new(RefCell::new(RecordCollector::new()));
        let outcome = session.run(collector.clone());
        let delivered = collector.borrow().records().to_vec();
        if !delivered.is_empty() {
            self.records = delivered;
        }
        match outcome {
            Ok(table) => {
                self.verdict = Some(ApiVerdict::judge(&self.records));
                Ok(NativeTable { table })
            }
            Err(failure) => Err(FailureMap::raised(py, &failure)),
        }
    }

    /// What the design declares: every param with its exact value, `where` text and structural
    /// flag, the top's ports, and every record stream. No analysis runs.
    fn metadata(&self, py: Python<'_>) -> PyResult<NativeMetadata> {
        let session = self.session.as_ref().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        Ok(NativeMetadata { metadata: session.metadata() })
    }

    /// The report of the noise run this session took: its rows, totals and groups; `None` before
    /// the run and for any other analysis.
    #[getter]
    fn noise_report(&self, py: Python<'_>) -> PyResult<Option<NativeNoiseReport>> {
        let session = self.session.as_ref().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        Ok(session.noise_report().map(|report| NativeNoiseReport { report: report.clone() }))
    }

    /// Gives the node port `port` of the top the source `source` before the run: its DC value,
    /// AC stimulus and piecewise-linear corners. A later call replaces the earlier one; a
    /// refusal leaves the session as it was.
    fn source(&mut self, py: Python<'_>, port: &str, source: &NativeNodeSource) -> PyResult<()> {
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        session.source(port, source.source.clone()).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// Changes the node port `port` to `value` at time `at`, the source's jump. The port must
    /// already have a source; a refusal leaves the session as it was.
    fn source_at(&mut self, py: Python<'_>, port: &str, value: f64, at: f64) -> PyResult<()> {
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        session.source_at(port, value, at).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// Drives the discrete `in` port `port` of the top with `value` at `at`: before the run for
    /// `at = 0`, else a commit at that transient time. The value must be a bool, an integer or a
    /// real, each as `drive` reads it.
    fn drive(&mut self, py: Python<'_>, port: &str, value: &Bound<'_, PyAny>, at: f64) -> PyResult<()> {
        let chosen = NativeSession::drive_value(value)?;
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        session.drive(port, chosen, at).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// Drives the `Logic<N>` input `port` of the top with the four-state `pattern` at `at`.
    fn drive_pattern(&mut self, py: Python<'_>, port: &str, pattern: &str, at: f64) -> PyResult<()> {
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        session.drive_pattern(port, pattern, at).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// Sets the param `path` to `value` at time `at`.
    fn set_at(&mut self, py: Python<'_>, path: &str, value: f64, at: f64) -> PyResult<()> {
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        session.set_at(path, value, at).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// Sets the param `path` to `text`, read as its type reads it, before the run.
    fn set_text(&mut self, py: Python<'_>, path: &str, text: &str) -> PyResult<()> {
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        session.set_text(path, text).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// Narrows the session's record streams to `streams` before the run.
    fn subscribe(&mut self, py: Python<'_>, streams: Vec<String>) -> PyResult<()> {
        let session = self.session.as_mut().ok_or_else(|| FailureMap::state(py, "this session is closed: open another"))?;
        let names: Vec<&str> = streams.iter().map(String::as_str).collect();
        session.subscribe(&names).map_err(|failure| FailureMap::raised(py, &failure))
    }

    /// The verdict of the completed run; before one, or after a failed one, a `HostError`.
    fn verdict(&self, py: Python<'_>) -> PyResult<NativeVerdict> {
        self.verdict
            .as_ref()
            .map(|verdict| NativeVerdict { verdict: verdict.clone() })
            .ok_or_else(|| FailureMap::state(py, "no verdict: the session has not completed a run"))
    }

    /// A readable summary of the open session.
    fn __repr__(&self) -> String {
        format!("Session(top={:?}, backend={:?}, closed={})", self.top, self.backend, self.closed())
    }
}
