//! The seam between the owner and its two sub-solvers (ABI §8.5, Annex D): the
//! traits `DigitalSide` and `AnalogSide` and the plain data they exchange.
//! Every type in a signature is a number, bytes, a `String` or defined here, so
//! neither sub-solver depends on the owner; `solver-abi-integration` writes one
//! thin adapter per side.

use piperine_analog_solver::error::Result;

use super::cancel::CancelFlags;
use super::gradient::{InstantMotion, Motion, PointMotions, RecordMotion, SlotMotion, TangentSolve};
use super::sink::SinkInterest;
use super::statistics::StepBudget;

/// A discrete instant's time in session ticks.
pub type Tick = i64;

/// What an operating-point variable gave at a solution: its bytes, or the message of the panic of its function (§21 rule 6).
pub type VariableReading<'a> = std::result::Result<&'a [u8], &'a str>;

/// A discrete net as the seam names it: its index in the digital side's plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetId(pub u32);

/// A slot of the analog side's own copy of the discrete values its functions read (ABI Annex D).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnalogCopySlot(pub u32);

impl AnalogCopySlot {
    /// The slot as a position in the vectors that hold the copy.
    pub fn position(self) -> usize {
        self.0 as usize
    }
}

/// An event net as the seam names it: the net a firing is committed to, a host watch listens on
/// and a `CROSS` watch fires (ABI §4.3, §6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventNetId(pub u32);

/// The place of a continuous value in the samples the analog side hands the digital side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SampleIndex(pub u32);

impl SampleIndex {
    /// The place of a pin no reaction reads: no sample holds it.
    pub const UNREAD: SampleIndex = SampleIndex(u32::MAX);
}

/// A discrete value the analog side reads, changed: `slot` indexes the analog
/// side's own copy of the discrete pins its functions read (ABI Annex D
/// "its own copy, updated only by boundary events").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveredChange {
    /// Index of the discrete value in the analog side's copy.
    pub slot: AnalogCopySlot,
    /// Updated value in the discrete pin's layout.
    pub bytes: Vec<u8>,
}

/// Why the discrete side stopped before an instant: the protocol's own copy of the sub-solver's
/// cause, so the seam names no type of either sub-solver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SideLandingCause {
    /// A carrier the analog side reads changed at a microstep of the instant.
    AnalogReadChanged,
    /// A firing reaction reads a continuous pin itself.
    ContinuousRead,
    /// A firing reaction is flagged by the static reach analysis only.
    DeclaredReach,
    /// A firing reaction is `IRREVERSIBLE` (R6).
    Irreversible,
    /// An event or a net the host watches fired as its watch asks (R7).
    HostWaiter,
    /// The host waits for the instant's time (`DigitalWaits::stop`).
    HostStop,
    /// The host's cancel flag is set (`DigitalSide::heed_cancel`), and no other cause makes the instant a landing.
    HostCancel,
    /// A net only a variable of the host reads changed, in a design with nothing continuous of its own, and no other cause makes the
    /// instant a landing.
    Observed,
}

impl SideLandingCause {
    /// Whether the instant is a time point of §17.2 rule 2: false for `Irreversible`,
    /// `HostWaiter`, `HostCancel` and `Observed`, which land the step without making the instant a time point.
    pub fn is_time_point(&self) -> bool {
        !matches!(self, SideLandingCause::Irreversible | SideLandingCause::HostWaiter | SideLandingCause::HostCancel | SideLandingCause::Observed)
    }
}

/// What a host waits on or forces: a net, or one element of an array net.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HostPlace {
    /// The net.
    pub net: NetId,
    /// The element of an array net; `None` for the whole net.
    pub element: Option<u64>,
}

/// What a host does to a run it pauses, resolved: every net by its id, every value as its bytes.
#[derive(Clone, Debug, PartialEq)]
pub enum HostWork {
    /// A write of a whole net.
    Commit {
        /// The net.
        net: NetId,
        /// Its bytes.
        bytes: Vec<u8>,
    },
    /// A force of a net or an element.
    Force {
        /// What is forced.
        place: HostPlace,
        /// The bytes it holds.
        bytes: Vec<u8>,
    },
    /// The release of a forced net or element.
    Release {
        /// What is released.
        place: HostPlace,
    },
}

/// When a watch of the host's on a net fires, judged at the end of each microstep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DigitalWatchCondition {
    /// The net changed; the initial value at the start counts.
    Change,
    /// The net went from false to true; the first value it holds is no edge.
    Rise,
    /// The net went from true to false; the first value it holds is no edge.
    Fall,
    /// The net changed to these bytes.
    Equals(Vec<u8>),
    /// A commit to the record net applied in the microstep.
    Record,
}

/// One watch of the host's on the discrete side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigitalWatch {
    /// What is watched.
    pub place: HostPlace,
    /// When it fires.
    pub condition: DigitalWatchCondition,
}

