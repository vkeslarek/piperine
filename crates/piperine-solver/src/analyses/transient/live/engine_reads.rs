//! What a host reads of the digital engine of a live run, wherever the run keeps it: in the circuit before the first call,
//! in the parts of the run from then on; and what it reads of the run itself: its counts so far, its stop and its failure.

use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_digital_solver::engine::{EngineDigital, EngineShadow};
use piperine_digital_solver::plan::DigitalPlan;

use super::super::StopTick;
use super::LiveTransient;
use crate::circuit::bind::ParamValue;
use crate::circuit::result::{Result, SolverStats};
use crate::protocol::StepStatistics;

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

    /// How the steps of the run were spent so far: the protocol's count and the analog side's; `None` before the first call.
    pub fn statistics(&self) -> Option<(StepStatistics, SolverStats)> {
        let parts = self.parts.as_ref()?;
        Some((parts.protocol.statistics().clone(), parts.device.time_loop.counts(&parts.solver.solver)))
    }

    /// The stop of the run on its tick grid: the one it was made with, or the last `extend` gave.
    pub fn stop(&self) -> StopTick {
        let stop = self.parts.as_ref().map_or(self.options.stop_time, |parts| parts.solver.options.stop_time);
        StopTick::new(stop, self.digital_plan().resolution)
    }

    /// Whether the model finished the run: no action is taken any more, and the next call says so when none did yet.
    pub fn is_finished(&self) -> bool {
        self.parts.as_ref().is_some_and(|parts| parts.protocol.is_finished())
    }

    /// Whether the instant the run is at is over: the run is not paused inside it, and no commit, of the host's or of the model's,
    /// is still due at it. An analysis is run nowhere else (`analyze`).
    pub fn is_instant_over(&self) -> bool {
        let is_inside = self.parts.as_ref().is_some_and(|parts| parts.protocol.is_inside_an_instant());
        !is_inside && !self.engine().is_instant_open()
    }

    /// The failure that ended the run, for good; `None` for a run that goes on, whatever call of it was refused.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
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
