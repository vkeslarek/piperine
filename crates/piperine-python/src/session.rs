//! The native session: one Rust `Session` opened from a project, a run selection and the Python
//! keyword overrides. The backend keyword, the environment, the run table's key and `rust` are
//! read in that order through the host's own selection (T5), and the selected backend is written
//! back into the request before the session opens, exactly as the command line does.

use piperine_api::{ApiProject, RuntimeSelection, SelectionError, Session};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::failure::FailureMap;
use crate::request::KeywordOverrides;

/// The native session, opened once and used by the facade.
#[pyclass(module = "piperine._piperine", name = "_Session", unsendable)]
pub(crate) struct NativeSession {
    /// The Rust session; `None` once closed.
    session: Option<Session>,
    /// The top module's name, kept after `close`.
    top: String,
    /// The selected backend's name, kept after `close`.
    backend: String,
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
            SelectionError::Other(failure) => FailureMap::exception(py, &failure),
        })?;
        let mut spec = spec;
        spec.backend = Some(selection.backend.name().to_string());
        let session = Session::open(project, &spec, &selection.settings).map_err(|failure| FailureMap::exception(py, &failure))?;
        let top = session.top().to_string();
        let backend = session.backend().name().to_string();
        Ok(NativeSession { session: Some(session), top, backend })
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

    /// A readable summary of the open session.
    fn __repr__(&self) -> String {
        format!("Session(top={:?}, backend={:?}, closed={})", self.top, self.backend, self.closed())
    }
}
