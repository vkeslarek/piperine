//! Scripted stand-ins for the two sub-solvers (feature `solver-abi-core`,
//! design `protocol` "Stubs"): each side replays a plain list of answers and
//! records every call, in order, into one log shared by both sides (and by any
//! host waiter a test registers), so a test reads the protocol's call sequence.
//! An exhausted list answers with the neutral value (`Reached`, no boundary,
//! an empty `Outcome`, `Accept`, `Converged`, the stop time).

use std::cell::{Cell as StdCell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use piperine_analog_solver::error::Result;
use piperine_solver::protocol::{
    AnalogCopySlot, CancelFlags, EventNetId, NetId, AcceptedSolution, AdvanceOutcome, AnalogSide, AttemptOutcome, DeliveredChange, DigitalSide, DigitalWaits, HostCrossing, HostPlace, HostWork, InstantDelivery, SideHorizon, InstantMode, SideObservation, SideObservations, SideOrigin, InstantOutcome,
    ProposalBound, RejectionCause, Restart, ShadowOutcome, Tick,
};

/// One recorded call.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    /// The discrete side started.
    Start,
    /// The discrete side went on to the next point of a sweep, at a tick.
    ContinuePoint(Tick),
    /// The discrete side settled its definitions before a first solve, at a tick.
    SettleDefinitions(Tick),
    /// The discrete side advanced to a tick.
    Advance(Tick),
    /// An instant of a look-ahead finished at a tick and was handed to the delivery.
    InstantFinished(Tick),
    /// A function fired at a tick.
    Fire(u32, Tick),
    /// An instant ran.
    RunInstant {
        /// The instant's tick.
        at: Tick,
        /// The analog samples it read.
        samples: Vec<f64>,
        /// The horizon it ran under.
        limit: SideHorizon,
        /// How it ran.
        mode: InstantMode,
    },
    /// Settle commits landed at a tick.
    LandSettleCommits(Tick),
    /// Settle commits were dropped.
    DropSettleCommits,
    /// The discrete side was marked.
    DiscreteMark(u32),
    /// The discrete side was restored.
    DiscreteRestore(u32),
    /// A shadow write.
    Shadow(u32, Vec<u8>),
    /// A host commit.
    HostCommit {
        /// The net written.
        net: u32,
        /// The byte offset of the write.
        offset: u32,
        /// The bytes written.
        bytes: Vec<u8>,
        /// The tick of the write.
        at: Tick,
    },
    /// What the host waits for on the discrete side was given.
    WatchHost(DigitalWaits),
    /// The instant at a tick is to suspend after its microstep 0.
    StopFirstMicrostep(Tick),
    /// A place was forced to bytes at a tick.
    Force(HostPlace, Vec<u8>, Tick),
    /// A place was released at a tick.
    ReleaseForce(HostPlace, Tick),
    /// The crossings the host waits for were given.
    WatchCrossings(Vec<(u32, HostCrossing)>),
    /// The observation buffer was drained.
    Drain,
    /// The analog side proposed a step.
    Propose(f64, f64),
    /// Boundaries were delivered with a restart.
    Deliver(Vec<DeliveredChange>, Restart),
    /// An attempt at a time.
    Attempt {
        /// The time attempted.
        to: f64,
        /// Whether the attempt lands on a boundary.
        landing: bool,
    },
    /// The origin changed.
    ChangeOrigin(SideOrigin),
    /// A step was accepted.
    Accept,
    /// A zero-width solve; it converges and takes the next scripted acceptance.
    ZeroWidth,
    /// An equilibrium solve.
    Equilibrium,
    /// The analog side was marked.
    AnalogMark(u32),
    /// The analog side was restored.
    AnalogRestore(u32),
    /// Traces were drained.
    DrainTraces,
}

/// The log both scripted sides record their calls into.
pub type Log = Rc<RefCell<Vec<Call>>>;

/// The log both scripted sides write into, and the horizons they report.
pub struct ScriptedLog;

