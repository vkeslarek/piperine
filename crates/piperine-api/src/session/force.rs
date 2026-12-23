//! Force and release (§23.1 rule 3): the host lays a value over a discrete carrier, or holds a node at a voltage, whatever
//! drives it, until it lets go.

use super::Session;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::run_control::{At, SessionCall};

impl Session {
    /// Lets the host force the node `node` later: said before the run, because the circuit gets one unknown more.
    pub fn forceable(&mut self, node: &str) -> Result<(), Failure> {
        let _ = node;
        self.admit(SessionCall::Forceable)?;
        Err(SessionCall::Forceable.not_written("T19"))
    }

    /// Forces the carrier, the element of a carrier array or the forceable node `path` to `value` from `at` until its release.
    pub fn force(&mut self, path: &str, value: HostValue, at: At) -> Result<(), Failure> {
        let _ = (path, value, at);
        self.admit(SessionCall::Force)?;
        Err(SessionCall::Force.not_written("T19"))
    }

    /// Releases what `force` holds at `path`: it takes the value its drives give.
    pub fn release(&mut self, path: &str, at: At) -> Result<(), Failure> {
        let _ = (path, at);
        self.admit(SessionCall::Release)?;
        Err(SessionCall::Release.not_written("T19"))
    }

    /// Whether a carrier is forced, or will be: a run that starts so is not fused (`FusionOff::Interactive`).
    pub(crate) fn forces_a_carrier(&self) -> bool {
        false
    }
}
