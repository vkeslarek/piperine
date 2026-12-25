//! A transient that lives between two calls of its host: it runs until something the host waits for happens, pauses
//! there, and goes on. Between two calls it is its own parts, held by value beside the circuit it owns; nothing runs and
//! nothing is borrowed. `engine_reads` holds what a host reads of its digital engine.

mod engine_reads;
mod param_writes;

use piperine_analog_solver::crossing::CrossDirection;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::tolerances::Policy;
use piperine_digital_solver::engine::EngineShadow;
use piperine_digital_solver::net::DigitalNetId;

use super::record_waits::{RecordWaits, WaitingSink};
use super::solver_parts::SolverParts;
use super::{DeviceMark, DeviceRun, PreparedRun, RunEnd, RunStart, TransientAnalysisOptions, TransientProtocol, TransientRun, TransientSolver};
use crate::analyses::AnalysisContext;
use crate::analyses::gradient::ForwardSensitivity;
use crate::analyses::adapters::{DigitalSolverAdapter, Settled, TransientSide};
use crate::circuit::bind::{BindBound, ParamValue};
use crate::circuit::forceable::ForceableNode;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::{Result, TransientAnalysisResult};
use crate::protocol::{
    VariableReading,
    CrossingSide, DigitalSide, DigitalWatch, DigitalWatchCondition, Ended, HostCrossing, HostPlace, HostWork, NetId, NetRead, PauseReason, Protocol, ProtocolParts, ProtocolWaits,
    SetOutcome, SideObservation, Sink, StepObserver, StepView, TermRead, Tick, VariableRead,
};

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
    /// A record is written to one of these record nets, or a force or a release of the host's takes effect: what a host waits
    /// for that keeps the record of both in one stream.
    RecordOrForce(Vec<NetId>),
    /// This time comes, seconds: the run pauses after microstep 0 of its instant.
    Time(f64),
    /// `v(plus) - v(minus)` crosses `level`.
    Cross {
        /// The positive side; `None` for ground.
        plus: Option<CrossingSide>,
        /// The negative side; `None` for ground.
        minus: Option<CrossingSide>,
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
        /// The record it waited for, when it waits for one: of a `RecordOrForce`, the force or the release when that came first.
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
    /// What the solver holds beside the circuit.
    pub(crate) solver: SolverParts,
    /// What the protocol holds beside its sides.
    pub(crate) protocol: ProtocolParts<<DigitalSolverAdapter as DigitalSide>::Mark, DeviceMark>,
    /// The discrete side: the engine, taken out of the circuit when the run began, and its slot map.
    pub(crate) digital: DigitalSolverAdapter,
    /// The analog side's run: the time loop, the kept steps and the locator's memory.
    pub(crate) device: DeviceRun,
    /// The discrete side's settled state at the top of the last step.
    pub(crate) settled: Settled,
}

/// What a run does at its start, and the later work the host gave before it.
struct LiveStart {
    /// The start time, seconds.
    begin: f64,
    /// The operating point the run starts from.
    start: RunStart,
    /// What the host did for the start, in order.
    given: Vec<HostWork>,
    /// What the host did for a later time, in order.
    timed: Vec<TimedWork>,
}

/// What the host did for a later time.
struct TimedWork {
    /// The time, seconds.
    time: f64,
    /// What it does.
    work: HostWork,
    /// Whether the call that gave it judged it, over the values that stand at its time.
    judged: bool,
}

impl LiveStart {
    /// Runs `protocol`, whose clock is at the start, through the operating point and gives it the host's later work. A
    /// write refused then fails the run: nothing can be said to the call that gave it any more.
    fn enter(self, protocol: &mut TransientProtocol<'_, '_, '_>) -> Result<()> {
        protocol.give_at_start(self.given);
        self.start.enter(protocol, self.begin)?;
        if protocol.has_finished() {
            return Ok(());
        }
        for TimedWork { time, work, judged } in &self.timed {
            if *judged {
                protocol.act_judged(std::slice::from_ref(work), Some(*time))?;
                continue;
            }
            if let SetOutcome::Refused { reason } = protocol.act(work, Some(*time))? {
                return Err(LiveTransient::refused(format!("a write given for {time:e} s is refused: {reason}")));
            }
        }
        Ok(())
    }
}

