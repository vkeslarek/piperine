//! The native node source: the Rust `NodeSource` a top's node port takes before a run. A source
//! is a DC value, an optional AC magnitude and phase in radians, and the corners of a
//! piecewise-linear waveform; the facade `piperine.source` is the Python spelling.

use piperine_api::NodeSource;
use pyo3::prelude::*;

/// The native mirror of `NodeSource`.
#[pyclass(module = "piperine._piperine", name = "_NodeSource")]
pub(crate) struct NativeNodeSource {
    /// The Rust source this object owns.
    pub(crate) source: NodeSource,
}

impl NativeNodeSource {
    /// Registers the source class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeNodeSource>()
    }
}

#[pymethods]
impl NativeNodeSource {
    /// A source of `dc`, the AC stimulus `ac` (magnitude and phase in radians) and the
    /// piecewise-linear `corners` (time and value).
    #[new]
    #[pyo3(signature = (dc, ac=None, corners=None))]
    fn new(dc: f64, ac: Option<(f64, f64)>, corners: Option<Vec<(f64, f64)>>) -> NativeNodeSource {
        NativeNodeSource { source: NodeSource { dc, ac, corners: corners.unwrap_or_default() } }
    }

    /// The value at the operating point and wherever no waveform says otherwise.
    #[getter]
    fn dc(&self) -> f64 {
        self.source.dc
    }

    /// The AC stimulus magnitude and phase in radians, when the source has one.
    #[getter]
    fn ac(&self) -> Option<(f64, f64)> {
        self.source.ac
    }

    /// The piecewise-linear corners, strictly increasing in time.
    #[getter]
    fn corners(&self) -> Vec<(f64, f64)> {
        self.source.corners.clone()
    }

    /// A readable summary of the source.
    fn __repr__(&self) -> String {
        format!("NodeSource(dc={}, ac={:?}, corners={:?})", self.source.dc, self.source.ac, self.source.corners)
    }
}
