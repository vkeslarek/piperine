//! The analyses over frequency: the small-signal `ac` sweep and the `noise` density.

use piperine_solver::prelude::Solver;

use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::noise::NoiseReport;
use crate::request::RequestGrid;
use crate::table::Table;

/// Runs an `ac` or a `noise` request.
pub(super) struct FrequencyRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> FrequencyRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        FrequencyRunner { run }
    }

    /// The `ac` sweep from `from` to `to` hertz.
    pub(super) fn ac(self, from: f64, to: f64, grid: RequestGrid) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, mut rows, .. } = self.run;
        let options = grid.sweep(from, to);
        // the terms of each printed branch that is no potential branch and of each explicit node, whose phasors the sweep gives
        let flows = session.probes.iter().map(|probe| probe.phasor_outputs(&circuit)).collect::<Result<Vec<_>, Failure>>()?;
        let asked = flows.concat();
        let probes = &session.probes;
        rows.give(Table::frequency_columns(probes)?);
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let solved = solver.ac().and_then(|ac| {
            ac.with_terms(asked).solve_sweep_observed(options, &mut |step, circuit| {
                // an operating-point variable holds its value at the operating point the sweep is linearized at (§21 rule 6)
                let variable = |instance: &str, name: &str| circuit.bound().analog.variable(instance, name).cloned();
                rows.push_read(Table::frequency_row(probes, step, &flows, &variable));
            })
        });
        rows.finish()?;
        solved.map_err(|error| Failure::from_fault("ac", error, None, &design, session.tick_resolution()))?;
        Ok(())
    }

    /// The `noise` density of the output the run resolved, from `from` to `to` hertz. A run that is stopped keeps its rows
    /// and reports no band total.
    pub(super) fn noise(self, from: f64, to: f64, grid: RequestGrid) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, mut rows, .. } = self.run;
        let probe = session.noise.as_ref().ok_or_else(|| Failure::Backend("a noise run resolved no output".into()))?;
        let options = probe.options(grid.sweep(from, to));
        let unit = probe.unit();
        let probes = &session.probes;
        let mut header = Table::noise_columns(options.input_source_name.is_some());
        header.extend_columns(Table::held_columns(probes));
        rows.give(header);
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let solved = solver.noise(options).and_then(|mut noise| {
            noise.solve_observed(&mut |point, circuit| {
                let variable = |instance: &str, name: &str| circuit.bound().analog.variable(instance, name).cloned();
                // the densities are the roots of the solver's powers, as `NoiseReport` gives them
                let mut row = Table::noise_row(point.frequency, point.output_squared.sqrt(), point.input_squared.map(f64::sqrt));
                rows.push_read(Table::operating_point_cells(probes, &variable).map(|cells| {
                    row.extend(cells);
                    row
                }));
            })
        });
        rows.finish()?;
        let result = solved.map_err(|error| Failure::from_fault("noise", error, None, &design, session.tick_resolution()))?;
        session.outcome.noise = Some(NoiseReport::of(&result, unit));
        Ok(())
    }
}