/// How one call ended.
enum AdvanceEnd {
    /// What it was asked to wait for is refused, and nothing ran.
    Refused(AnalogError),
    /// It ran.
    Ended(Result<Ended>),
}

/// A transient that owns its circuit and lives between two calls.
pub struct LiveTransient {
    /// The circuit; its digital engine is in `parts` once the run has begun.
    pub(crate) circuit: CircuitInstance,
    /// What the run is asked for, before it begins.
    pub(crate) options: TransientAnalysisOptions,
    /// What the run was made with.
    pub(crate) context: AnalysisContext,
    /// The convergence tunables of the run.
    pub(crate) policy: Policy,
    /// What the host did before the run and the circuit cannot keep, in order: nothing of it is lost, for the engine starts
    /// empty and is given it after.
    given: Vec<GivenAction>,
    /// The params the host wrote at the instant the run is at, due at its next microstep: a later write there is judged with
    /// them in place.
    due_params: param_writes::WriteTargets,
    /// The largest step the host wrote; `None` for the default, which follows the stop.
    pub(super) written_step: Option<f64>,
    /// The run between two calls; `None` before the first.
    pub(crate) parts: Option<RunParts>,
    /// The failure that ended the run, for good.
    failure: Option<String>,
    /// The tick of the last stop the run got to and moved on from: while it is there, its stop can move again.
    pub(super) left_stop: Option<Tick>,
}

impl LiveTransient {
    /// A transient over `circuit` that has not begun; nothing is solved here.
    pub fn new(mut circuit: CircuitInstance, options: LiveOptions) -> Result<LiveTransient> {
        let LiveOptions { options, context, policy } = options;
        if options.exact_stop.is_some() {
            return Err(LiveTransient::refused("a run that lives between two calls stops on a tick: it takes no exact stop"));
        }
        TransientSolver::new(&mut circuit, options.clone(), context.clone())?;
        let written_step = options.writes_max_time_step().then_some(options.max_time_step);
        Ok(LiveTransient { circuit, options, context, policy, given: Vec::new(), due_params: Vec::new(), written_step, parts: None, failure: None, left_stop: None })
    }

    /// Runs until one of the waits of `until` fires, its stop, the stop of the run or its finish. The first call begins
    /// with the operating point. A failure is the end of the run; a wait or a stop that has passed is refused and
    /// changes nothing.
    ///
    /// A cancel seen inside the operating point is `AnalogError::Cancelled`, and this run is over: it never began
    /// (`has_begun`), nothing of it was observed, and its solve is left half done. `circuit` still has every write of the
    /// host's, for a new run to be given.
    pub fn advance(&mut self, until: &Until, hands: HostHands<'_>) -> Result<LiveStop> {
        self.refuse_failed()?;
        let waits = self.protocol_waits(until)?;
        let (parts, mut start) = match self.parts.take() {
            Some(parts) => (parts, None),
            None => match self.prepared() {
                Ok((parts, start)) => (parts, Some(start)),
                Err(error) => return Err(self.fail(error)),
            },
        };
        let begins = start.is_some();
        let stop = parts.solver.options.stop_time;
        let records = RecordWaits::of(&until.waits, parts.digital.plan());
        let HostHands { sink, observer } = hands;
        let hands = HostHands { sink: Box::new(WaitingSink::new(sink, &records)), observer };
        let (end, parts) = self.with_protocol(parts, Some(hands), |protocol| {
            if let Some(start) = &start {
                protocol.begin_at(start.begin);
            }
            if let Err(refused) = protocol.wait_for(&waits) {
                return AdvanceEnd::Refused(refused);
            }
            let entered = start.take().map_or(Ok(()), |start| start.enter(protocol));
            AdvanceEnd::Ended(entered.and_then(|()| protocol.advance_until(stop)))
        });
        match end {
            AdvanceEnd::Refused(refused) => {
                if begins {
                    self.circuit.abi.digital = parts.digital.into_digital();
                } else {
                    self.parts = Some(parts);
                }
                Err(refused)
            }
            AdvanceEnd::Ended(Err(error)) if begins && matches!(error, AnalogError::Cancelled { .. }) => {
                self.circuit.abi.digital = parts.digital.into_digital();
                Err(self.fail(error))
            }
            AdvanceEnd::Ended(ended) => {
                self.parts = Some(parts);
                self.due_params.clear();
                match ended {
                    Ok(ended) => Ok(LiveStop { at: self.at(), reason: LiveTransient::reason(ended, records) }),
                    Err(error) => Err(self.fail(error)),
                }
            }
        }
    }