impl ScriptedLog {
    /// The horizon bounds of a `run_instant` call.
    pub fn horizon(stop: Tick, crossing: Tick) -> SideHorizon {
        SideHorizon { stop, crossing }
    }

    /// An empty log.
    pub fn new() -> Log {
        Rc::new(RefCell::new(Vec::new()))
    }

    /// The recorded calls for which `keep` holds.
    pub fn calls(log: &Log, keep: impl Fn(&Call) -> bool) -> Vec<Call> {
        log.borrow().iter().filter(|c| keep(c)).cloned().collect()
    }
}

/// A discrete side that answers from lists.
pub struct ScriptedDiscrete {
    /// The log this side records into.
    pub log: Log,
    /// The answers to `advance`, in order.
    pub advances: VecDeque<AdvanceOutcome>,
    /// The outcomes of `run_instant`, in order.
    pub instants: VecDeque<InstantOutcome>,
    /// The values each `settle_definitions` changed, in order.
    pub definitions: VecDeque<Vec<DeliveredChange>>,
    /// The shadows the side hands out.
    pub shadows: RefCell<VecDeque<ShadowOutcome>>,
    /// Observations made by each `advance`, in order.
    pub advance_observations: VecDeque<Vec<SideObservation>>,
    /// The instants each `advance` finishes, in order: the tick of each and what it observed. Each is handed to the
    /// delivery as the instant ends, before the next one; `advance_observations` stay in the buffer for the owner.
    pub advance_instants: VecDeque<Vec<(Tick, Vec<SideObservation>)>>,
    /// Observations made by each `run_instant`, in order.
    pub instant_observations: VecDeque<Vec<SideObservation>>,
    /// The next due tick.
    pub next: Option<Tick>,
    /// The net names behind boundary slots; an unnamed slot reads `slot <n>`.
    pub names: Vec<(u32, String)>,
    /// Each `reopen`, in order: its tick, and whether the instant goes on at the next microstep or at its last.
    pub reopens: Vec<(Tick, bool)>,
    buffer: Vec<SideObservation>,
    marks: StdCell<u32>,
}

impl ScriptedDiscrete {
    /// A discrete side with empty scripts, logging into `log`.
    pub fn new(log: &Log) -> ScriptedDiscrete {
        ScriptedDiscrete {
            log: Rc::clone(log),
            advances: VecDeque::new(),
            instants: VecDeque::new(),
            definitions: VecDeque::new(),
            shadows: RefCell::new(VecDeque::new()),
            advance_observations: VecDeque::new(),
            advance_instants: VecDeque::new(),
            instant_observations: VecDeque::new(),
            next: None,
            names: Vec::new(),
            reopens: Vec::new(),
            buffer: Vec::new(),
            marks: StdCell::new(0),
        }
    }

    fn record(&self, c: Call) {
        self.log.borrow_mut().push(c);
    }
}

/// A delivery that keeps what a look-ahead hands it: the tick of each finished instant and what it drained.
#[derive(Default)]
pub struct ScriptedDelivery {
    /// The tick of each instant finished, in order.
    pub ticks: Vec<Tick>,
    /// The observations drained, in order.
    pub drained: Vec<SideObservation>,
}

impl InstantDelivery for ScriptedDelivery {
    fn instant_finished(&mut self, tick: Tick, drain: &mut dyn FnMut(&mut SideObservations)) {
        self.ticks.push(tick);
        let mut out = SideObservations::default();
        drain(&mut out);
        self.drained.extend(out.drain());
    }
}

impl DigitalSide for ScriptedDiscrete {
    type Mark = u32;

