//! `_piperine`: the private native extension of the Python host. The public facade is
//! `python/piperine/`; this crate owns the PyO3 boundary only, and the `python` feature enables
//! it. A build with the feature off leaves the ordinary Rust workspace free of Python.
//!
//! - `binding`: the `#[pymodule]` registration, with the `python` feature.
//! - `failure`: the typed failure mapping and the Python exception factory.
//! - `project`: opening a package or a lone file and checking it.
//! - `request`: the Python keyword overrides to the Rust request.
//! - `session`: opening a selected run over the host's backend and settings selection.
//!
//! The binding exposes the import surface and the failure mapping; the later tasks add the
//! result operations.

#![deny(missing_docs)]

#[cfg(any(feature = "python", test))]
mod failure;

/// The native project mirror.
#[cfg(feature = "python")]
mod project;

/// The request keyword adapter.
#[cfg(feature = "python")]
mod request;

/// The native session mirror.
#[cfg(feature = "python")]
mod session;

/// The binding module `piperine._piperine`, built only with the `python` feature.
#[cfg(feature = "python")]
mod binding {
    use pyo3::prelude::*;

    /// The module the facade imports; its version is the workspace package version.
    #[pymodule]
    fn _piperine(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))?;
        crate::failure::FailureMap::register(module)?;
        crate::project::NativeProject::register(module)?;
        crate::project::NativeChecked::register(module)?;
        crate::session::NativeSession::register(module)?;
        Ok(())
    }
}