    /// Does `action` at `at`. A refused action changes nothing. Before the first call an action for the start is done to
    /// the circuit, or at the start before the first solve; in a run one for now is due at the microstep after the one the
    /// run is at, and one for a time at microstep 0 of it.
    pub fn act(&mut self, action: &LiveAction, at: ActAt) -> Result<SetOutcome> {
        self.refuse_failed()?;
        let Some(mut parts) = self.parts.take() else { return self.act_before(action, at) };
        if parts.protocol.is_finished() {
            self.parts = Some(parts);
            return Err(LiveTransient::refused("the model finished the run: no action is taken after it"));
        }
        // the nets' layouts are the engine's, which the run holds
        parts.digital.swap_engine(&mut self.circuit.abi);
        let resolved = action.work(&self.circuit.abi).map(|work| {
            let refusal = LiveTransient::structural_refusal(&self.circuit.abi, &work);
            (work, refusal)
        });
        parts.digital.swap_engine(&mut self.circuit.abi);
        let work = match resolved {
            Ok((work, None)) => work,
            Ok((_, Some(refusal))) => {
                self.parts = Some(parts);
                return Ok(refusal);
            }
            Err(error) => {
                self.parts = Some(parts);
                return Err(error);
            }
        };
        let time = match at {
            ActAt::Now => None,
            ActAt::Time(time) => Some(time),
        };
        let (outcome, parts) = self.with_protocol(parts, None, |protocol| protocol.act(&work, time));
        self.parts = Some(parts);
        outcome
    }

    /// Whether the operating point of the run was solved, or failed: not before the first call, nor after one a cancel ended
    /// inside it.
    pub fn has_begun(&self) -> bool {
        self.parts.is_some()
    }

    /// The instant the run is at: its start before the first call.
    pub fn at(&self) -> LiveInstant {
        match &self.parts {
            Some(parts) => {
                let (time, tick) = parts.protocol.instant();
                LiveInstant { time, tick, microstep: parts.digital.last_microstep() }
            }
            None => LiveInstant { time: self.options.start_time, tick: self.start_tick(), microstep: 0 },
        }
    }

