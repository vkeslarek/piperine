//! What a top-level `in` port starts at (part VIII §23.1 rule 9): its `= value`, else the value the host gave it before the
//! analysis, else the `Default` of its type, else the analysis is refused. The elaborator gives the first and the third to the
//! port's carrier; the host's is a write the circuit holds.

use piperine_ir::{CarrierRole, StartItem};
use piperine_solver::prelude::CircuitInstance;

use super::Session;
use crate::failure::Failure;

impl Session {
    /// `E0187` naming the first `in` port of the top that holds no value when the analysis starts: no
    /// initial value (`= value`, or the `Default` of its type) and no value the host wrote before
    /// the run (`drive` at 0). Nothing writes such a port, so it has no value to start from.
    pub(super) fn require_inputs(&self, circuit: &CircuitInstance) -> Result<(), Failure> {
        let top = self.ir().top();
        let silent = top.body().carriers().iter().enumerate().find(|(index, c)| c.role == CarrierRole::In && !top.body().has_initial_value(StartItem::Carrier(*index as u32)) && !circuit.net_written(&format!("{}.{}", top.path(), c.name)));
        match silent {
            Some((_, port)) => Err(Failure::Host {
                code: "E0187",
                message: format!("the `in` port `{}` of the top `{}` has no initial value, no `Default` and no value from the host: give it `= value`, or `drive` it at 0 before the run", port.name, top.path()),
            }),
            None => Ok(()),
        }
    }
}
