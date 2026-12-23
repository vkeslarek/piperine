//! The S-parameters of an `sp` run: the scattering matrix between the ports the run names, over its frequencies.

use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::request::RequestGrid;
use crate::table::Table;

/// Runs an `sp` request.
pub(super) struct ScatteringRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> ScatteringRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        ScatteringRunner { run }
    }

    /// The scattering matrix between `ports`, each with its reference impedance of `z0`, from `from` to `to` hertz on `grid`.
    pub(super) fn solve(self, ports: &[String], z0: &[f64], from: f64, to: f64, grid: RequestGrid) -> Result<Table, Failure> {
        let message = format!(
            "run `{}`: the `sp` analysis is not implemented yet (host-analyses T13): {} ports of {z0:?} ohms, {} frequencies from {from:e} to {to:e} Hz",
            self.run.session.spec.name,
            ports.len(),
            grid.steps(from, to)
        );
        Err(Failure::Host { code: "P0001", message })
    }
}
