//! `Advanced`: what a host that runs an analysis of its own reads of a session, below the calls of `Session`.

use piperine_ir::Ir;
use piperine_solver::prelude::CircuitInstance;

use crate::session::Session;

/// The bound circuit and the elaborated design of a session.
pub struct Advanced;

impl Advanced {
    /// The bound circuit of `session`, for a host that runs an analysis of its own; `None` once the session has run.
    pub fn circuit(session: &mut Session) -> Option<&mut CircuitInstance> {
        session.circuit()
    }

    /// The elaborated design of `session`.
    pub fn ir(session: &Session) -> &Ir {
        session.ir()
    }
}
