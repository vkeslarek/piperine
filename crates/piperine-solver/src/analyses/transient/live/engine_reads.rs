//! What a host reads of the digital engine of a live run, wherever the run keeps it: in the circuit before the first call,
//! in the parts of the run from then on; and what it reads of the run itself: its counts so far, its stop and its failure.

use piperine_digital_solver::engine::EngineDigital;
use piperine_digital_solver::plan::DigitalPlan;

use super::super::StopTick;
use super::LiveTransient;
use crate::circuit::result::SolverStats;
use crate::protocol::StepStatistics;

impl LiveTransient {
    /// The digital engine of the run.
    pub(super) fn engine(&self) -> &EngineDigital {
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

    /// The path of the node whose potential is at `place` of a solution (`FastCounts::first_pulse`).
    pub fn node_path(&self, place: usize) -> Option<String> {
        self.circuit.abi.names.node_unknowns.get(&place).cloned()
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
}