    fn start(&mut self, _at: Tick) -> Result<()> {
        self.record(Call::Start);
        Ok(())
    }
    fn continue_point(&mut self, at: Tick) -> Result<()> {
        self.record(Call::ContinuePoint(at));
        Ok(())
    }
    fn settle_definitions(&mut self, at: Tick, _limit: SideHorizon) -> Result<Vec<DeliveredChange>> {
        self.record(Call::SettleDefinitions(at));
        Ok(self.definitions.pop_front().unwrap_or_default())
    }
    fn next_due(&self) -> Option<Tick> {
        self.next
    }
    fn advance(&mut self, to: Tick, delivery: &mut dyn InstantDelivery) -> Result<AdvanceOutcome> {
        self.record(Call::Advance(to));
        for (tick, observations) in self.advance_instants.pop_front().unwrap_or_default() {
            self.record(Call::InstantFinished(tick));
            self.buffer.extend(observations);
            delivery.instant_finished(tick, &mut |out| out.append(&mut self.buffer));
        }
        self.buffer.extend(self.advance_observations.pop_front().unwrap_or_default());
        Ok(self.advances.pop_front().unwrap_or(AdvanceOutcome::Reached))
    }
    fn fire(&mut self, net: EventNetId, at: Tick) -> Result<()> {
        self.record(Call::Fire(net.0, at));
        Ok(())
    }
    fn run_instant(&mut self, at: Tick, samples: &[f64], limit: SideHorizon, mode: InstantMode) -> Result<InstantOutcome> {
        self.record(Call::RunInstant { at, samples: samples.to_vec(), limit, mode });
        self.buffer.extend(self.instant_observations.pop_front().unwrap_or_default());
        Ok(self.instants.pop_front().unwrap_or_default())
    }
    fn reopen(&mut self, at: Tick, next_microstep: bool) {
        self.reopens.push((at, next_microstep));
    }
    fn land_settle_commits(&mut self, tick: Tick) {
        self.record(Call::LandSettleCommits(tick));
    }
    fn drop_settle_commits(&mut self) {
        self.record(Call::DropSettleCommits);
    }
    fn mark(&mut self) -> u32 {
        let m = self.marks.get();
        self.marks.set(m + 1);
        self.record(Call::DiscreteMark(m));
        m
    }
    fn restore(&mut self, mark: &u32) {
        self.record(Call::DiscreteRestore(*mark));
        self.buffer.clear();
    }
    fn shadow(&self, net: NetId, _offset: u32, bytes: &[u8]) -> Result<ShadowOutcome> {
        self.record(Call::Shadow(net.0, bytes.to_vec()));
        Ok(self.shadows.borrow_mut().pop_front().unwrap_or(ShadowOutcome::Accept))
    }
    fn host_commit(&mut self, net: NetId, offset: u32, bytes: &[u8], at: Tick) -> Result<()> {
        self.record(Call::HostCommit { net: net.0, offset, bytes: bytes.to_vec(), at });
        Ok(())
    }
    fn net_name(&self, slot: AnalogCopySlot) -> String {
        self.names.iter().find(|(s, _)| *s == slot.0).map(|(_, n)| n.clone()).unwrap_or_else(|| format!("slot {}", slot.0))
    }
    fn watch_host(&mut self, waits: &DigitalWaits) {
        self.record(Call::WatchHost(waits.clone()));
    }
    /// The script says where `advance` lands, so the flag is not read.
    fn heed_cancel(&mut self, _flags: Option<CancelFlags>) {}
    fn stop_first_microstep(&mut self, tick: Tick) {
        self.record(Call::StopFirstMicrostep(tick));
    }
    /// The script refuses nothing.
    fn check_host(&self, _work: &HostWork, _at: Tick) -> Result<()> {
        Ok(())
    }
    fn force(&mut self, place: HostPlace, bytes: &[u8], at: Tick) -> Result<()> {
        self.record(Call::Force(place, bytes.to_vec(), at));
        Ok(())
    }
    fn release_force(&mut self, place: HostPlace, at: Tick) -> Result<()> {
        self.record(Call::ReleaseForce(place, at));
        Ok(())
    }
    fn drain(&mut self, out: &mut SideObservations) {
        self.record(Call::Drain);
        out.append(&mut self.buffer);
    }
}

