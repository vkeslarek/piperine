//! `_piperine`: the private native extension of the Python host. The public facade is
//! `python/piperine/`; this crate owns the PyO3 boundary only, and the `python` feature enables
//! it. A build with the feature off leaves the ordinary Rust workspace free of Python.
//!
//! - `binding`: the `#[pymodule]` registration, with the `python` feature.
//! - `failure`: the typed failure mapping and the Python exception factory.
//! - `project`: opening a package or a lone file and checking it.
//! - `request`: the Python keyword overrides to the Rust request.
//! - `design`: a design built once that opens sessions, and the token that cancels a run.
//! - `session`: opening a selected run over the host's settings.
//! - `batch`: a sweep, a Monte Carlo run and an optimization over one compiled design, and their reports.
//! - `control`: the arguments and answers of a run in pieces.
//! - `sink`: what a run shows a Python sink, between the worker and the calling thread.
//! - `signal_wait`: the wait of the calling thread on a running analysis, which `KeyboardInterrupt` cancels.
//! - `record`: the Python mirror of one delivered record.
//! - `table`: the typed result table as columns of cells.
//! - `value`: one typed cell or record field as its Python value.
//! - `verdict`: the Rust verdict of a completed run.
//! - `analyses`: the noise report and the Fourier tables of a session.
//! - `gradients`: the derivatives of a run's records and signals.
//! - `metadata`: the params, ports and record streams of a session's design.
//! - `source`: the node sources a session schedules.
//!
//! The binding exposes the import surface, the failure mapping and the result path.
//!
//! Data path: `NativeProject` → `NativeSession` → `NativeTable`, whose failures are a `Failure`.

#![deny(missing_docs)]

#[cfg(any(feature = "python", test))]
mod failure;

/// The native project mirror.
#[cfg(feature = "python")]
mod project;

/// The request keyword adapter.
#[cfg(feature = "python")]
mod request;

/// The native compiled design and the cancel token.
#[cfg(feature = "python")]
mod design;

/// The native session mirror.
#[cfg(feature = "python")]
mod session;

/// The arguments and answers of a run in pieces.
#[cfg(feature = "python")]
mod control;

/// The sink of a run, relayed to the calling thread.
#[cfg(feature = "python")]
mod sink;

/// The wait that reads signals while an analysis runs.
#[cfg(feature = "python")]
mod signal_wait;

/// The native batch calls and their reports.
#[cfg(feature = "python")]
mod batch;

/// The native record mirror.
#[cfg(feature = "python")]
mod record;

/// The native metadata of a session.
#[cfg(feature = "python")]
mod metadata;

/// The native node source.
#[cfg(feature = "python")]
mod source;

/// The derivatives of a run.
#[cfg(feature = "python")]
mod gradients;

/// The analysis results beyond the table.
#[cfg(feature = "python")]
mod analyses;

/// The native result table.
#[cfg(feature = "python")]
mod table;

/// The typed value conversion.
#[cfg(feature = "python")]
mod value;

/// The verdict of a completed run.
#[cfg(feature = "python")]
mod verdict;

/// The binding module `piperine._piperine`, built only with the `python` feature.
#[cfg(feature = "python")]
mod binding {
    use pyo3::prelude::*;

    /// The module the facade imports; its version is the workspace package version.
    #[pymodule]
    fn _piperine(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))?;
        crate::project::NativeProject::register(module)?;
        crate::project::NativeChecked::register(module)?;
        crate::design::NativeCompiledDesign::register(module)?;
        crate::design::NativeCancelToken::register(module)?;
        crate::session::NativeSession::register(module)?;
        crate::batch::NativePointResult::register(module)?;
        crate::batch::NativeDraw::register(module)?;
        crate::batch::NativeMonteCarloReport::register(module)?;
        crate::batch::NativeOptimizeReport::register(module)?;
        crate::record::NativeRecord::register(module)?;
        crate::metadata::NativeMetadata::register(module)?;
        crate::metadata::NativeParamInfo::register(module)?;
        crate::metadata::NativePortInfo::register(module)?;
        crate::metadata::NativeStreamInfo::register(module)?;
        crate::metadata::NativeAliasInfo::register(module)?;
        crate::metadata::NativeItemInfo::register(module)?;
        crate::metadata::NativeSiteInfo::register(module)?;
        crate::source::NativeNodeSource::register(module)?;
        crate::analyses::NativeNoiseReport::register(module)?;
        crate::analyses::NativeFourier::register(module)?;
        crate::table::NativeTable::register(module)?;
        crate::verdict::NativeVerdict::register(module)?;
        Ok(())
    }
}