/// What the host waits for on the discrete side.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DigitalWaits {
    /// Each watch, with the index of the wait it belongs to (a wait on a stream has one watch per net of the stream).
    pub watches: Vec<(u32, DigitalWatch)>,
    /// The index of each wait a force or a release of the host's fires as it takes effect.
    pub forces: Vec<u32>,
    /// The earliest time the host waits for: its instant is a landing, and suspends after its microstep 0.
    pub stop: Option<Tick>,
}

/// Where an instant suspended for the host (`InstantOutcome::host_stop`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostStop {
    /// The index of each wait whose watch fired in the microstep; empty at a stop asked for by its time.
    pub fired: Vec<u32>,
    /// The microstep it suspended after.
    pub microstep: u32,
}

/// One side of a crossing the host waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossingSide {
    /// An unknown of the circuit, by its index.
    Unknown(usize),
    /// A term in no equation, by the positions of its instance and of itself: the value of a signal that has no unknown.
    Term(usize, usize),
}

/// A crossing the host waits for: `v(plus) - v(minus)` through `level`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostCrossing {
    /// The positive side; `None` for ground.
    pub plus: Option<CrossingSide>,
    /// The negative side; `None` for ground.
    pub minus: Option<CrossingSide>,
    /// The level crossed, in the unknown's unit.
    pub level: f64,
    /// Whether a crossing upward is waited for.
    pub rises: bool,
    /// Whether a crossing downward is waited for.
    pub falls: bool,
}

/// How far `DigitalSide::advance` got (ABI §8.5, Annex D).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceOutcome {
    /// Every due instant strictly before the target ran; none was a landing.
    Reached,
    /// The first instant at `tick` must be a landing, for `cause`: R4 makes it a time point, or
    /// it fires an `IRREVERSIBLE` reaction, a host watch included. That instant is untouched (the
    /// side restored its sub-checkpoint `c_s`); every instant before it ran.
    Landing {
        /// Tick of the untouched landing instant.
        tick: Tick,
        /// Why that instant requires a landing.
        cause: SideLandingCause,
    },
    /// A reaction at `tick` returned `FINISH`: the step lands there and the
    /// analysis ends after that instant, which is a time point. As for
    /// `Landing`, the instant itself is untouched.
    Final(Tick),
}

/// The phase an instant runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstantMode {
    /// An instant of an equilibrium (`STATIC` reads 1).
    pub is_static: bool,
    /// Fire `SETTLE` once the microstep loop is quiet (the instant is a time point).
    pub settle: bool,
}

/// The latest ticks a reaction's `HORIZON` may reach at an instant (ABI §7.1, Annex D).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideHorizon {
    /// The stop time: the bound when nothing queued reaches the reaction.
    pub stop: Tick,
    /// The bound for a reaction a `CROSS` watch can reach: the current instant
    /// while the analog side has unknowns (a crossing may fire in the very next
    /// step, which is not proposed yet), the stop time when it has none.
    pub crossing: Tick,
}

/// What running (or resuming) an instant did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstantOutcome {
    /// The values the analog side reads that the instant changed, microstep 0
    /// included: the solve at the instant read the value before it (the left
    /// value), so every change reaches the analog side after that solve.
    pub boundary: Vec<DeliveredChange>,
    /// One of those changes came from a host write to a `PARAM` or `GLOBAL` net.
    pub host_param_write: bool,
    /// A reaction returned `FINISH`.
    pub finish: bool,
    /// The values the analog side reads that the settle commits held by the instant will give: the
    /// solve that arrives at the next time point reads them (§15 S2). Not yet applied on the
    /// discrete side, so no `boundary` entry repeats them.
    pub settle_boundary: Vec<DeliveredChange>,
    /// Those commits continue the motion of the time points before (§15 S3): the step that reads them reads no jump.
    pub settle_continues: bool,
    /// When a value the analog side reads passed within a transient instant, held at the end of
    /// one microstep and lost at a later one (a pulse, docs/spec §15.2 rule 4): the values the
    /// zero-width solve at the instant reads, each one the instant changed at the first value it
    /// passed through, or at its value after the instant. Each part of an instant a host watch
    /// suspends reports the whole instant so far. The instant's settle phase has not run
    /// then, whatever its mode: the owner runs it after that solve. Empty otherwise.
    pub passing: Vec<DeliveredChange>,
    /// The instant suspended for a wait of the host's (`DigitalSide::watch_host`, `stop_first_microstep`): it is not
    /// over, and the next `run_instant` at the same tick continues it at the microstep after this one.
    /// A host write or force made meanwhile is due there.
    pub host_stop: Option<HostStop>,
}

