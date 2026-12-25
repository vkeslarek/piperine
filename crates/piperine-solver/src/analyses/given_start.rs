//! The start values an operating point is given for its nodes (docs/spec §16 step 3): the host's nodeset and the nodes' own
//! `= value`. They choose the solution of a circuit that has more than one, so they must reach the devices: the circuit is
//! first solved with each value held, by a source strong enough to win over the circuit and weak enough to share a node with
//! a potential source, and then solved as it is from there (ngspice holds `.nodeset` through `MODEINITJCT` and
//! `MODEINITFIX`, `cktload.c`).

use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::netlist::AnalogReference;

/// The given start values of an operating point and whether they are held now.
#[derive(Default)]
pub(crate) struct GivenStart {
    /// The value given for each node.
    values: Vec<InitialValue<AnalogReference, f64>>,
    /// Whether the solve under way holds them.
    is_held: bool,
}

impl GivenStart {
    /// The conductance of the source that holds a value, siemens (`cktload.c`: 1e10).
    const HOLDING_CONDUCTANCE: f64 = 1e10;

    /// The start of `values`, but for the unknowns `held`, which the whole operating point holds already.
    pub(crate) fn new(values: &[InitialValue<AnalogReference, f64>], held: &[usize]) -> GivenStart {
        let is_free = |value: &&InitialValue<AnalogReference, f64>| value.reference.index().is_some_and(|row| !held.contains(&row));
        GivenStart { values: values.iter().filter(is_free).cloned().collect(), is_held: false }
    }

    /// Whether no value is given.
    pub(crate) fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Holds the values in the solves that follow, or lets them go.
    pub(crate) fn hold(&mut self, is_held: bool) {
        self.is_held = is_held;
    }

    /// The matrix positions the held values stamp.
    pub(crate) fn positions(&self) -> impl Iterator<Item = (AnalogReference, AnalogReference)> {
        self.values.iter().map(|value| (value.reference.clone(), value.reference.clone()))
    }

    /// Adds the source of each value to `stamps` while they are held.
    pub(crate) fn stamp(&self, stamps: &mut Vec<Stamp<AnalogReference, f64>>) {
        for given in self.values.iter().filter(|_| self.is_held) {
            stamps.push(Stamp::Matrix(given.reference.clone(), given.reference.clone(), Self::HOLDING_CONDUCTANCE));
            stamps.push(Stamp::RightHandSide(given.reference.clone(), Self::HOLDING_CONDUCTANCE * given.value));
        }
    }
}
