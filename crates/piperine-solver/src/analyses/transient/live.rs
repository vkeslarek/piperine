//! A transient that lives between two calls of its host: it runs until something the host waits for happens, pauses
//! there, and goes on. Between two calls it is its own parts, held by value beside the circuit it owns; nothing runs and
//! nothing is borrowed. `engine_reads` holds what a host reads of its digital engine.

mod engine_reads;

use piperine_analog_solver::crossing::CrossDirection;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::tolerances::Policy;

use super::{DeviceRun, TransientAnalysisOptions, TransientSolver};
use crate::analyses::AnalysisContext;
use crate::analyses::adapters::{DigitalSolverAdapter, Settled};
use crate::circuit::bind::ParamValue;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::{Result, TransientAnalysisResult};
use crate::protocol::{HostPlace, NetId, SetOutcome, SideObservation, Sink, StepObserver, StepView, Tick};

/// What a live transient runs with.
#[derive(Clone)]
pub struct LiveOptions {
    /// What the transient runs.
    pub options: TransientAnalysisOptions,
    /// The run configuration shared by the analyses.
    pub context: AnalysisContext,
    /// The convergence tunables of the run.
    pub policy: Policy,
}

/// An instant of a live run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveInstant {
    /// Its time, seconds.
    pub time: f64,
    /// Its tick.
    pub tick: Tick,
    /// The last microstep run there.
    pub microstep: u32,
}

/// How far a call runs: to the first of the waits that fires, or to a stop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Until {
    /// What the host waits for; of the ones that fire at one microstep the first is reported.
    pub waits: Vec<HostWait>,
    /// The time to pause at, its instant whole; `None` for the stop of the run.
    pub stop: Option<f64>,
}

/// One thing a host waits for.
#[derive(Clone, Debug, PartialEq)]
pub enum HostWait {
    /// The place changes.
    Change(HostPlace),
    /// The place goes from false to true.
    Rise(HostPlace),
    /// The place goes from true to false.
    Fall(HostPlace),
    /// The place changes to these bytes.
    Equals(HostPlace, Vec<u8>),
    /// A record is written to one of these record nets.
    Record(Vec<NetId>),
    /// This time comes, seconds: the run pauses after microstep 0 of its instant.
    Time(f64),
    /// `v(plus) - v(minus)` crosses `level`.
    Cross {
        /// The unknown of the positive side; `None` for ground.
        plus: Option<usize>,
        /// The unknown of the negative side; `None` for ground.
        minus: Option<usize>,
        /// The level crossed.
        level: f64,
        /// The direction it is crossed in.
        direction: CrossDirection,
    },
}

/// Where a call ended, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveStop {
    /// The instant the run is at.
    pub at: LiveInstant,
    /// Why the call ended there.
    pub reason: LiveReason,
}

/// Why a call ended.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveReason {
    /// A wait fired.
    Wait {
        /// Its place in `Until::waits`.
        index: usize,
        /// The record it waited for, when it waits for one.
        record: Option<SideObservation>,
    },
    /// The stop of `Until` was reached.
    Stop,
    /// The stop of the run was reached.
    End,
    /// The model finished the run.
    Finish,
    /// The host's cancel flag is set; the run can go on.
    Cancelled,
}

/// What a host does to a live run.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveAction {
    /// Writes a discrete net, by its name in the digital plan.
    Write {
        /// The net.
        net: String,
        /// The value.
        value: ParamValue,
    },
    /// Sets a param of an instance.
    Set {
        /// The path of the instance.
        path: String,
        /// The param.
        param: String,
        /// The value.
        value: ParamValue,
    },
    /// Forces a net, or one element of an array net.
    Force {
        /// What is forced.
        place: HostPlace,
        /// The value's bytes, in the net's layout.
        bytes: Vec<u8>,
    },
    /// Releases what was forced.
    Release {
        /// What is released.
        place: HostPlace,
    },
    /// Holds a node named forceable at a voltage (`CircuitInstance::forceable`).
    ForceNode {
        /// The node, as `CircuitBuilder::node` named it.
        node: String,
        /// The voltage, volts.
        value: f64,
    },
    /// Lets go of a held node.
    ReleaseNode {
        /// The node.
        node: String,
    },
}