impl InstantOutcome {
    /// Joins the outcome `settled` of the settle phase run after the instant's rounds: what the
    /// phase changed, passed through and finished is added, and the settle commits it reports are the ones held.
    pub(super) fn absorb_settle(&mut self, settled: InstantOutcome) {
        self.boundary.extend(settled.boundary);
        self.passing.extend(settled.passing);
        self.host_param_write |= settled.host_param_write;
        self.finish |= settled.finish;
        self.settle_boundary = settled.settle_boundary;
        self.settle_continues = settled.settle_continues;
    }

    /// Whether the settle commits held make the next step read a jump (§15 S3).
    pub(super) fn settle_jumps(&self) -> bool {
        !self.settle_boundary.is_empty() && !self.settle_continues
    }
}

/// The discrete side's answer to a host write checked on a shadow (ABI §9.3, §9.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShadowOutcome {
    /// Commit it (also the answer for a net outside the parameter cone).
    Accept,
    /// A `check` pin of the written param came out false.
    Refused {
        /// Name of the check that failed.
        check: String,
    },
    /// A function of the cone returned `RESHAPE` for `instance`.
    Reshape {
        /// Instance whose shape must change.
        instance: String,
    },
}

/// The result of one analog attempt (ABI §8.5, Annex D).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttemptOutcome {
    /// The analog attempt converged and can be accepted.
    Converged,
    /// The step failed (Newton or truncation): propose again from the last acceptance.
    Rejected,
    /// A located crossing or a shortened step: the step must land at this time
    /// instead. The protocol lands on the nearest tick, at least one tick short
    /// of the target; when the time is at or past the target, or rounds to the
    /// end of a one-tick step, it takes the step at its end and calls `accept`,
    /// which then reports the crossing in `AcceptedSolution::fired`. Every retry counts
    /// toward `ProtocolOptions::max_rejections`.
    LandedEarlier(f64),
}

/// The test that refused an analog attempt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RejectionCause {
    /// The step failed the truncation-error test.
    Truncation,
    /// Newton did not converge on the step.
    #[default]
    Newton,
}

/// How the integrator restarts after a delivered change (the kept
/// discontinuity handling, solver-completeness Q7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Restart {
    /// No integration follows (an operating-point round).
    #[default]
    None,
    /// A value the analog side reads jumped at the accepted time: the next
    /// step starts first-order from the jump, as at a breakpoint.
    Integrator,
    /// The jump came from a settle commit: as `Integrator`, but the step after a step that read a jump
    /// too keeps the size the controller gives it.
    IntegratorSettled,
    /// The jump came from a host write to a `PARAM` or `GLOBAL` net: restart,
    /// and the next step is at most 1e-3 of the last one.
    IntegratorSmall,
}

/// An accepted analog solution, as the discrete side needs it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AcceptedSolution {
    /// The event pins of the `CROSS` watches that fired (ABI §6, §4.3, §6.4).
    pub fired: Vec<EventNetId>,
    /// The continuous values reactions read, in the discrete side's order.
    pub samples: Vec<f64>,
    /// The index of each crossing the host waits for (`AnalogSide::watch_crossings`) that the solution made.
    pub host_crossings: Vec<u32>,
}

/// A new origin of the clock the owner and the analog side share: the owner counts ticks from the
/// `epoch` it keeps and passes every time to the analog side as seconds since it. Past 2^52 ticks
/// (about 4.5 s at 1 fs) an `f64` second can no longer tell neighbouring ticks apart, so the
/// owner moves the origin forward to the accepted tick and the times it passes stay small (the
/// analog side keeps its own times, sums of controller steps, small the same way).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SideOrigin {
    /// How far the origin moved, in seconds.
    pub moved: f64,
    /// The time of the new origin since the start of the run, for what reads absolute time (a
    /// device's `$abstime`, a recorded step).
    pub time: f64,
    /// The stop time, in seconds since the new origin.
    pub stop: f64,
}

/// The analysis an observation belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideAnalysisKind {
    /// An operating point or its equilibrium rounds.
    #[default]
    OperatingPoint,
    /// A transient run.
    Transient,
}

/// One thing the sink sees (ABI §4.2, §6.6, §12). The sides fill
/// `path`, `time`, `microstep` and `kind`; the protocol stamps `analysis`.
#[derive(Clone, Debug, PartialEq)]
pub struct SideObservation {
    /// Path identifying the observed circuit item.
    pub path: String,
    /// Analysis during which the observation occurred.
    pub analysis: SideAnalysisKind,
    /// Observation time in seconds.
    pub time: f64,
    /// The microstep of the instant at `time` that made the observation; 0 for what the analog side observes, whose
    /// solve has no microstep.
    pub microstep: u32,
    /// Observed event and its associated data.
    pub kind: ObservationKind,
}

