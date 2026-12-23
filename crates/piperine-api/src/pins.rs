//! `PinPins`: where a written param lands. A run writes through its bound circuit; a description
//! (`Session::describe`) binds no circuit and writes nowhere, yet applies a host value through the same
//! code (`Session::set_param`, `set_leaf`, `set_text_param`: the checks, the recompute of what a
//! placement derives from it, the table), so what it shows is what a run reads.

use piperine_solver::prelude::{ActAt, CircuitInstance, HostParamWrite, LiveAction, LiveTransient, ParamValue, SetOutcome};

/// The device pins a param write reaches.
pub(crate) trait PinPins {
    /// Whether a pin holds the param `param` of `instance`.
    fn holds(&self, instance: &str, param: &str) -> bool;

    /// Checks `value` against the param's own `where` without writing it; the refusal as text.
    fn check(&self, instance: &str, param: &str, value: &ParamValue) -> Result<(), String>;

    /// Writes `value` to the pin of `param` of `instance`; the refusal as text.
    fn write(&mut self, instance: &str, param: &str, value: ParamValue) -> Result<(), String>;
}

impl PinPins for CircuitInstance {
    fn holds(&self, instance: &str, param: &str) -> bool {
        self.bound().names.params.contains_key(&(instance.to_string(), param.to_string()))
    }

    fn check(&self, instance: &str, param: &str, value: &ParamValue) -> Result<(), String> {
        self.check_set(instance, param, value).map_err(|error| error.to_string())
    }

    fn write(&mut self, instance: &str, param: &str, value: ParamValue) -> Result<(), String> {
        self.set(instance, param, value).map_err(|error| error.to_string())
    }
}

/// A transient between two calls: a write is a host commit at the microstep after the one it is paused at (§23.1), or a value
/// before the run while it has not begun.
impl PinPins for LiveTransient {
    fn holds(&self, instance: &str, param: &str) -> bool {
        self.circuit().holds(instance, param)
    }

    fn check(&self, instance: &str, param: &str, value: &ParamValue) -> Result<(), String> {
        self.check_set(instance, param, value).map_err(|error| error.to_string())
    }

    fn write(&mut self, instance: &str, param: &str, value: ParamValue) -> Result<(), String> {
        let action = LiveAction::Set { path: instance.to_string(), param: param.to_string(), value };
        match self.act(&action, ActAt::Now).map_err(|error| error.to_string())? {
            SetOutcome::Committed => Ok(()),
            SetOutcome::Refused { reason } => Err(reason),
            SetOutcome::Reshape { instance } => Err(format!("the write would need instance {instance} in another shape")),
        }
    }
}

/// The pins of a run, checked and never written: what a write would be refused for, found before anything changes.
pub(crate) struct CheckedPins<'a>(pub(crate) &'a dyn PinPins);

impl PinPins for CheckedPins<'_> {
    fn holds(&self, instance: &str, param: &str) -> bool {
        self.0.holds(instance, param)
    }

    fn check(&self, instance: &str, param: &str, value: &ParamValue) -> Result<(), String> {
        self.0.check(instance, param, value)
    }

    fn write(&mut self, instance: &str, param: &str, value: ParamValue) -> Result<(), String> {
        self.0.check(instance, param, &value)
    }
}

/// No circuit: a description. No pin holds a param, so nothing is checked against a pin and nothing is written.
#[derive(Debug, Default)]
pub(crate) struct Unbound;

impl PinPins for Unbound {
    fn holds(&self, _instance: &str, _param: &str) -> bool {
        false
    }

    fn check(&self, _instance: &str, _param: &str, _value: &ParamValue) -> Result<(), String> {
        Ok(())
    }

    fn write(&mut self, _instance: &str, _param: &str, _value: ParamValue) -> Result<(), String> {
        Ok(())
    }
}

/// The pins of a circuit, their writes gathered and none made: what several params of one request, or of one point of a batch,
/// go through, so that no `where` is judged on some of them. A value that does not fit its pin is refused at once.
pub(crate) struct GatheredPins<'c> {
    /// The circuit whose pins these are.
    circuit: &'c CircuitInstance,
    /// The last value of each param written, in the order of those last writes.
    writes: Vec<HostParamWrite>,
}

impl<'c> GatheredPins<'c> {
    /// The pins of `circuit`, nothing written.
    pub(crate) fn of(circuit: &'c CircuitInstance) -> GatheredPins<'c> {
        GatheredPins { circuit, writes: Vec::new() }
    }

    /// The writes, for [`CircuitInstance::set_together`].
    pub(crate) fn into_writes(self) -> Vec<HostParamWrite> {
        self.writes
    }
}

impl PinPins for GatheredPins<'_> {
    fn holds(&self, instance: &str, param: &str) -> bool {
        PinPins::holds(self.circuit, instance, param)
    }

    fn check(&self, instance: &str, param: &str, value: &ParamValue) -> Result<(), String> {
        self.circuit.check_fits(instance, param, value).map_err(|error| error.to_string())
    }

    fn write(&mut self, instance: &str, param: &str, value: ParamValue) -> Result<(), String> {
        self.check(instance, param, &value)?;
        self.writes.retain(|write| write.path != instance || write.param != param);
        self.writes.push(HostParamWrite { path: instance.to_string(), param: param.to_string(), value });
        Ok(())
    }
}
