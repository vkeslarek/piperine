//! The native metadata: what a session's design declares, as the Rust host reads it. A param
//! keeps its path, type, exact value, `where` text and structural flag; the top's ports and every
//! record stream keep their declaration order. The facade `piperine.metadata` is the Python
//! spelling; this module only moves the host's values across the boundary.

use piperine_api::{Metadata, ParamInfo, PortInfo, StreamInfo};
use pyo3::prelude::*;

use crate::value::PythonValue;

/// The native mirror of `Metadata`.
#[pyclass(module = "piperine._piperine", name = "_Metadata")]
pub(crate) struct NativeMetadata {
    /// The Rust metadata this object owns.
    pub(crate) metadata: Metadata,
}

impl NativeMetadata {
    /// Registers the metadata class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeMetadata>()
    }
}

#[pymethods]
impl NativeMetadata {
    /// The params of every instance, in instance and declaration order.
    #[getter]
    fn params(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeParamInfo>>> {
        self.metadata.params.iter().map(|info| Py::new(py, NativeParamInfo { info: info.clone() })).collect()
    }

    /// The ports of the top, in declaration order.
    #[getter]
    fn ports(&self, py: Python<'_>) -> PyResult<Vec<Py<NativePortInfo>>> {
        self.metadata.ports.iter().map(|info| Py::new(py, NativePortInfo { info: info.clone() })).collect()
    }

    /// Every record stream, in instance and declaration order.
    #[getter]
    fn streams(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeStreamInfo>>> {
        self.metadata.streams.iter().map(|info| Py::new(py, NativeStreamInfo { info: info.clone() })).collect()
    }

    /// A readable summary of the declared surface.
    fn __repr__(&self) -> String {
        format!("Metadata(params={}, ports={}, streams={})", self.metadata.params.len(), self.metadata.ports.len(), self.metadata.streams.len())
    }
}

/// The native mirror of one declared param.
#[pyclass(module = "piperine._piperine", name = "_ParamInfo")]
pub(crate) struct NativeParamInfo {
    /// The Rust param information this object owns.
    info: ParamInfo,
}

impl NativeParamInfo {
    /// Registers the param class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeParamInfo>()
    }
}

#[pymethods]
impl NativeParamInfo {
    /// The instance's full path and the param's name.
    #[getter]
    fn path(&self) -> &str {
        &self.info.path
    }

    /// The parameter name within its instance.
    #[getter]
    fn name(&self) -> &str {
        &self.info.name
    }

    /// The type as the language writes it.
    #[getter]
    fn value_type(&self) -> &str {
        &self.info.value_type
    }

    /// The value the run uses, as its exact typed value.
    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        PythonValue::of_cell(py, &self.info.value)
    }

    /// The text of the `where` clause; `None` for a param with none.
    #[getter]
    fn check(&self) -> Option<&str> {
        self.info.check.as_deref()
    }

    /// Whether a write of the param re-creates its instance.
    #[getter]
    fn structural(&self) -> bool {
        self.info.structural
    }

    /// A readable summary of the param.
    fn __repr__(&self) -> String {
        format!("ParamInfo(path={:?}, value_type={:?}, structural={})", self.info.path, self.info.value_type, self.info.structural)
    }
}

/// The native mirror of one top port.
#[pyclass(module = "piperine._piperine", name = "_PortInfo")]
pub(crate) struct NativePortInfo {
    /// The Rust port information this object owns.
    info: PortInfo,
}

impl NativePortInfo {
    /// Registers the port class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativePortInfo>()
    }
}

#[pymethods]
impl NativePortInfo {
    /// The port name on the top instance.
    #[getter]
    fn name(&self) -> &str {
        &self.info.name
    }

    /// `in`, `out` or `inout`.
    #[getter]
    fn direction(&self) -> &'static str {
        self.info.direction
    }

    /// The type of a discrete port, the nature of an analog one.
    #[getter]
    fn value_type(&self) -> &str {
        &self.info.value_type
    }

    /// A readable summary of the port.
    fn __repr__(&self) -> String {
        format!("PortInfo(name={:?}, direction={:?}, value_type={:?})", self.info.name, self.info.direction, self.info.value_type)
    }
}

/// The native mirror of one record stream.
#[pyclass(module = "piperine._piperine", name = "_StreamInfo")]
pub(crate) struct NativeStreamInfo {
    /// The Rust stream information this object owns.
    info: StreamInfo,
}

impl NativeStreamInfo {
    /// Registers the stream class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeStreamInfo>()
    }
}

#[pymethods]
impl NativeStreamInfo {
    /// The full pin path of the stream.
    #[getter]
    fn path(&self) -> &str {
        &self.info.path
    }

    /// The value field names and their types, in source order.
    #[getter]
    fn fields(&self) -> Vec<(String, String)> {
        self.info.fields.clone()
    }

    /// A readable summary of the stream.
    fn __repr__(&self) -> String {
        format!("StreamInfo(path={:?}, fields={})", self.info.path, self.info.fields.len())
    }
}