impl SideObservation {
    /// An observation with an empty path at time 0, a `Crossing`: what `SideObservations::reused` gives when it
    /// has no room kept.
    fn empty() -> SideObservation {
        SideObservation { path: String::new(), analysis: SideAnalysisKind::default(), time: 0.0, microstep: 0, kind: ObservationKind::Crossing }
    }

    /// Takes the vector of the observation's bytes out, emptied with its room kept (an empty one when its kind holds
    /// none); the kind is left a `Crossing`.
    pub fn take_bytes(&mut self) -> Vec<u8> {
        let mut bytes = match std::mem::replace(&mut self.kind, ObservationKind::Crossing) {
            ObservationKind::Change { bytes } | ObservationKind::Commit { bytes, .. } | ObservationKind::Record { bytes, .. } | ObservationKind::Trace { bytes, .. } | ObservationKind::Force { bytes } => bytes,
            ObservationKind::Crossing | ObservationKind::Release | ObservationKind::Warning { .. } => Vec::new(),
        };
        bytes.clear();
        bytes
    }
}

/// The observations a side drains, and the room of the ones delivered before: an observation the owner has handed to
/// its sink comes back here (`reuse`), and a side fills one of those (`reused`) instead of building a new one, so
/// once the room has grown a drain allocates nothing.
#[derive(Debug, Default)]
pub struct SideObservations {
    /// The observations drained and not yet taken, in order.
    filled: Vec<SideObservation>,
    /// Observations delivered before, kept for their room.
    spare: Vec<SideObservation>,
    /// The derivatives of the records among `filled`, each with the position of its record there, in order.
    motions: Vec<(usize, RecordMotion)>,
}

impl SideObservations {
    /// Adds `o` after the observations drained so far.
    pub fn push(&mut self, o: SideObservation) {
        self.filled.push(o);
    }

    /// Moves every observation of `made` after the ones drained so far, in order.
    pub fn append(&mut self, made: &mut Vec<SideObservation>) {
        self.filled.append(made);
    }

    /// An observation to fill and `push`: one delivered before when there is one, its path empty (its kind and bytes
    /// as they were: `SideObservation::take_bytes` takes the bytes' room).
    pub fn reused(&mut self) -> SideObservation {
        let mut o = self.spare.pop().unwrap_or_else(SideObservation::empty);
        o.path.clear();
        o
    }

    /// Keeps the room of `o`, which was delivered.
    pub fn reuse(&mut self, o: SideObservation) {
        self.spare.push(o);
    }

    /// Takes the observations drained so far, in order.
    pub fn drain(&mut self) -> std::vec::Drain<'_, SideObservation> {
        self.filled.drain(..)
    }

    /// Adds the derivatives `motions` of the record pushed last.
    pub fn push_motions(&mut self, motions: impl IntoIterator<Item = RecordMotion>) {
        if let Some(record) = self.filled.len().checked_sub(1) {
            self.motions.extend(motions.into_iter().map(|motion| (record, motion)));
        }
    }

    /// Takes the derivatives of the records drained so far, each with the position of its record among the observations.
    pub fn take_motions(&mut self) -> std::vec::Drain<'_, (usize, RecordMotion)> {
        self.motions.drain(..)
    }

    /// Drops the observations drained so far, keeping their room.
    pub fn clear(&mut self) {
        self.motions.clear();
        self.spare.append(&mut self.filled);
    }

    /// How many observations were drained and not yet taken.
    pub fn len(&self) -> usize {
        self.filled.len()
    }

    /// Whether no observation was drained since the last take.
    pub fn is_empty(&self) -> bool {
        self.filled.is_empty()
    }
}

/// What was observed.
#[derive(Clone, Debug, PartialEq)]
pub enum ObservationKind {
    /// A net changed to these bytes.
    Change {
        /// The net's new value in its layout.
        bytes: Vec<u8>,
    },
    /// A commit, with the reaction and the statement that made it (ABI §4.2) and the instants
    /// it was made and is due.
    Commit {
        /// Identifier of the reaction that made the commit.
        reaction: u32,
        /// Identifier of the statement within the reaction.
        statement: u32,
        /// Tick at which the commit was made.
        made: Tick,
        /// Tick at which the commit is due.
        due: Tick,
        /// Value committed in the destination's layout.
        bytes: Vec<u8>,
    },
    /// A `CROSS` watch fired.
    Crossing,
    /// A commit to a `RECORD` pin. `site` is the reaction and the statement that made it
    /// (ABI §4.2), so a record is decoded on its own, never by pairing it with a `Commit`;
    /// `None` for a record no statement made.
    Record {
        /// Reaction and statement identifiers, if a statement made the record.
        site: Option<(u32, u32)>,
        /// Recorded value in the pin's layout.
        bytes: Vec<u8>,
    },
    /// A `TRACE` watch written in Newton iteration `iteration`.
    Trace {
        /// Newton iteration in which the trace was written.
        iteration: u32,
        /// Traced value in the watch's layout.
        bytes: Vec<u8>,
    },
    /// A warning the run raised (§0.2): the host reads it as a record on `sim`. The observation's path is the instance.
    Warning {
        /// The warning's code, `Wppnn`.
        code: &'static str,
        /// What happened.
        message: String,
    },
    /// The host forced the net to these bytes.
    Force {
        /// The forced value in the net's layout.
        bytes: Vec<u8>,
    },
    /// The host released the net from its force.
    Release,
}

