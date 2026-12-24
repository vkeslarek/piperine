//! The DC sensitivity of the printed signals to params.

use piperine_solver::prelude::{CircuitNet, SensitivityAnalysisOptions, Solver};

use super::Session;
use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::table::Table;

/// Runs a `sens` request.
pub(super) struct SensitivityRunner<'s> {
    run: AnalysisRun<'s>,
}

impl<'s> SensitivityRunner<'s> {
    /// A runner over `run`.
    pub(super) fn new(run: AnalysisRun<'s>) -> Self {
        SensitivityRunner { run }
    }

    /// The sensitivity of each printed signal to each param `wrt` names.
    pub(super) fn solve(self) -> Result<Table, Failure> {
        let AnalysisRun { session, circuit, delivery, design, .. } = self.run;
        let nets = circuit.nets();
        // a printed signal is a solved net, or the current of a branch that is no potential branch, which the solver
        // differentiates through its terms and keeps under `i(<instance>)`, the probe's own label
        let flows = session.probes.iter().map(|probe| probe.flow_outputs(&circuit)).collect::<Result<Vec<_>, Failure>>()?;
        let mut outputs: Vec<CircuitNet> = Vec::new();
        let mut keys = Vec::with_capacity(session.probes.len());
        for (probe, terms) in session.probes.iter().zip(&flows) {
            // the potential of ground is 0 whatever the params are: there is nothing to differentiate
            if probe.is_ground() {
                keys.push(probe.label());
            } else if terms.is_empty() {
                let net = Session::net_of(&nets, probe)?;
                keys.push(net.label().to_string());
                outputs.push(net);
            } else {
                keys.push(probe.label());
            }
        }
        let params = session.with_respect_to.iter().map(|path| (path.instance.clone(), path.param.clone())).collect();
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let result = solver
            .sensitivity(SensitivityAnalysisOptions::new(outputs, params).with_terms(flows.concat()))
            .and_then(|sens| sens.solve())
            .map_err(|error| Failure::from_fault("sens", error, None, &design))?;
        Table::sensitivities(&session.probes, &keys, &session.with_respect_to, &result)
    }
}
