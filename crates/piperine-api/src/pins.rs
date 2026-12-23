//! `PinPins`: where a written param lands. A run writes through its bound circuit; a description
//! (`Session::describe`) binds no circuit and writes nowhere, yet applies a host value through the same
//! code (`HostWrite`: the checks, the recompute of what a
//! placement derives from it, the table), so what it shows is what a run reads.

use piperine_solver::prelude::{CircuitInstance, ParamWrite, WriteRefusal};

/// The device pins a param write reaches.
pub(crate) trait PinPins {
    /// Whether a pin holds the param `param` of `instance`.
    fn holds(&self, instance: &str, param: &str) -> bool;

    /// Writes `writes` as one: every value in place, then each `where` they reach judged once, and none written when
    /// one is false.
    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal>;
}

impl PinPins for CircuitInstance {
    fn holds(&self, instance: &str, param: &str) -> bool {
        self.bound().names.params.contains_key(&(instance.to_string(), param.to_string()))
    }

    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        self.set_together(writes)
    }
}

/// No circuit: a description. No pin holds a param, so nothing is checked against a pin and nothing is written.
#[derive(Debug, Default)]
pub(crate) struct Unbound;

impl PinPins for Unbound {
    fn holds(&self, _instance: &str, _param: &str) -> bool {
        false
    }

    fn write_together(&mut self, _writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        Ok(())
    }
}