/// Where a look-ahead hands each instant it finished: the owner's way to take the observations of an instant
/// before the next one runs, so a digital-only run holds one instant of them and not the run's.
pub trait InstantDelivery {
    /// The instant at `tick` ran and stays run. `drain` moves the observations made since the last drain into the
    /// observations it is given, in instant order.
    fn instant_finished(&mut self, tick: Tick, drain: &mut dyn FnMut(&mut SideObservations));
}

/// The crossings of `CROSS` watches under a guard of discrete carriers that is false over a step (docs/spec §13 rule 5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClosedCrossings {
    /// Those whose guard is false from the start of the step to its end: the analog side does not locate them.
    pub over_the_step: Vec<EventNetId>,
    /// Those whose guard is false at the end of the step, with the commits due there: one made there is heard by nothing.
    pub at_the_end: Vec<EventNetId>,
}

/// The discrete sub-solver as the owner drives it.
pub trait DigitalSide {
    /// A checkpoint of the discrete store, the queue and the side's buffers.
    type Mark;
    /// From initial values at tick `at` (0, or a later start time): zero, commit every `init` and
    /// the host's initial writes, fire `START`, run the discrete functions (ABI Annex D).
    fn start(&mut self, at: Tick) -> Result<()>;
    /// The next point of a sweep, on the state the point before left: no `init` and no `START`, only what the host
    /// changed for this point is committed at microstep 0 of `at` (§16.1 rules 1 and 2).
    fn continue_point(&mut self, at: Tick) -> Result<()>;
    /// Applies the commits due at microstep 0 of `at` and settles the definitions, with no reaction run, before the
    /// first equilibrium solve of an operating point (§16 step 2). Returns the analog-read values it changed; the
    /// `run_instant(at, ..)` that follows goes on with that microstep.
    fn settle_definitions(&mut self, at: Tick, limit: SideHorizon) -> Result<Vec<DeliveredChange>>;
    /// The tick of the next queued commit, if any.
    fn next_due(&self) -> Option<Tick>;
    /// Runs the due instants strictly before `to`, stopping before a landing (ABI §8.5, Annex D). After each instant that
    /// ran and stays run the side calls `delivery.instant_finished`; an instant it rewinds is never delivered.
    fn advance(&mut self, to: Tick, delivery: &mut dyn InstantDelivery) -> Result<AdvanceOutcome>;
    /// The tick of the instant the last `advance` that failed was running: the instant its failure names, which lies before
    /// the target of a step that holds several. `None` from a side that runs no instant of its own before the target.
    fn failed_instant(&self) -> Option<Tick> {
        None
    }
    /// The crossings whose guard is false over the step from `start`, the mark taken where it begins, to `end`, once `advance` ran the
    /// instants between. Nothing changes. A side that cannot tell answers none: every crossing is located.
    fn closed_crossings(&mut self, _start: &Self::Mark, _end: Tick) -> ClosedCrossings {
        ClosedCrossings::default()
    }
    /// The values only a variable of the host reads that changed since the last call. They reach the analog side beside a solve
    /// (`AnalogSide::observe`) and make no landing, no round and no jump, so what the host reads moves nothing of the run.
    fn take_observed(&mut self) -> Result<Vec<DeliveredChange>> {
        Ok(Vec::new())
    }
    /// The flags `advance` reads before each instant from now on: once one is set the next instant is a landing
    /// (`SideLandingCause::HostCancel`). `None` reads nothing. The owner gives it for a step with no analog unknown, which
    /// may hold the whole run.
    fn heed_cancel(&mut self, flags: Option<CancelFlags>);
    /// Commits a firing of event pin `net` due at microstep 0 of `at` (C6).
    fn fire(&mut self, net: EventNetId, at: Tick) -> Result<()>;
    /// Reopens the instant `at` that `run_instant` just ran to its end, so the next `run_instant(at)`
    /// and a `fire` made before it continue its microstep numbering: at the microstep after its last
    /// one (`next_microstep`) or at its last one (the settle phase after the rounds, §19 Resolution).
    /// A side that does not number its microsteps does nothing.
    fn reopen(&mut self, _at: Tick, _next_microstep: bool) {}
    /// Whether the instant `at` would do nothing: no commit is due at it, none of its instants is
    /// suspended, no function waits to run and no reaction listens to `settle`. The owner then
    /// skips it (`pass_instant`) when no crossing fired there. A side that cannot tell answers
    /// `false`, which runs every instant.
    fn is_idle_at(&self, _at: Tick) -> bool {
        false
    }
    /// Moves the side's clock to `at` in place of an instant `is_idle_at` found idle.
    fn pass_instant(&mut self, _at: Tick) {}
    /// Runs (or, after a suspension, continues) the instant `at`. `samples` are
    /// the accepted continuous values reactions read; `limit` bounds each
    /// reaction's `HORIZON` (R5): `limit.crossing` for one a `CROSS` watch can
    /// reach, `limit.stop` otherwise. An `IRREVERSIBLE` reaction never runs its
    /// own clock past its bound.
    fn run_instant(&mut self, at: Tick, samples: &[f64], limit: SideHorizon, mode: InstantMode) -> Result<InstantOutcome>;
    /// Makes the settle commits the last settle phases held due at microstep 0 of `tick`, the next
    /// time point the owner accepted (§15 S1), or the next sweep point (S6).
    fn land_settle_commits(&mut self, tick: Tick);
    /// Forgets the held settle commits: the stop time or the last sweep point was reached (§15 S6).
    fn drop_settle_commits(&mut self);
    /// A mark to `restore` to. It may journal what changes from here instead of copying the
    /// state, so it is taken `&mut` and ended with `release` once the step is accepted or undone.
    fn mark(&mut self) -> Self::Mark;
    /// Puts the side back as `mark` found it. The mark stays valid until `release`.
    fn restore(&mut self, mark: &Self::Mark);
    /// Ends a mark. Marks are released newest first; a side that copies its state needs nothing.
    fn release(&mut self, _mark: Self::Mark) {}
    /// Runs the parameter cone downstream of a host write on a shadow (P6).
    fn shadow(&self, net: NetId, offset: u32, bytes: &[u8]) -> Result<ShadowOutcome>;
    /// Queues a host commit due at `at` (the next microstep when `at` is the
    /// current instant).
    fn host_commit(&mut self, net: NetId, offset: u32, bytes: &[u8], at: Tick) -> Result<()>;
    /// The name of the net behind boundary slot `slot`, as the user reads it
    /// (the instance path and pin name), for error reports such as `E0506`.
    fn net_name(&self, slot: AnalogCopySlot) -> String;
    /// What the host waits for from now on, in place of the waits of the last call. A watch compares with the bytes its
    /// net holds now. An instant that fires one is a landing (`SideLandingCause::HostWaiter`), as is the one at
    /// `waits.stop` (`SideLandingCause::HostStop`), and `run_instant` suspends it (`InstantOutcome::host_stop`).
    /// Called only for a run a host pauses.
    fn watch_host(&mut self, waits: &DigitalWaits);
    /// The instant `tick`, which the owner is about to run, suspends after its microstep 0
    /// (`InstantOutcome::host_stop`): the analog side reached a crossing the host waits for there.
    fn stop_first_microstep(&mut self, tick: Tick);
    /// Refuses by name the `work` that `host_commit`, `force` or `release_force` at `at` would refuse for what it asks.
    /// Nothing changes: the owner asks before it opens the instant `at` again.
    fn check_host(&self, work: &HostWork, at: Tick) -> Result<()>;
    /// Forces `place` to `bytes` from `at` on, whatever its writers give: due at microstep 0 of `at`, or at the next
    /// microstep when `at` is the instant suspended or reopened, as `host_commit` is.
    fn force(&mut self, place: HostPlace, bytes: &[u8], at: Tick) -> Result<()>;
    /// Releases `place` at `at`, due as `force` is: it takes the value its writers last gave.
    fn release_force(&mut self, place: HostPlace, at: Tick) -> Result<()>;
    /// The last microstep of the last instant run: 0 for a side that does not number them.
    fn last_microstep(&self) -> u32 {
        0
    }
    /// Moves the observations made since the last drain into `out`, in instant order.
    fn drain(&mut self, out: &mut SideObservations);
    /// Narrows what the side observes to what the sink reads, from now on; given once, before the run. A side that
    /// cannot narrow keeps observing everything, which no sink can tell apart from what it reads.
    fn watch(&mut self, _interest: &SinkInterest) {}
    /// A discrete net's bytes as it stands (`None`: the side does not expose its nets). The
    /// host's step observer reads nets through it.
    fn net(&self, _id: NetId) -> Option<&[u8]> {
        None
    }
    /// A discrete net's bytes as the host prints them: [`net`](DigitalSide::net), or for an array net the bytes of
    /// every element one after another (an element never committed is its initial value), built per call.
    fn net_bytes(&self, id: NetId) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.net(id).map(std::borrow::Cow::Borrowed)
    }
    /// How the time of the earliest pending commit moves, by param; `None` with none pending, and for a side that carries no
    /// derivative.
    fn due_motion(&self) -> Option<Vec<Motion>> {
        None
    }
    /// Says how the instant about to run, and the samples it reads, move. Given before every call that runs one.
    fn give_motion(&mut self, _motion: &InstantMotion) -> Result<()> {
        Ok(())
    }
    /// The reals of the analog copy that move, by param: of the values the last instant passed through (`passed`), or of what
    /// the copy holds once everything is delivered. A slot that is not here does not move.
    fn slot_motions(&self, _passed: bool) -> Result<Vec<Vec<SlotMotion>>> {
        Ok(Vec::new())
    }
    /// The derivative of the real at byte `leaf` of `net` with respect to param `param`; `None` when the side carries none.
    fn real_motion(&self, _param: usize, _net: NetId, _leaf: u32) -> Option<Motion> {
        None
    }
    /// The `length` bytes of [`net_bytes`](DigitalSide::net_bytes) from byte `offset` on; `None` past their end. A side
    /// that keeps the elements of an array apart reads the ones the range covers and no other.
    fn net_window(&self, id: NetId, offset: u64, length: usize) -> Option<std::borrow::Cow<'_, [u8]>> {
        let start = usize::try_from(offset).ok()?;
        self.net(id)?.get(start..start.checked_add(length)?).map(std::borrow::Cow::Borrowed)
    }
    /// Whether `place` has the value `bytes` now, in the net's layout. Of one element of an array, that element alone is read.
    fn holds(&self, place: HostPlace, bytes: &[u8]) -> bool {
        match place.element {
            None => self.net_bytes(place.net).is_some_and(|whole| *whole == *bytes),
            Some(element) => {
                let offset = element.checked_mul(bytes.len() as u64);
                offset.and_then(|offset| self.net_window(place.net, offset, bytes.len())).is_some_and(|read| *read == *bytes)
            }
        }
    }
}

