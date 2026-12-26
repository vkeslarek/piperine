//! The native verdict: the Rust `Verdict` of a completed run as its Python mirror. The verdict
//! is Rust's, including the target margins that never fail a run and the model `fatal` record that
//! is an outcome rather than an exception.

use piperine_api::Verdict;
use pyo3::prelude::*;

use crate::record::{NativeRecord, NativeRecords};

/// The native mirror of a completed run's verdict.
#[pyclass(module = "piperine._piperine", name = "_Verdict")]
pub(crate) struct NativeVerdict {
    /// The Rust verdict this object owns.
    pub(crate) verdict: Verdict,
}

impl NativeVerdict {
    /// Registers the verdict class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeVerdict>()
    }
}

#[pymethods]
impl NativeVerdict {
    /// Whether no check failed and the model called no `fatal`.
    #[getter]
    fn passed(&self) -> bool {
        self.verdict.passed()
    }

    /// How many `require` records the run wrote, passing ones included.
    #[getter]
    fn checks(&self) -> usize {
        self.verdict.checks()
    }

    /// The failing `require` records, in the order they were written.
    #[getter]
    fn failed(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeRecord>>> {
        NativeRecords::of(py, self.verdict.failed())
    }

    /// The first `sim` record whose `failed` is true, when the model called `fatal`.
    #[getter]
    fn fatal(&self, py: Python<'_>) -> PyResult<Option<Py<NativeRecord>>> {
        self.verdict.fatal().map(|record| Py::new(py, NativeRecord { record: record.clone() })).transpose()
    }

    /// The last margin of each target of each instance, by its full path, in the order of its first record.
    #[getter]
    fn targets(&self) -> Vec<(String, f64)> {
        self.verdict.targets().iter().map(|target| (target.label(), target.margin)).collect()
    }

    /// The hits of each cover, in the order of its first record.
    #[getter]
    fn covers(&self) -> Vec<(String, usize)> {
        self.verdict.covers().to_vec()
    }

    /// A readable summary of the verdict.
    fn __repr__(&self) -> String {
        format!("Verdict(passed={}, checks={}, failed={}, targets={})", self.verdict.passed(), self.verdict.checks(), self.verdict.failed().len(), self.verdict.targets().len())
    }
}
