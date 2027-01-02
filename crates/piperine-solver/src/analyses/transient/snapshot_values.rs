//! The values of a recorded step, written from one table of the unknowns.

use std::collections::HashMap;
use std::sync::Arc;

use ndarray::ArrayView1;
use piperine_analog_solver::netlist::{AnalogNetlist, AnalogVariable};

/// The unknowns of the circuit as a step records them, each with its row in the value: a step's values are a copy of this map
/// with each row replaced by the solution's value there, so no name is hashed again at each step.
pub(super) struct SnapshotValues {
    rows: HashMap<Arc<AnalogVariable>, f64>,
}

impl SnapshotValues {
    /// The table of `netlist`. A row is far below 2^53, so `f64` holds it exactly.
    pub(super) fn of(netlist: &AnalogNetlist) -> Self {
        let references = netlist.all_references();
        let rows = references.into_iter().filter_map(|reference| Some((reference.variable().clone(), reference.index()? as f64))).collect();
        Self { rows }
    }

    /// Every unknown's value in `solution`.
    pub(super) fn at(&self, solution: ArrayView1<'_, f64>) -> HashMap<Arc<AnalogVariable>, f64> {
        let mut values = self.rows.clone();
        for value in values.values_mut() {
            *value = solution[*value as usize];
        }
        values
    }
}
