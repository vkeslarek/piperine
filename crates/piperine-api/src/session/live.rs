//! A session that runs in pieces: where it is, what it holds of a run between two calls, and the calls that run it.

use piperine_digital_solver::plan::DigitalPlan;
use piperine_solver::prelude::{CircuitInstance, LiveTransient};

use super::Session;
use crate::failure::Failure;
use crate::record::Record;
use crate::recorder::Recorder;
use crate::request::RequestAnalysis;
use crate::run_control::{Instant, RunPast, SessionCall, SessionState, Stop, Wait};
use crate::run_sink::RunSink;
use crate::table::Table;

/// What a session holds of its run.
pub(crate) enum RunStage {
    /// Not run: the circuit is the session's (`Session::circuit`).
    Ready,
    /// A transient, suspended or finished.
    Live(Box<LiveRun>),
    /// An analysis that keeps nothing between two calls is over.
    Over,
    /// The run failed with this.
    Failed(Failure),
}

/// A transient between two calls.
pub(crate) struct LiveRun {
    /// The run itself, which owns the circuit.
    pub(crate) transient: LiveTransient,
    /// `Suspended` or `Finished`, with the instant.
    pub(crate) state: SessionState,
    /// The stop of the run, seconds: the request's, or the one `continue_to` gave.
    pub(crate) stop: f64,
    /// `continue_to` moved the stop since the run reached it.
    pub(crate) stop_moved: bool,
    /// The record the model finished the run with.
    pub(crate) finish: Option<Record>,
    /// The rows so far.
    pub(crate) recorder: Recorder,
}

impl Session {
    /// Where the session is.
    pub fn state(&self) -> SessionState {
        match &self.stage {
            RunStage::Ready => SessionState::Ready,
            RunStage::Live(run) => run.state,
            RunStage::Over => SessionState::Finished(Instant { time: 0.0, microstep: 0 }),
            RunStage::Failed(_) => SessionState::Failed,
        }
    }

    /// Refuses `call` when the session's state does not take it (`SessionState::refuse`); changes nothing.
    pub(crate) fn admit(&self, call: SessionCall) -> Result<(), Failure> {
        let past = match &self.stage {
            RunStage::Live(run) => RunPast { is_transient: true, stop_moved: run.stop_moved, finish: run.finish.as_ref().map(|record| record.time), failure: None },
            RunStage::Failed(failure) => RunPast { failure: Some(failure.to_string()), ..RunPast::default() },
            RunStage::Ready | RunStage::Over => RunPast::default(),
        };
        self.state().refuse(call, &past)
    }

    /// The running transient; `None` before the run, after an analysis that is no transient and after a failure.
    pub(crate) fn transient(&self) -> Option<&LiveTransient> {
        match &self.stage {
            RunStage::Live(run) => Some(&run.transient),
            _ => None,
        }
    }

    /// The running transient, to act on.
    pub(crate) fn transient_mut(&mut self) -> Option<&mut LiveTransient> {
        match &mut self.stage {
            RunStage::Live(run) => Some(&mut run.transient),
            _ => None,
        }
    }

    /// The bound circuit, wherever the session holds it; `None` once an analysis that keeps nothing took it.
    pub(crate) fn bound_circuit(&self) -> Option<&CircuitInstance> {
        self.transient().map(LiveTransient::circuit).or(self.circuit.as_ref())
    }

    /// The digital plan of the bound circuit, wherever the engine is.
    pub(crate) fn digital_plan(&self) -> Option<&DigitalPlan> {
        self.transient().map(LiveTransient::digital_plan).or_else(|| self.circuit.as_ref().map(|circuit| circuit.bound().digital.plan()))
    }

    /// The stop of a transient, seconds: the one `continue_to` gave, else the request's; `None` for any other analysis.
    pub(crate) fn stop_time(&self) -> Option<f64> {
        match (&self.stage, &self.spec.analysis) {
            (RunStage::Live(run), _) => Some(run.stop),
            (_, RequestAnalysis::Transient { stop, .. }) => Some(*stop),
            _ => None,
        }
    }

    /// Runs the transient until the first of `waits` fires, or to `stop` (the run's own stop when `None`), and suspends it
    /// there; `sink` is lent for this call. The next call goes on from that instant. Of several waits that fire at one
    /// microstep the first given is reported. A call with neither a wait nor a stop is `run`.
    pub fn run_until(&mut self, waits: &[Wait], stop: Option<f64>, sink: &mut dyn RunSink) -> Result<Stop, Failure> {
        let _ = (waits, stop, sink);
        self.admit(SessionCall::RunUntil)?;
        Err(SessionCall::RunUntil.not_written("T21"))
    }

    /// Moves the stop of a finished transient to the later time `stop`; nothing runs until the next `run_until` or `run`.
    pub fn continue_to(&mut self, stop: f64) -> Result<(), Failure> {
        let _ = stop;
        self.admit(SessionCall::ContinueTo)?;
        Err(SessionCall::ContinueTo.not_written("T21"))
    }

    /// The rows so far, with the columns of the table `run` gives.
    pub fn table(&self) -> &Table {
        unimplemented!("`Session::table` is not written yet: host-iii T21 writes it")
    }
}
