//! `PinPins`: where a written param lands. A run writes through its bound circuit; a description
//! (`Session::describe`) binds no circuit and writes nowhere, yet applies a host value through the same
//! code (`HostWrite`: the checks, the recompute of what a
//! placement derives from it, the table), so what it shows is what a run reads.

use piperine_solver::prelude::{ActAt, CircuitInstance, LiveTransient, ParamWrite, WriteRefusal};

/// The device pins a param write reaches.
pub(crate) trait PinPins {
    /// Whether a pin holds the param `param` of `instance`.
    fn holds(&self, instance: &str, param: &str) -> bool;

    /// What `write_together` would refuse `writes` for; nothing is written.
    fn check_together(&self, writes: &[ParamWrite]) -> Result<(), WriteRefusal>;

    /// Writes `writes` as one: every value in place, then each `where` they reach judged once, and none written when
    /// one is false.
    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal>;
}

impl PinPins for CircuitInstance {
    fn holds(&self, instance: &str, param: &str) -> bool {
        self.bound().names.params.contains_key(&(instance.to_string(), param.to_string()))
    }

    fn check_together(&self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        CircuitInstance::check_together(self, writes)
    }

    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        self.set_together(writes)
    }
}

/// A transient between two calls: a write is a host commit at the microstep after the one it is paused at (§23.1), or a value
/// before the run while it has not begun.
impl PinPins for LiveTransient {
    fn holds(&self, instance: &str, param: &str) -> bool {
        PinPins::holds(self.circuit(), instance, param)
    }

    fn check_together(&self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        LiveTransient::check_together(self, writes)
    }

    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        self.set_together(writes, ActAt::Now)
    }
}

/// The pins of a run, checked and never written: what a write would be refused for, found before anything changes.
pub(crate) struct CheckedPins<'a>(pub(crate) &'a dyn PinPins);

impl PinPins for CheckedPins<'_> {
    fn holds(&self, instance: &str, param: &str) -> bool {
        self.0.holds(instance, param)
    }

    fn check_together(&self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        self.0.check_together(writes)
    }

    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        self.0.check_together(writes)
    }
}

/// The pins of a circuit that never runs, each value held against its pin and no `where` judged: what a point of a batch is
/// tried on, whose other values may be the ones that keep a `where`.
pub(crate) struct FittedPins<'c>(pub(crate) &'c CircuitInstance);

impl PinPins for FittedPins<'_> {
    fn holds(&self, instance: &str, param: &str) -> bool {
        PinPins::holds(self.0, instance, param)
    }

    fn check_together(&self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        let fits = |(index, write): (usize, &ParamWrite)| self.0.check_fits(&write.path, &write.param, &write.value).map_err(|error| WriteRefusal::Value { index, error });
        writes.iter().enumerate().try_for_each(fits)
    }

    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        self.check_together(writes)
    }
}

/// No circuit: a description. No pin holds a param, so nothing is checked against a pin and nothing is written.
#[derive(Debug, Default)]
pub(crate) struct Unbound;

impl PinPins for Unbound {
    fn holds(&self, _instance: &str, _param: &str) -> bool {
        false
    }

    fn check_together(&self, _writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        Ok(())
    }

    fn write_together(&mut self, _writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        Ok(())
    }
}
