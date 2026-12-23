//! The waits of `Session::run_until` read against the design: each names a carrier, a stream, a time or a potential.

use piperine_solver::prelude::HostWait;

use super::Session;
use crate::failure::Failure;
use crate::run_control::{SessionCall, Wait};

impl Session {
    /// Refuses a wait that names nothing of the design or does not fit what it names. It reads the design alone, so a call
    /// is refused before the circuit is bound again or anything runs.
    pub(crate) fn check_waits(&self, waits: &[Wait]) -> Result<(), Failure> {
        let _ = waits;
        Err(SessionCall::RunUntil.not_written("T20"))
    }

    /// `waits`, checked, as the solver takes them: their nets and unknowns are those of the circuit the session holds now.
    pub(crate) fn host_waits(&self, waits: &[Wait]) -> Result<Vec<HostWait>, Failure> {
        let _ = waits;
        Err(SessionCall::RunUntil.not_written("T20"))
    }
}
