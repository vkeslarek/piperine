//! What a host reads of the digital engine of a live run, wherever the run keeps it: in the circuit before the first call,
//! in the parts of the run from then on.

use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_digital_solver::engine::{EngineDigital, EngineShadow};
use piperine_digital_solver::plan::DigitalPlan;

use super::LiveTransient;
use crate::circuit::bind::ParamValue;
use crate::circuit::result::Result;

impl LiveTransient {
    /// The digital engine of the run.
    fn engine(&self) -> &EngineDigital {
        match &self.parts {
            Some(parts) => parts.digital.engine(),
            None => &self.circuit.abi.digital,
        }
    }

    /// The digital plan of the run: `circuit().bound().digital` is empty while the run holds the engine.
    pub fn digital_plan(&self) -> &DigitalPlan {
        self.engine().plan()
    }

    /// Whether `param` of the instance at `path` can be set to `value` now, changing nothing: the value fits the param's
    /// layout, every `where` passes and no instance needs another shape. The refusal is the error, as
    /// `CircuitInstance::check_set` gives it before a run.
    pub fn check_set(&self, path: &str, param: &str, value: &ParamValue) -> Result<()> {
        let refused = |why: String| AnalogError::simple(SolverDomain::Device, format!("`{path}.{param}`: {why}"));
        let net = *self.circuit.abi.names.params.get(&(path.to_string(), param.to_string())).ok_or_else(|| refused("no device pin holds that param".into()))?;
        let layout = self.digital_plan().net_layout(net).ok_or_else(|| refused("it has no layout".into()))?;
        let bytes = value.encode(layout).map_err(refused)?;
        match self.engine().shadow(net, 0, &bytes).map_err(|error| AnalogError::simple(SolverDomain::Digital, error.to_string()))? {
            EngineShadow::Accept => Ok(()),
            EngineShadow::Refused { check } => Err(refused(format!("the write is refused, where condition {check} is false"))),
            EngineShadow::Reshape { instance } => Err(refused(format!("the write would need instance {instance} in another shape"))),
        }
    }
}