/// What bounded the step the analog side last proposed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProposalBound {
    /// The step controller's own choice.
    #[default]
    Controller,
    /// The step was cut to the analog side's `max_step`.
    MaxStep,
    /// The step was cut to a `bound_step` cap.
    Cap,
    /// The step was cut to the stop time.
    Stop,
}

/// The analog sub-solver as the owner drives it.
pub trait AnalogSide {
    /// A checkpoint of the solution and the histories. The step reduction a
    /// rejected attempt made is not part of it: it survives `restore`, so the
    /// next `propose` after a rejection is smaller (the protocol also caps
    /// consecutive rejections, `ProtocolOptions::max_rejections`).
    type Mark;
    /// Whether there is anything continuous to solve or to evaluate: an unknown, or, in a circuit with none, a value of the analog
    /// functions the run reads.
    fn has_unknowns(&self) -> bool;
    /// Whether the functions are evaluated for the variables the host reads alone (`has_unknowns` with nothing continuous in the
    /// design): the end of a step is then a time point only where it would be one without the host's reading.
    fn only_observes(&self) -> bool {
        false
    }
    /// Whether the analog side bounds each step. False when it only observes and no variable of the host reads the time: a value then
    /// moves where the discrete side lands for it alone, and a step goes that far.
    fn bounds_steps(&self) -> bool {
        self.has_unknowns()
    }
    /// Updates the analog copy of values only a variable of the host reads: no restart and no jump, the solve reads none of them.
    fn observe(&mut self, _changes: &[DeliveredChange]) {}
    /// Evaluates the variables of the host again at the last equilibrium, after an `observe` that followed it.
    fn refresh_variables(&mut self) -> Result<()> {
        Ok(())
    }
    /// The crossings the next attempts do not locate, in place of those of the last call: nothing hears them in the step.
    fn close_crossings(&mut self, _closed: &[EventNetId]) {}
    /// The next step's end (step control, `CAP` watches), at most `stop`. `next_due` is the next
    /// scheduled time point in seconds (the discrete side's next queued commit), when there is one.
    fn propose(&mut self, now: f64, stop: f64, next_due: Option<f64>) -> f64;
    /// What bounded the step the last `propose` returned.
    fn proposal_bound(&self) -> ProposalBound {
        ProposalBound::Controller
    }
    /// Updates the analog copy of discrete values after the accepted solution
    /// at the instant that changed them; `restart` says how the next step starts.
    fn deliver(&mut self, boundary: &[DeliveredChange], restart: Restart);
    /// Solves a step to `to` on the current copy of discrete values (the left
    /// value at a scheduled instant); `landing` says the step ends exactly on
    /// `to` (a scheduled instant, as at a breakpoint) and not on this side's own proposal.
    fn attempt(&mut self, to: f64, landing: bool) -> Result<AttemptOutcome>;
    /// The test that refused the last attempt this side answered `Rejected`.
    fn rejection_cause(&self) -> RejectionCause;
    /// The numbers of a run that has made every attempt it is allowed: the protocol, which knows what ended each step, refuses
    /// the next one with them.
    fn exhausted_budget(&self) -> Option<StepBudget> {
        None
    }
    /// Accepts the last converged attempt.
    fn accept(&mut self) -> Result<AcceptedSolution>;
    /// Solves the equilibrium (`STATIC = 1`) and evaluates watches there.
    fn equilibrium(&mut self) -> Result<AcceptedSolution>;
    /// Captures analog state for a possible rejected step or retake. It may write over a mark that was released.
    fn mark(&mut self) -> Self::Mark;
    /// Restores analog state to a previously captured mark.
    fn restore(&mut self, mark: &Self::Mark);
    /// Ends a mark, which nothing restores any more; a side that keeps no buffer for the next needs nothing.
    fn release(&mut self, _mark: Self::Mark) {}
    /// Solves once more at the time of the last accepted solution, on the discrete values delivered
    /// since (docs/spec §15.2 rule 4): a backward-Euler step of width ε = 1e-6 tick from that
    /// solution, its time kept there. Every `ddt` state moves by at most ε times its derivative,
    /// far below any tolerance, so no integrand gains area a tolerance sees, and what the delivered
    /// values force takes effect. The solution
    /// replaces the accepted one at that time; the next step reads a jump. `None`: it did not converge.
    fn zero_width(&mut self) -> Result<Option<AcceptedSolution>>;
    /// Takes back the last `accept` and puts the side back as `mark` found it, so the same step
    /// can be attempted again after a delivery (§15.2 rule 4). A side whose `accept` keeps nothing
    /// beyond what `restore` undoes needs no more than the default.
    fn retake(&mut self, mark: &Self::Mark) {
        self.restore(mark);
    }
    /// The crossings the host waits for from now on, each with the index of its wait, in place of those of the last
    /// call. They are located as the design's own `CROSS` watches are, and `AcceptedSolution::host_crossings` names the
    /// ones an accepted solution made. Called only for a run a host pauses.
    fn watch_crossings(&mut self, watches: &[(u32, HostCrossing)]) -> Result<()>;
    /// Moves the trace records of the attempts since the last drain into `out`.
    fn drain_traces(&mut self, out: &mut Vec<SideObservation>);
    /// Moves the warnings raised since the last drain into `out`. A side that raises none has nothing to move.
    fn drain_warnings(&mut self, _out: &mut Vec<SideObservation>) {}
    /// The solution as it stands, indexed as `AnalogReference::index` (empty: the side does not
    /// expose it). The host's step observer reads unknowns through it.
    fn solution(&self) -> &[f64] {
        &[]
    }
    /// What operating-point variable `name` of instance `instance` gave at the last accepted solution (ABI §6.5), its bytes or the
    /// message of the panic of its function, which the host's step observer reads by path; `None`: the side keeps no such variable.
    fn operating_point_variable(&self, _instance: &str, _name: &str) -> Option<VariableReading<'_>> {
        None
    }
    /// The flow of term `term` of instance `instance` at the last accepted solution, which the host's step observer
    /// reads by path; `None`: the side knows no such term.
    fn term_value(&self, _instance: &str, _term: &str) -> Option<f64> {
        None
    }
    /// Differentiates the solve `solve`, accepted last, and says how the instant at its end moves. `due` is how the commits due at that
    /// instant move, when there are any. It writes the side's derivatives alone: no value a later solve reads.
    fn differentiate(&mut self, _solve: TangentSolve, _due: Option<&[Motion]>) -> Result<InstantMotion> {
        Ok(InstantMotion::default())
    }
    /// Takes how the discrete values move from now on, by param (`DigitalSide::slot_motions`), once `changed` was delivered.
    fn take_motions(&mut self, _changed: &[DeliveredChange], _motions: &[Vec<SlotMotion>]) -> Result<()> {
        Ok(())
    }
    /// The derivatives of the last accepted point; `None` for a side that carries none.
    fn point_motions(&self) -> Option<PointMotions> {
        None
    }
    /// Moves the origin of the side's clock: every time it holds, and every time it is given from
    /// now on, is seconds since `origin`. Called between steps and only past 2^52 ticks, so no run
    /// shorter than that sees it. A side that keeps no clock needs nothing.
    fn rebase(&mut self, _origin: SideOrigin) {}
    /// The time of the last accepted step as the side keeps it (`None`: it keeps none, and the
    /// owner's own time of the step stands). The two differ in the last bit, since the owner's
    /// is a whole number of ticks and the side's is a sum of its steps.
    fn step_time(&self) -> Option<f64> {
        None
    }
}
