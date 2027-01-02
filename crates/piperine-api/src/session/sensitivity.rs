//! The DC sensitivity of the printed signals to params.

use piperine_solver::prelude::{CurrentOutput, CircuitNet, MissingGradient, NodeIdentifier, SensitivityAnalysisOptions, SensitivityResult, Solver, VariableOutput};

use super::{ParamPath, Session};
use super::run::AnalysisRun;
use crate::failure::Failure;
use crate::probe::Probe;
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
    pub(super) fn solve(self) -> Result<(), Failure> {
        let AnalysisRun { session, circuit, delivery, design, mut rows, .. } = self.run;
        let nets = circuit.nets();
        // a printed signal is a solved net, or a current that is a sum, which the solver differentiates through its parts and
        // keeps under the probe's own label, or an explicit node, whose value it differentiates and keeps under that label too
        let mut outputs: Vec<CircuitNet> = Vec::new();
        let mut variables = Vec::new();
        let mut currents = Vec::new();
        let mut keys = Vec::with_capacity(session.probes.len());
        let mut differences = Vec::new();
        for probe in &session.probes {
            if let Probe::Current { .. } = probe {
                keys.push(probe.label());
                currents.push(CurrentOutput { label: probe.label(), parts: probe.current_parts(&circuit)? });
            } else if let Probe::OperatingPointVariable { instance, name, is_signal: true, .. } = probe {
                keys.push(probe.label());
                variables.push(VariableOutput { instance: instance.clone(), name: name.clone(), label: probe.label() });
            } else if probe.is_ground() {
                // the potential of ground is 0 whatever the params are: there is nothing to differentiate
                keys.push(probe.label());
            } else if let Probe::Node { id, minus, .. } = probe {
                // the two nets of a potential: the derivative of the probe is the difference of theirs
                let side = |node: &NodeIdentifier| {
                    let alone = Probe::Node { path: probe.label(), id: node.clone(), minus: None };
                    (!node.is_ground()).then(|| Session::net_of(&nets, &alone)).transpose()
                };
                let sides = [side(id), minus.as_ref().map_or(Ok(None), side)];
                let [plus, minus] = sides;
                let (plus, minus) = (plus?, minus?);
                let label = |net: &Option<CircuitNet>| net.as_ref().map(|net| net.label().to_string());
                keys.push(probe.label());
                differences.push(Difference { key: probe.label(), plus: label(&plus), minus: label(&minus) });
                for net in [plus, minus].into_iter().flatten() {
                    // one output however many probes read it: the solver adds up what stands under one key
                    if outputs.iter().all(|held| held.label() != net.label()) {
                        outputs.push(net);
                    }
                }
            } else {
                let net = Session::net_of(&nets, probe)?;
                keys.push(net.label().to_string());
                if outputs.iter().all(|held| held.label() != net.label()) {
                    outputs.push(net);
                }
            }
        }
        let params = session.gradients.paths().iter().map(|path| (path.instance.clone(), path.param.clone())).collect();
        let moved = session.moved_design(&circuit)?;
        let mut solver = Solver::new(circuit).with_context(session.context.clone()).with_sink(delivery).build();
        let mut result = solver
            .sensitivity(SensitivityAnalysisOptions::new(outputs, params).with_currents(currents).with_variables(variables).with_design(moved))
            .and_then(|sens| sens.solve())
            .map_err(|error| Failure::from_fault("sens", error, None, &design, session.tick_resolution()))?;
        // every difference is read from the derivatives the solver gave before any is written under a probe's label
        let formed: Vec<_> = differences.into_iter().map(|difference| difference.of(&result, session.gradients.paths())).collect();
        formed.into_iter().for_each(|difference| difference.write(&mut result));
        rows.give(Table::sensitivities(&session.probes, &keys, session.gradients.paths(), &result)?);
        Ok(())
    }
}

/// The potential one printed probe shows, as the nets whose derivatives it is read from.
struct Difference {
    /// The key its derivatives stand under: the probe's label.
    key: String,
    /// The output of the node, `None` for ground.
    plus: Option<String>,
    /// The output of the node it is read against, `None` for ground.
    minus: Option<String>,
}

impl Difference {
    /// The derivative of this potential by each of `params`: the first side's less the second's, and missing where either is.
    fn of(&self, result: &SensitivityResult, params: &[ParamPath]) -> FormedDifference {
        let found = params.iter().map(|param| {
            let key = (self.key.clone(), param.label());
            let side = |output: &Option<String>| match output {
                None => Ok(Some(0.0)),
                Some(output) => match result.missing(output, &param.instance, &param.param) {
                    Some(missing) => Err(missing.clone()),
                    None => Ok(result.get(output, &param.instance, &param.param)),
                },
            };
            let value = side(&self.plus).and_then(|plus| side(&self.minus).map(|minus| plus.zip(minus).map(|(plus, minus)| plus - minus)));
            (key, value)
        });
        FormedDifference { found: found.collect() }
    }
}

/// The derivatives of one [`Difference`], ready to stand in a result.
struct FormedDifference {
    /// By key, the derivative, why there is none, or `None` when a side holds none.
    found: Vec<((String, String), Result<Option<f64>, MissingGradient>)>,
}

impl FormedDifference {
    /// Puts them in `result`, in the place of what stood under the keys.
    fn write(self, result: &mut SensitivityResult) {
        for (key, value) in self.found {
            result.derivatives.remove(&key);
            result.missing.remove(&key);
            match value {
                Ok(Some(value)) => {
                    result.derivatives.insert(key, value);
                }
                Ok(None) => {}
                Err(missing) => {
                    result.missing.insert(key, missing);
                }
            }
        }
    }
}
