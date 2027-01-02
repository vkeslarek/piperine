//! The analysis results beyond the table: the Rust `NoiseReport` a noise run keeps, with its
//! frequencies, densities, band totals, groups and unit, and the Fourier tables of a run with the key
//! `fourier`. The facade `piperine.session` and `piperine.fourier` expose them; this module only moves
//! the host's reports across the boundary.

use piperine_api::noise::NoiseReport;
use piperine_api::{Fourier, FourierRequest, FourierTable};
use pyo3::prelude::*;

use crate::failure::FailureMap;
use crate::table::NativeTable;

/// One row of a Fourier table: index, frequency, magnitude, phase, normalized magnitude, normalized phase.
type HarmonicRow = (u32, f64, f64, f64, f64, f64);

/// One Fourier table as the facade reads it: signal, rows, `thd`, `hd2`, `hd3` and the table's warning.
pub(crate) type FourierSections = (String, Vec<HarmonicRow>, f64, f64, f64, Option<String>);

/// The Fourier computation of the Rust host, and the crossing of its tables.
#[pyclass(module = "piperine._piperine", name = "_Fourier")]
pub(crate) struct NativeFourier;

impl NativeFourier {
    /// Registers the class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeFourier>()
    }

    /// The values of `table`, bit for bit.
    pub(crate) fn sections(table: &FourierTable) -> FourierSections {
        let rows = table
            .harmonics
            .iter()
            .map(|row| (row.index, row.frequency, row.magnitude, row.phase, row.normalized_magnitude, row.normalized_phase))
            .collect();
        (table.signal.clone(), rows, table.thd, table.hd2, table.hd3, table.warning())
    }
}

#[pymethods]
impl NativeFourier {
    /// The Fourier table of the column `signal` of `table` over the last period of `fundamental`.
    #[staticmethod]
    fn of(py: Python<'_>, table: PyRef<'_, NativeTable>, signal: &str, fundamental: f64, harmonics: u32) -> PyResult<FourierSections> {
        let mut request = FourierRequest::new(fundamental);
        request.harmonics = harmonics;
        Fourier::of(&table.table, signal, &request).map(|found| NativeFourier::sections(&found)).map_err(|failure| FailureMap::raised(py, &failure))
    }
}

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
