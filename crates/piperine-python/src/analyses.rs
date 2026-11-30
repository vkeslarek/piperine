//! The analysis results beyond the table: the Rust `NoiseReport` a noise run keeps, with its
//! frequencies, densities, band totals, groups and unit. The facade `piperine.session` exposes it
//! beside the table; this module only moves the host's report across the boundary.

use piperine_api::noise::NoiseReport;
use pyo3::prelude::*;

/// The native mirror of a noise run's report.
#[pyclass(module = "piperine._piperine", name = "_NoiseReport")]
pub(crate) struct NativeNoiseReport {
    /// The Rust report this object owns.
    pub(crate) report: NoiseReport,
}

impl NativeNoiseReport {
    /// Registers the report class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeNoiseReport>()
    }
}

#[pymethods]
impl NativeNoiseReport {
    /// The frequencies of the sweep, hertz.
    #[getter]
    fn frequencies(&self) -> Vec<f64> {
        self.report.frequencies.clone()
    }

    /// The output density at each frequency.
    #[getter]
    fn output(&self) -> Vec<f64> {
        self.report.output.clone()
    }

    /// With an input, the output density referred to it at each frequency.
    #[getter]
    fn input(&self) -> Option<Vec<f64>> {
        self.report.input.clone()
    }

    /// The band total of the output noise.
    #[getter]
    fn output_total(&self) -> f64 {
        self.report.output_total
    }

    /// With an input, the band total of the input-referred noise.
    #[getter]
    fn input_total(&self) -> Option<f64> {
        self.report.input_total
    }

    /// Each group's density at each frequency, in first-seen order.
    #[getter]
    fn groups(&self) -> Vec<(String, Vec<f64>)> {
        self.report.groups.clone()
    }

    /// The unit of the densities.
    #[getter]
    fn unit(&self) -> &'static str {
        self.report.unit
    }

    /// A readable summary of the report.
    fn __repr__(&self) -> String {
        format!("NoiseReport(frequencies={}, unit={:?}, output_total={})", self.report.frequencies.len(), self.report.unit, self.report.output_total)
    }
}