    /// The solution, the nets, the operating-point variables and the flows as they stand at `at`; nothing before the
    /// first call.
    pub fn view(&self) -> StepView<'_> {
        let guess = self.parts.as_ref().and_then(|parts| parts.solver.solver.current_guess());
        let solution = guess.and_then(|guess| guess.to_slice()).unwrap_or(&[]);
        let gradients = self.parts.as_ref().and_then(|parts| parts.protocol.gradients());
        StepView::new(self.at().time, solution, self).with_microstep(self.at().microstep).with_variables(self).with_terms(self).with_gradients(gradients)
    }

    /// The circuit the run is over.
    pub fn circuit(&self) -> &CircuitInstance {
        &self.circuit
    }

    /// Ends the run where it is and gives its result. The settle commits held there are dropped (§15 S6).
    pub fn finish(self) -> Result<TransientAnalysisResult> {
        self.close().0
    }

    /// `finish`, and the circuit given back, its digital engine in it: whatever became of the run, a host that goes on
    /// with the circuit has it as the run left it.
    pub fn close(mut self) -> (Result<TransientAnalysisResult>, CircuitInstance) {
        let result = self.finish_parts();
        (result, self.circuit)
    }

    /// Ends the run the parts are of, giving the circuit its engine back.
    fn finish_parts(&mut self) -> Result<TransientAnalysisResult> {
        let parts = self.parts.take();
        if let Err(failed) = self.refuse_failed() {
            if let Some(parts) = parts {
                self.circuit.abi.digital = parts.digital.into_digital();
            }
            return Err(failed);
        }
        let Some(parts) = parts else {
            return Err(LiveTransient::refused("the run has not begun, so it has no result"));
        };
        let RunParts { solver, protocol, mut digital, device, settled: _ } = parts;
        let (time, _) = protocol.instant();
        let statistics = protocol.close(&mut digital);
        self.circuit.abi.digital = digital.into_digital();
        TransientSolver::from_parts(&mut self.circuit, solver).finish_solve(RunEnd { outcome: Ok(Ended::StopTime), statistics, time, run: device })
    }
}

impl LiveTransient {
    /// A refusal that is no failure of the run.
    pub(super) fn refused(reason: impl Into<String>) -> AnalogError {
        AnalogError::simple(SolverDomain::Transient, reason.into())
    }

    /// The refusal of every call after a failure, with the failure.
    pub(crate) fn refuse_failed(&self) -> Result<()> {
        match &self.failure {
            Some(failure) => Err(LiveTransient::refused(format!("the run failed and takes no more calls: {failure}"))),
            None => Ok(()),
        }
    }

    /// The run ends with `error`, named by the circuit.
    fn fail(&mut self, error: AnalogError) -> AnalogError {
        let error = self.circuit.name_error(error);
        self.failure = Some(error.to_string());
        error
    }

    /// The tick of the start.
    fn start_tick(&self) -> Tick {
        // a start outside the range of the tick count is refused when the run begins
        self.circuit.abi.digital.plan().resolution.tick_of(self.options.start_time).map_or(0, |tick| tick.0)
    }

    /// Why a call that ended as `ended` did, with the record its wait was given.
    fn reason(ended: Ended, records: RecordWaits) -> LiveReason {
        match ended {
            Ended::StopTime => LiveReason::End,
            Ended::Finish(_) => LiveReason::Finish,
            Ended::Paused(paused) => match paused.reason {
                PauseReason::Wait(index) => LiveReason::Wait { index: index as usize, record: records.into_record(index as usize) },
                PauseReason::Stop => LiveReason::Stop,
                PauseReason::Cancelled => LiveReason::Cancelled,
            },
        }
    }

    /// The waits of `until`, each under its place in the list. A crossing of an unknown the circuit does not have is
    /// refused.
    fn protocol_waits(&self, until: &Until) -> Result<ProtocolWaits> {
        let mut waits = ProtocolWaits { stop: until.stop, ..ProtocolWaits::default() };
        for (index, wait) in (0u32..).zip(&until.waits) {
            let (place, condition) = match wait {
                HostWait::Change(place) => (*place, DigitalWatchCondition::Change),
                HostWait::Rise(place) => (*place, DigitalWatchCondition::Rise),
                HostWait::Fall(place) => (*place, DigitalWatchCondition::Fall),
                HostWait::Equals(place, bytes) => (*place, DigitalWatchCondition::Equals(bytes.clone())),
                HostWait::Record(nets) | HostWait::RecordOrForce(nets) => {
                    if matches!(wait, HostWait::RecordOrForce(_)) {
                        waits.forces.push(index);
                    }
                    let watch = |net: &NetId| (index, DigitalWatch { place: HostPlace { net: *net, element: None }, condition: DigitalWatchCondition::Record });
                    waits.watches.extend(nets.iter().map(watch));
                    continue;
                }
                HostWait::Time(time) => {
                    waits.times.push((index, *time));
                    continue;
                }
                HostWait::Cross { plus, minus, level, direction } => {
                    self.refuse_side([*plus, *minus])?;
                    let (rises, falls) = (*direction != CrossDirection::Falling, *direction != CrossDirection::Rising);
                    waits.crossings.push((index, HostCrossing { plus: *plus, minus: *minus, level: *level, rises, falls }));
                    continue;
                }
            };
            waits.watches.push((index, DigitalWatch { place, condition }));
        }
        Ok(waits)
    }