/// When an action takes effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActAt {
    /// Before the run, for a run that has not begun; else at the microstep after the one the run is paused at.
    Now,
    /// At microstep 0 of this time, seconds.
    Time(f64),
}

/// What a host lends to one call: where the observations and the accepted steps go.
pub struct HostHands<'h> {
    /// Receives every observation the call makes final.
    pub sink: Box<dyn Sink + 'h>,
    /// Receives every accepted step.
    pub observer: Box<dyn StepObserver + 'h>,
}

/// The parts of a run between two calls.
pub(crate) struct RunParts {
    /// The discrete side: the engine, taken out of the circuit when the run began, and its slot map.
    pub(crate) digital: DigitalSolverAdapter,
    /// The analog side's run: the time loop, the kept steps and the locator's memory.
    pub(crate) device: DeviceRun,
    /// The discrete side's settled state at the top of the last step.
    pub(crate) settled: Settled,
}

/// A transient that owns its circuit and lives between two calls.
pub struct LiveTransient {
    /// The circuit; its digital engine is in `parts` once the run has begun.
    pub(crate) circuit: CircuitInstance,
    /// What the run was made with.
    pub(crate) context: AnalysisContext,
    /// The convergence tunables of the run.
    pub(crate) policy: Policy,
    /// The run between two calls; `None` before the first.
    pub(crate) parts: Option<RunParts>,
}

impl LiveTransient {
    /// The refusal of a call whose task has not landed.
    fn unwritten(call: &str, task: &str) -> AnalogError {
        AnalogError::simple(SolverDomain::Transient, format!("`LiveTransient::{call}` is not written yet: host-iii {task} writes it"))
    }

    /// A transient over `circuit` that has not begun; nothing is solved here.
    pub fn new(mut circuit: CircuitInstance, options: LiveOptions) -> Result<LiveTransient> {
        let LiveOptions { options, context, policy } = options;
        TransientSolver::new(&mut circuit, options, context.clone())?;
        Ok(LiveTransient { circuit, context, policy, parts: None })
    }

    /// Runs until one of the waits of `until` fires, its stop, the stop of the run or its finish.
    pub fn advance(&mut self, _until: &Until, _hands: HostHands<'_>) -> Result<LiveStop> {
        Err(LiveTransient::unwritten("advance", "T12"))
    }

    /// Does `action` at `at`. A refused action changes nothing.
    pub fn act(&mut self, _action: &LiveAction, _at: ActAt) -> Result<SetOutcome> {
        Err(LiveTransient::unwritten("act", "T12"))
    }

    /// Moves the stop of the run to the later time `stop`; `max_step` is its largest step from there, `stop / 100` when
    /// `None`.
    pub fn extend(&mut self, _stop: f64, _max_step: Option<f64>) -> Result<()> {
        Err(LiveTransient::unwritten("extend", "T13"))
    }

    /// The instant the run is at: its start before the first call.
    pub fn at(&self) -> LiveInstant {
        unimplemented!("`LiveTransient::at` is not written yet: host-iii T12 writes it")
    }

    /// The solution, the nets, the operating-point variables and the flows as they stand at `at`.
    pub fn view(&self) -> StepView<'_> {
        unimplemented!("`LiveTransient::view` is not written yet: host-iii T12 writes it")
    }

    /// The circuit the run is over.
    pub fn circuit(&self) -> &CircuitInstance {
        &self.circuit
    }

    /// Ends the run and gives its result.
    pub fn finish(self) -> Result<TransientAnalysisResult> {
        Err(LiveTransient::unwritten("finish", "T12"))
    }
}
