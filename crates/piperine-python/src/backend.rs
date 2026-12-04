//! The native backend names: the Rust `Backend::{parse,Name}` pair the Python `Backend` facade
//! wraps. Parsing an unknown name is the host's `P0010` `RequestError`, never a Python-only
//! spelling; the selected backend is read through the host's own precedence before this.

use piperine_api::Backend;
use pyo3::prelude::*;

use crate::failure::FailureMap;

/// The namespace of the backend names.
#[pyclass(module = "piperine._piperine", name = "_Backend")]
pub(crate) struct NativeBackend;

impl NativeBackend {
    /// Registers the backend namespace on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeBackend>()
    }
}

#[pymethods]
impl NativeBackend {
    /// The backend names, in the Rust host's order.
    #[staticmethod]
    fn names() -> Vec<&'static str> {
        Backend::ALL.into_iter().map(|backend| backend.name()).collect()
    }

    /// The backend name `text`; an unknown name is the Rust `P0010`.
    #[staticmethod]
    fn parse(py: Python<'_>, text: &str) -> PyResult<&'static str> {
        Backend::parse(text).map(|backend| backend.name()).map_err(|failure| FailureMap::keyword(py, &failure))
    }
}