    /// Refuses a side of a crossing that the circuit does not have.
    fn refuse_side(&self, sides: [Option<CrossingSide>; 2]) -> Result<()> {
        let last = self.circuit.netlist().max_index();
        for side in sides.into_iter().flatten() {
            match side {
                CrossingSide::Unknown(unknown) if last.is_none_or(|last| unknown > last) => {
                    return Err(LiveTransient::refused(format!("a wait on a crossing names unknown {unknown}, which the circuit does not have")));
                }
                CrossingSide::Term(instance, term) if !self.circuit.abi.analog.has_term((instance, term)) => {
                    return Err(LiveTransient::refused(format!("a wait on a crossing names term {term} of instance {instance}, which the circuit does not have")));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The run before its first solve, as the parts of a run, and what it does at its start.
    fn prepared(&mut self) -> Result<(RunParts, LiveStart)> {
        let (mut given, mut timed) = (Vec::new(), Vec::new());
        for action in &self.given {
            let work = action.work(&self.circuit.abi)?;
            match action.time {
                None => given.push(work),
                Some(time) => timed.push(TimedWork { time, work, judged: action.judged }),
            }
        }
        let mut tran = TransientSolver::new(&mut self.circuit, self.options.clone(), self.context.clone())?;
        tran.policy = self.policy.clone();
        let PreparedRun { side, analog: TransientRun { run, settled }, start } = tran.prepare()?;
        let begin = tran.options.start_time;
        let run_gradients = tran.gradients.as_ref().map(ForwardSensitivity::run_gradients);
        let protocol = ProtocolParts::new(tran.protocol_options(&run)).with_gradients(run_gradients);
        let parts = RunParts { solver: tran.into_parts(), protocol, digital: side, device: run, settled };
        Ok((parts, LiveStart { begin, start, given, timed }))
    }

    /// Puts the run together for the time of `call`, with what the host lends to it, and takes it apart after.
    fn with_protocol<'h, T>(
        &mut self,
        parts: RunParts,
        hands: Option<HostHands<'h>>,
        call: impl FnOnce(&mut TransientProtocol<'h, '_, '_>) -> T,
    ) -> (T, RunParts) {
        let RunParts { solver, protocol, digital, device, settled } = parts;
        let mut tran = TransientSolver::from_parts(&mut self.circuit, solver);
        let cancel = tran.cancel_flag();
        let mut protocol = Protocol::from_parts(digital, TransientSide { tran: &mut tran, run: device, settled }, protocol);
        if let Some(flag) = cancel {
            protocol = protocol.with_cancel(flag);
        }
        if let Some(HostHands { sink, observer }) = hands {
            protocol = protocol.with_sink(sink).with_step_observer(observer);
        }
        let answer = call(&mut protocol);
        let (digital, TransientSide { tran: _, run: device, settled }, protocol) = protocol.into_parts();
        (answer, RunParts { solver: tran.into_parts(), protocol, digital, device, settled })
    }

    /// `act` before the first call. For the start, a param and a net are writes the circuit keeps, so they survive its
    /// binding again; every other action is kept for the run, once it is known to be taken.
    fn act_before(&mut self, action: &LiveAction, at: ActAt) -> Result<SetOutcome> {
        let time = match at {
            ActAt::Now => None,
            ActAt::Time(time) => {
                let tick = self.circuit.abi.digital.plan().resolution.tick_of(time).map_err(DigitalSolverAdapter::digital_error)?;
                (tick.0 > self.start_tick()).then_some(time)
            }
        };
        let work = action.work(&self.circuit.abi)?;
        if let Some(refused) = self.refusal_before(&work, time.is_some())? {
            return Ok(refused);
        }
        match (action, work, time) {
            (LiveAction::Set { path, param, value }, _, None) => {
                self.circuit.set(path, param, value.clone())?;
                // a structural param binds the circuit again, with an engine that was offered nothing yet
                self.offer_again()?;
            }
            (LiveAction::Write { net, value }, _, None) => self.circuit.write_net(net, value.clone())?,
            (_, work, time) => {
                let given = GivenAction::new(action.clone(), time, &self.circuit.abi)?;
                LiveTransient::offer(&mut self.circuit.abi, &work, time.unwrap_or(self.options.start_time))?;
                self.given.push(given);
            }
        }
        Ok(SetOutcome::Committed)
    }

    /// Offers what was given so far to an engine that was offered nothing yet: the one of a circuit bound again.
    fn offer_again(&mut self) -> Result<()> {
        for given in &self.given {
            let work = given.work(&self.circuit.abi)?;
            LiveTransient::offer(&mut self.circuit.abi, &work, given.time.unwrap_or(self.options.start_time))?;
        }
        Ok(())
    }

    /// Offers a force or a release for `time` to the engine of `bound` before the run: it refuses by name what it cannot
    /// force, and a release of what is not forced by then. The start empties the engine, so the run gives it again.
    fn offer(bound: &mut BindBound, work: &HostWork, time: f64) -> Result<()> {
        let at = bound.digital.plan().resolution.tick_of(time).map_err(DigitalSolverAdapter::digital_error)?;
        let offered = match work {
            HostWork::Commit { .. } => Ok(()),
            HostWork::Force { place, bytes } => bound.digital.host_force(DigitalNetId(place.net.0), place.element, bytes, at),
            HostWork::Release { place } => bound.digital.host_release(DigitalNetId(place.net.0), place.element, at),
        };
        offered.map_err(DigitalSolverAdapter::digital_error)
    }

    /// What refuses `work` before the run; `None` when it may be done. A write for a time inside the run (`inside`) cannot
    /// give an instance another shape.
    fn refusal_before(&self, work: &HostWork, inside: bool) -> Result<Option<SetOutcome>> {
        let HostWork::Commit { net, bytes } = work else { return Ok(None) };
        if inside && let Some(refusal) = LiveTransient::structural_refusal(&self.circuit.abi, work) {
            return Ok(Some(refusal));
        }
        let shadow = self.circuit.abi.digital.shadow(DigitalNetId(net.0), 0, bytes).map_err(DigitalSolverAdapter::digital_error)?;
        Ok(match shadow {
            EngineShadow::Refused { check } => Some(SetOutcome::Refused { reason: format!("where condition {check} is false") }),
            EngineShadow::Reshape { instance } if inside => {
                Some(SetOutcome::Refused { reason: format!("instance {instance} would need another shape inside a transient") })
            }
            EngineShadow::Accept | EngineShadow::Reshape { .. } => None,
        })
    }

    /// The refusal of a write inside the run to a structural net of `bound`, which holds its engine: the instances that
    /// read it would have to be created again (ABI §9.3).
    fn structural_refusal(bound: &BindBound, work: &HostWork) -> Option<SetOutcome> {
        let HostWork::Commit { net, .. } = work else { return None };
        let written = bound.digital.plan().nets.get(net.0 as usize).filter(|written| written.structural)?;
        Some(SetOutcome::Refused { reason: format!("`{}` is structural: it does not change inside a transient", written.name) })
    }
}

/// An action the host gave before the run, kept for it.
struct GivenAction {
    /// The time it is for; `None` for the start.
    time: Option<f64>,
    /// The action.
    action: LiveAction,
    /// The name of the net it forces or releases: a circuit bound again may give the net another id.
    net: Option<String>,
    /// Whether the call that gave it judged it, over the values that stand at its time.
    judged: bool,
}

impl GivenAction {
    /// `action` for `time`, over the nets of `bound`: a force or a release of a net it does not have is refused.
    fn new(action: LiveAction, time: Option<f64>, bound: &BindBound) -> Result<GivenAction> {
        let net = match &action {
            LiveAction::Force { place, .. } | LiveAction::Release { place } => {
                let net = bound.digital.plan().nets.get(place.net.0 as usize);
                Some(net.ok_or_else(|| LiveTransient::refused(format!("the circuit has no net {}", place.net.0)))?.name.clone())
            }
            _ => None,
        };
        Ok(GivenAction { time, action, net, judged: false })
    }

    /// The action over the nets of `bound`, the binding the run starts with.
    fn work(&self, bound: &BindBound) -> Result<HostWork> {
        let mut work = self.action.work(bound)?;
        if let (Some(name), HostWork::Force { place, .. } | HostWork::Release { place }) = (&self.net, &mut work) {
            let net = bound.digital.plan().net_by_name(name);
            place.net = NetId(net.ok_or_else(|| LiveTransient::refused(format!("the net `{name}`, forced before the run, is no longer in the circuit")))?.0);
        }
        Ok(work)
    }
}

impl LiveAction {
    /// The action over the nets of `bound`, which holds its engine: a name the circuit does not have, or a value that
    /// does not fit, is refused.
    fn work(&self, bound: &BindBound) -> Result<HostWork> {
        Ok(match self {
            LiveAction::Write { net, value } => {
                let (net, bytes) = bound.net_bytes(net, value)?;
                HostWork::Commit { net: NetId(net.0), bytes }
            }
            LiveAction::Set { path, param, value } => {
                let (net, bytes) = bound.param_bytes(path, param, value)?;
                HostWork::Commit { net: NetId(net.0), bytes }
            }
            LiveAction::Force { place, bytes } => HostWork::Force { place: *place, bytes: bytes.clone() },
            LiveAction::Release { place } => HostWork::Release { place: *place },
            LiveAction::ForceNode { node, value } if !value.is_finite() => {
                return Err(LiveTransient::refused(format!("node `{node}` cannot be held at {value} V")));
            }
            LiveAction::ForceNode { node, value } => HostWork::Force { place: LiveAction::node_place(bound, node)?, bytes: ForceableNode::bytes(*value) },
            LiveAction::ReleaseNode { node } => HostWork::Release { place: LiveAction::node_place(bound, node)? },
        })
    }

    /// The net whose force holds `node`: a node is forced and released as a net is, each action on its own.
    fn node_place(bound: &BindBound, node: &str) -> Result<HostPlace> {
        let net = bound.digital.plan().net_by_name(&ForceableNode::net_of(node)).ok_or_else(|| {
            LiveTransient::refused(format!("node `{node}` is not forceable: name it with `CircuitInstance::forceable` before the run"))
        })?;
        Ok(HostPlace { net: NetId(net.0), element: None })
    }
}

impl NetRead for LiveTransient {
    fn net(&self, id: NetId) -> Option<&[u8]> {
        self.parts.as_ref()?.digital.net(id)
    }

    fn net_window(&self, id: NetId, offset: u64, length: usize) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.parts.as_ref()?.digital.net_window(id, offset, length)
    }
}

impl VariableRead for LiveTransient {
    fn variable(&self, instance: &str, name: &str) -> Option<VariableReading<'_>> {
        self.parts.as_ref()?;
        self.circuit.abi.analog.variable(instance, name).map(piperine_analog_solver::device::VariableValue::reading)
    }
}

impl TermRead for LiveTransient {
    fn term_value(&self, instance: &str, term: &str) -> Option<f64> {
        let parts = self.parts.as_ref()?;
        parts.solver.terms_evaluated.then(|| self.circuit.abi.analog.accepted_flow(instance, term, false)).flatten()
    }
}
