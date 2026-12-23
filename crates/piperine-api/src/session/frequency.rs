//! The analyses over frequency: the small-signal `ac` sweep and the `noise` density.

use piperine_solver::prelude::{NodeIdentifier, NoiseAnalysisOptions, Solver};

use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::noise::{NoiseOutput, NoiseReport};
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
    pub(super) fn ac(self, from: f64, to: f64, grid: RequestGrid) -> Result<Table, Failure> {
        let AnalysisRun { session, circuit, delivery, design, .. } = self.run;
        let options = grid.sweep(from, to);
        // the terms of each printed branch that is no potential branch, whose phasors the sweep gives
        let flows = session.probes.iter().map(|probe| probe.flow_outputs(&circuit)).collect::<Result<Vec<_>, Failure>>()?;
        let asked = flows.concat();
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let result = solver.ac().and_then(|ac| ac.with_terms(asked).solve_sweep(options)).map_err(|error| Failure::from_fault("ac", error, None, &design))?;
        // an operating-point variable holds its value at the operating point the sweep is linearized at (§21 rule 6)
        let circuit = solver.circuit();
        let variable = |instance: &str, name: &str| circuit.bound().analog.var(instance, name).map(<[u8]>::to_vec);
        Table::frequency(&session.probes, &result, &flows, &variable)
    }

    /// The `noise` density of the output the run resolved, from `from` to `to` hertz.
    pub(super) fn noise(self, from: f64, to: f64, grid: RequestGrid) -> Result<Table, Failure> {
        let AnalysisRun { session, circuit, delivery, design, .. } = self.run;
        let probe = session.noise.as_ref().ok_or_else(|| Failure::Backend("a noise run resolved no output".into()))?;
        let (output_node, reference_node, output_flow) = match &probe.output {
            NoiseOutput::Potential { plus, minus } => (plus.clone(), minus.clone(), None),
            NoiseOutput::Flow(flow) => (NodeIdentifier::Gnd, NodeIdentifier::Gnd, Some(flow.clone())),
        };
        let options = NoiseAnalysisOptions { sweep_options: grid.sweep(from, to), output_node, reference_node, input_source_name: probe.input.clone(), output_flow };
        let unit = probe.unit();
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let result = solver.noise(options).and_then(|mut noise| noise.solve()).map_err(|error| Failure::from_fault("noise", error, None, &design))?;
        let report = NoiseReport::of(&result, unit);
        let circuit = solver.circuit();
        let variable = |instance: &str, name: &str| circuit.bound().analog.var(instance, name).map(<[u8]>::to_vec);
        let table = Table::noise(&report).with_operating_point_variables(&session.probes, &variable)?;
        session.outcome.noise = Some(report);
        Ok(table)
    }
}
