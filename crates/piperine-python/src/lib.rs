//! `_piperine`: the private native extension of the Python host. The public facade is
//! `python/piperine/`; this crate owns the PyO3 boundary only, and the `python` feature enables
//! it. A build with the feature off leaves the ordinary Rust workspace free of Python.
//!
//! The extension exposes the import surface only; T6 adds the typed failures, and the later
//! tasks the project, session and result bindings.

#![deny(missing_docs)]

/// The extension module `piperine._piperine`, built only with the `python` feature.
#[cfg(feature = "python")]
mod extension {
    use pyo3::prelude::*;

    /// The module the facade imports; its version is the workspace package version.
    #[pymodule]
    fn _piperine(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))?;
        Ok(())
    }
}