/// An analog side that answers from lists.
pub struct ScriptedAnalog {
    /// The log this side records into.
    pub log: Log,
    /// Whether the side has unknowns.
    pub unknowns: bool,
    /// The step proposals, in order.
    pub proposals: VecDeque<f64>,
    /// What bounded each proposal, in order; the controller's own when the list is exhausted.
    pub bounds: VecDeque<ProposalBound>,
    /// The `next_due` each `propose` was given, in order.
    pub next_dues: Vec<Option<f64>>,
    /// The answers to `attempt`, in order.
    pub attempts: VecDeque<AttemptOutcome>,
    /// The test said to have refused a rejected attempt.
    pub rejection_cause: RejectionCause,
    /// The acceptances, in order.
    pub accepts: VecDeque<AcceptedSolution>,
    /// The equilibrium answers, in order.
    pub equilibria: VecDeque<AcceptedSolution>,
    /// Trace records produced by each `attempt`, in order.
    pub traces: VecDeque<Vec<SideObservation>>,
    last_bound: ProposalBound,
    buffer: Vec<SideObservation>,
    marks: StdCell<u32>,
}

impl ScriptedAnalog {
    /// An analog side with empty scripts, logging into `log`.
    pub fn new(log: &Log) -> ScriptedAnalog {
        ScriptedAnalog {
            log: Rc::clone(log),
            unknowns: true,
            proposals: VecDeque::new(),
            bounds: VecDeque::new(),
            last_bound: ProposalBound::Controller,
            next_dues: Vec::new(),
            attempts: VecDeque::new(),
            rejection_cause: RejectionCause::default(),
            accepts: VecDeque::new(),
            equilibria: VecDeque::new(),
            traces: VecDeque::new(),
            buffer: Vec::new(),
            marks: StdCell::new(0),
        }
    }

    fn record(&self, c: Call) {
        self.log.borrow_mut().push(c);
    }
}

impl AnalogSide for ScriptedAnalog {
    type Mark = u32;

    fn has_unknowns(&self) -> bool {
        self.unknowns
    }
    fn propose(&mut self, now: f64, stop: f64, next_due: Option<f64>) -> f64 {
        self.record(Call::Propose(now, stop));
        self.next_dues.push(next_due);
        self.last_bound = self.bounds.pop_front().unwrap_or_default();
        self.proposals.pop_front().unwrap_or(stop)
    }
    fn proposal_bound(&self) -> ProposalBound {
        self.last_bound
    }
    fn deliver(&mut self, boundary: &[DeliveredChange], restart: Restart) {
        self.record(Call::Deliver(boundary.to_vec(), restart));
    }
    fn rebase(&mut self, origin: SideOrigin) {
        self.record(Call::ChangeOrigin(origin));
    }
    fn attempt(&mut self, to: f64, landing: bool) -> Result<AttemptOutcome> {
        self.record(Call::Attempt { to, landing });
        self.buffer.extend(self.traces.pop_front().unwrap_or_default());
        Ok(self.attempts.pop_front().unwrap_or(AttemptOutcome::Converged))
    }
    fn rejection_cause(&self) -> RejectionCause {
        self.rejection_cause
    }
    fn accept(&mut self) -> Result<AcceptedSolution> {
        self.record(Call::Accept);
        Ok(self.accepts.pop_front().unwrap_or_default())
    }
    fn zero_width(&mut self) -> Result<Option<AcceptedSolution>> {
        self.record(Call::ZeroWidth);
        Ok(Some(self.accepts.pop_front().unwrap_or_default()))
    }
    fn equilibrium(&mut self) -> Result<AcceptedSolution> {
        self.record(Call::Equilibrium);
        Ok(self.equilibria.pop_front().unwrap_or_default())
    }
    fn mark(&mut self) -> u32 {
        let m = self.marks.get();
        self.marks.set(m + 1);
        self.record(Call::AnalogMark(m));
        m
    }
    fn restore(&mut self, mark: &u32) {
        self.record(Call::AnalogRestore(*mark));
    }
    fn watch_crossings(&mut self, watches: &[(u32, HostCrossing)]) -> Result<()> {
        self.record(Call::WatchCrossings(watches.to_vec()));
        Ok(())
    }
    fn drain_traces(&mut self, out: &mut Vec<SideObservation>) {
        self.record(Call::DrainTraces);
        out.append(&mut self.buffer);
    }
}
