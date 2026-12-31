//! The transient protocol of ABI §8.5, Annex D over the two sides:
//!
//! ```text
//! C := checkpoint(discrete, analog, sink buffer)                 at accepted time t
//! 1. t_c := analog.propose(t, stop)           (the stop time when there is no unknown)
//! 2. discrete.advance(tick(t_c)): a Landing or Final shortens t_c to its tick
//! 3. attempt to t_c on the value before the instant (the left value), a landing when
//!    t_c is a scheduled instant
//! 4. Rejected: restore C, propose again.  LandedEarlier(t'): restore C, t_c := t', go to 2
//! 5. accept; fire the crossings at (t_c, 0); run the instant t_c, whose reactions read the
//!    solution at t_c, settling when it is a time point; deliver what it changed
//!    (microstep 0 included) with the restart the next step starts from
//! 6. t := t_c; a Final mark or a FINISH ends the analysis after this instant
//! ```
//!
//! Step 5 has two more cases (§15.2 rule 4, `retake`): when the step read a jump, a crossing of
//! its own fired and the instant changed what analog reads, the step is retaken to t_c with the
//! change and the retaken solution replaces the first; and when a value analog reads passed
//! within the instant (a pulse), a zero-width solve at t_c reads it, and the instant's settle
//! phase follows that solve.
//!
//! The order of steps 3 and 5 is the user's (solver-completeness context.md,
//! 2026-11-15: "ABI order: solve, then react"); the jump handling is the kept one.
//!
//! What a restore replays is discrete work only; one analog solve per landing.

pub(super) mod host;
pub(super) mod host_run;
mod instant_stage;
pub(super) mod motion;
mod operating_point;
mod parts;
mod retake;
pub(super) mod tangents;

use piperine_analog_solver::error::Seconds;
use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use host_run::RunHost;
pub use host_run::ProtocolWaits;
use instant_stage::StepInProgress;
pub(crate) use parts::ProtocolParts;
use tangents::RunGradients;
use retake::JumpRetake;
use super::cancel::CancelFlags;
use super::gradient::TangentSolve;
use super::sides::{
    AcceptedSolution, AdvanceOutcome, AnalogSide, SideAnalysisKind, AttemptOutcome, ClosedCrossings, RejectionCause, DigitalSide, SideOrigin, InstantOutcome, ProposalBound, Restart, Tick,
};
use super::statistics::{StepEnd, StepStatistics};
use super::sink::{SinkDelivery, Sink};
use super::step::{StepObserver, StepView};

/// What rejected the last attempt of a run of rejections.
#[derive(Clone, Copy)]
enum LastRejection {
    /// A test of the analog side.
    Test(RejectionCause),
    /// The attempt was made again to land on a crossing found inside it.
    Crossing,
}

impl LastRejection {
    /// What the failure of the run says of it.
    fn sentence(self) -> &'static str {
        match self {
            LastRejection::Test(RejectionCause::Truncation) => "the truncation-error test refused the last one",
            LastRejection::Test(RejectionCause::Newton) => "Newton did not converge in the last one",
            LastRejection::Crossing => "the last one was made again to land on a crossing inside it",
        }
    }
}

/// How the protocol maps time and bounds its loops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProtocolOptions {
    /// The session resolution: seconds per tick.
    pub seconds_per_tick: f64,
    /// Whether the analog side computes with a device of the design (`DigitalPlan::analog`), which says how the time of a
    /// tick is counted.
    pub analog: bool,
    /// The bound on the equilibrium solves of an operating point (`E0506`).
    pub max_rounds: u32,
    /// The bound on consecutive rejected attempts from one accepted time;
    /// beyond it the transient fails naming that time.
    pub max_rejections: u32,
}

impl ProtocolOptions {
    /// The default bound on consecutive rejected attempts.
    pub const MAX_REJECTIONS: u32 = 64;

    /// Options with the default bounds: 20 rounds, 64 rejections.
    pub fn new(seconds_per_tick: f64) -> ProtocolOptions {
        ProtocolOptions { seconds_per_tick, analog: true, max_rounds: 20, max_rejections: Self::MAX_REJECTIONS }
    }

    /// The time of the tick `ticks` as this run counts it: the discrete side's `DigitalPlan::time_of`, the product where
    /// the analog side computes with the design (`analog`) and the nearest `f64` where it does not. Not to be united with
    /// `TickResolution::seconds_of`, which tells a time a host asked for.
    pub fn step_seconds(&self, ticks: Tick) -> f64 {
        let per_second = (1.0 / self.seconds_per_tick).round();
        if !self.analog && 1.0 / per_second == self.seconds_per_tick { ticks as f64 / per_second } else { ticks as f64 * self.seconds_per_tick }
    }

    /// The tick nearest `t` seconds, by the rule of the discrete side's own clock (`TickResolution::tick_of`): past 2^50
    /// ticks a count can round up to the half over a tick its true value lies under, and that half is the tick under it.
    pub fn nearest_tick(&self, t: f64) -> Tick {
        let count = self.count(t);
        let per_second = (1.0 / self.seconds_per_tick).round();
        let half_from_under = count.abs() >= (1_i64 << 50) as f64 && count - count.floor() == 0.5 && 1.0 / per_second == self.seconds_per_tick && t.mul_add(per_second, -count) < 0.0;
        if half_from_under { count.floor() as Tick } else { count.round() as Tick }
    }

    /// `t` seconds as a count of ticks, not rounded, by the rule of the discrete side's own clock
    /// (`TickResolution::count`): past 2^50 ticks the quotient errs by up to half a tick and more, as the `f64` nearest
    /// 1e-15 is not 1e-15, so a tick that is a whole part of a second counts by its number in one.
    pub fn count(&self, t: f64) -> f64 {
        let quotient = t / self.seconds_per_tick;
        if quotient.abs() < (1_i64 << 50) as f64 {
            return quotient;
        }
        let per_second = (1.0 / self.seconds_per_tick).round();
        if 1.0 / per_second == self.seconds_per_tick { t * per_second } else { quotient }
    }

    /// The last tick not after `t` seconds: the tick an analysis that stops at `t` settles last. A time a few ulps short
    /// of a tick (a sum of controller steps) is that tick: the slack is relative, as the error of the sum is, and stays
    /// under half a tick, so a step never ends a tick or more past the proposal (nor past the `CAP` bound the proposal
    /// honors).
    pub fn floor_tick(&self, t: f64) -> Tick {
        let ticks = self.count(t);
        (ticks + (1e-9 + ticks.abs() * 1e-13).min(0.5)).floor() as Tick
    }
}

/// How an analysis ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ended {
    /// It ran to its end (the stop time; for an operating point, its settle).
    StopTime,
    /// A reaction returned `FINISH`; the analysis ended after the instant at this time.
    Finish(f64),
    /// It paused for the host, and goes on from there (`Protocol::advance_until`).
    Paused(PausedAt),
}

/// Where a run paused for the host, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PausedAt {
    /// The time of the instant, seconds.
    pub time: f64,
    /// Its tick.
    pub tick: Tick,
    /// The last microstep run.
    pub microstep: u32,
    /// Why it paused.
    pub reason: PauseReason,
}

/// Why a run paused for the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseReason {
    /// The wait of this index fired: the lowest of the ones that fired there.
    Wait(u32),
    /// The stop the host gave was reached, its instant whole.
    Stop,
    /// The host's cancel flag is set.
    Cancelled,
}

/// The owner's protocol over a discrete and an analog side.
pub struct Protocol<'s, D: DigitalSide, A: AnalogSide> {
    pub(super) discrete: D,
    pub(super) analog: A,
    pub(super) options: ProtocolOptions,
    /// The last accepted time.
    pub(super) now: f64,
    /// The tick of the last instant run, at or before `now`'s step: the tick
    /// the next step starts from. Equal to `tick(now)` except after a resume
    /// from a time off the grid.
    pub(super) now_tick: Tick,
    /// The tick the analog side counts its times from (0 until a run passes 2^52 ticks): every
    /// time handed to it is `(tick - epoch)` ticks long, so it stays small however long the run.
    pub(super) epoch: Tick,
    pub(super) in_transient: bool,
    pub(super) delivery: SinkDelivery<'s>,
    /// The time a `FINISH` ended the run at, if one did.
    pub(super) finished: Option<f64>,
    /// The operating point has started the discrete side.
    pub(super) started: bool,
    /// The continuous values reactions read, at the last accepted solution.
    pub(super) samples: Vec<f64>,
    /// The host's observer of accepted steps.
    pub(super) observer: Option<Box<dyn StepObserver + 's>>,
    /// The host's flag that ends a transient after an accepted step.
    cancel: Option<CancelFlags>,
    /// A settle commit was delivered to the analog side: the step that arrives at the next time
    /// point reads a jump (is sized and tested by §15.2 rule 6), until one is accepted (§15 S3).
    pub(super) settle_delivered: bool,
    /// What the settle phase of the last operating point changed and committed, not delivered yet: the analog side keeps
    /// the state its last round was solved with until a time point follows (§15 S3, §16.1 rule 4).
    pub(super) held_settle: Option<InstantOutcome>,
    /// How the accepted steps ended.
    pub(super) statistics: StepStatistics,
    /// What `statistics` held when the stretch of the step budget began.
    stretch_statistics: StepStatistics,
    /// Whether the step being taken reads a jump.
    jump: JumpRetake,
    /// The accepted step whose instant is suspended for the host.
    step: Option<StepInProgress<D::Mark, A::Mark>>,
    /// What the host waits for, in a run it pauses; `None` in a run that goes to its stop.
    host: Option<RunHost>,
    /// The derivatives the run carries; `None` in a run asked for none.
    gradients: Option<RunGradients>,
}

/// What one analog attempt of a step came to.
enum StepAttempt {
    /// AttemptOutcome again to the tick (`Some`), or propose again (`None`), from the restored checkpoint.
    Retake(Option<Tick>),
    /// The attempt converged and was accepted.
    Accepted(AcceptedSolution),
}

/// The step the protocol is about to attempt: where it ends and why.
struct PlannedStep {
    /// The tick the step ends on.
    tick: Tick,
    /// Whether its instant is a time point, so the settle phase runs.
    settle: bool,
    /// Whether the discrete side marked it the final instant.
    final_mark: bool,
    /// What cut the analog proposal.
    bound: ProposalBound,
    /// What the discrete side found before it.
    advance: AdvanceOutcome,
    /// The step must be solved at its tick exactly (§15): the step clamp raised the proposal to it, or an instant is
    /// due at it.
    exact: bool,
}

/// The accepted step's end: the instant the protocol runs there.
#[derive(Clone, Copy)]
struct StepInstant {
    /// The tick the step ends on.
    tick: Tick,
    /// Its time, seconds.
    time: f64,
    /// Whether the instant is a time point, so its settle phase runs.
    settle: bool,
    /// Whether the analog side has unknowns.
    unknowns: bool,
    /// The tick the run ends on.
    stop_tick: Tick,
}

/// The three marks of one checkpoint. The discrete mark exists only while the analog side has unknowns: a
/// step with none is never retaken, so a mark there would hold the engine's journal open for the whole run.
struct TransientCheckpoint<D, A> {
    discrete: Option<D>,
    analog: A,
    sink: usize,
}

impl<'s, D: DigitalSide, A: AnalogSide> Protocol<'s, D, A> {
    /// Starts a protocol at time zero with the given sides and resolution.
    pub fn new(discrete: D, analog: A, options: ProtocolOptions) -> Protocol<'s, D, A> {
        Protocol::from_parts(discrete, analog, ProtocolParts::new(options))
    }

    /// Hands every accepted step of a transient to `observer`, after the sink has the
    /// observations up to its time.
    pub fn with_step_observer(mut self, observer: Box<dyn StepObserver + 's>) -> Protocol<'s, D, A> {
        self.observer = Some(observer);
        self
    }

    /// Hands the observer the sides as they stand at `time`: after each flush, and for the start
    /// of a transient (called by its driver). The row of the step is at the time the analog side keeps, or at `time` where it
    /// keeps none; that of the stop is at the stop itself (§15).
    pub(crate) fn observe_step(&mut self, time: f64) {
        let gradients = self.gradients.as_ref().map(RunGradients::view);
        let row = self.analog.step_time().unwrap_or_else(|| self.delivery.told_time(time));
        StepView::observe(&mut self.observer, (row, time), &self.discrete, &self.analog, gradients);
    }

    /// Ends a transient with `AnalogError::Cancelled` after the first accepted step at which a flag of `flags` is
    /// set; a run a host pauses is paused there instead.
    pub fn with_cancel(mut self, flags: impl Into<CancelFlags>) -> Protocol<'s, D, A> {
        self.cancel = Some(flags.into());
        self
    }

    /// Sends every observation to `sink` from now on.
    pub fn with_sink(mut self, sink: Box<dyn Sink + 's>) -> Protocol<'s, D, A> {
        self.discrete.watch(&sink.interest());
        self.delivery.set_sink(sink);
        self
    }

    /// The discrete side at its current instant.
    pub fn discrete(&self) -> &D {
        &self.discrete
    }

    /// The analog side at its current state.
    pub fn analog(&self) -> &A {
        &self.analog
    }

    /// Mutable access to the analog side at its current state.
    pub fn analog_mut(&mut self) -> &mut A {
        &mut self.analog
    }

    /// Gives both sides back.
    pub fn into_sides(self) -> (D, A) {
        (self.discrete, self.analog)
    }

    /// The last accepted time.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// How the accepted steps of the transients run so far ended.
    pub fn statistics(&self) -> &StepStatistics {
        &self.statistics
    }

    /// The observations waiting for an acceptance.
    pub fn buffered(&self) -> usize {
        self.delivery.buffered()
    }

    /// Rounds a time in seconds to the nearest protocol tick.
    pub(super) fn tick(&self, t: f64) -> Tick {
        self.options.nearest_tick(t)
    }

    /// The last tick not after `t` (a step never ends past what was proposed): `ProtocolOptions::floor_tick`.
    fn floor_tick(&self, t: f64) -> Tick {
        self.options.floor_tick(t)
    }

    /// Converts a protocol tick to seconds from the start of the run.
    pub(super) fn time(&self, tick: Tick) -> f64 {
        self.options.step_seconds(tick)
    }

    /// The most ticks an `f64` count of seconds holds exactly: past it neighbouring ticks are closer
    /// than the spacing of the numbers (2^52 ticks, about 4.5 s at the default 1 fs). A run at or
    /// past it hands the analog side times since its [`epoch`](Self::epoch) instead.
    const EXACT_TICKS: Tick = 1 << 52;

    /// `tick` as seconds since the epoch: what the analog side is told of an instant. With the
    /// epoch at 0 it is `time(tick)`, bit for bit.
    pub(super) fn offset(&self, tick: Tick) -> f64 {
        self.options.step_seconds(tick - self.epoch)
    }

    /// The last tick not after the time `offset` seconds since the epoch.
    fn floor_offset(&self, offset: f64) -> Tick {
        self.epoch + self.floor_tick(offset)
    }

    /// The nearest tick to the time `offset` seconds since the epoch.
    fn nearest_offset(&self, offset: f64) -> Tick {
        self.epoch + self.tick(offset)
    }

    /// The time of the last accepted step, in seconds since the epoch: 0 once the epoch has
    /// moved there, `now` while it has not.
    fn now_offset(&self) -> f64 {
        if self.epoch == 0 { self.now } else { 0.0 }
    }

    /// Past 2^52 ticks moves the epoch to the tick just accepted and tells the analog side, so
    /// the times between the two stay small and every tick is exact however long the run. Under
    /// 2^52 ticks nothing moves.
    fn rebase_epoch(&mut self, stop_tick: Tick) {
        if self.now_tick < Self::EXACT_TICKS || self.epoch == self.now_tick {
            return;
        }
        let moved = self.offset(self.now_tick);
        self.epoch = self.now_tick;
        self.analog.rebase(SideOrigin { moved, time: self.now, stop: self.offset(stop_tick) });
    }

    /// The time reported for the step that ends at `tick`, a tick after `now_tick` or later. Past
    /// 2^52 ticks (about 4.5 s at the default 1 fs) neighbouring ticks are closer than an `f64`
    /// can tell apart, so `time(tick)` can equal the time already reached; the step is then
    /// reported one `f64` step after `now`, which keeps the reported time strictly advancing. The
    /// tick stays the exact instant of the discrete side and of the analog side (which is told
    /// `offset(tick)`), and a time the plain conversion already moves past `now` is unchanged.
    fn step_time(&self, tick: Tick) -> f64 {
        let time = self.time(tick);
        if time > self.now { time } else { self.now.next_up() }
    }

    /// Puts both sides back where `checkpoint` found them after an attempt that is made again: toward the instant
    /// `target` names, or counted against the rejections one time point allows.
    fn drop_attempt(&mut self, checkpoint: TransientCheckpoint<D::Mark, A::Mark>, target: Option<Tick>, rejections: &mut u32, t_c: f64) -> Result<()> {
        let last = match target {
            Some(_) => LastRejection::Crossing,
            None => LastRejection::Test(self.analog.rejection_cause()),
        };
        self.restore(&checkpoint)?;
        self.release(checkpoint);
        *rejections += 1;
        if target.is_some() {
            self.statistics.record_retake();
        }
        self.refuse_rejections(*rejections, t_c, last)
    }

    /// Captures both sides and the buffered observations for a possible retake.
    fn checkpoint(&mut self, unknowns: bool) -> TransientCheckpoint<D::Mark, A::Mark> {
        let discrete = if unknowns { Some(self.discrete.mark()) } else { None };
        TransientCheckpoint { discrete, analog: self.analog.mark(), sink: self.delivery.mark() }
    }

    /// Restores both sides and buffered observations to a checkpoint.
    /// A checkpoint without a discrete mark (a step with no analog unknown) cannot be restored: that is a defect of the
    /// caller, answered by the solver's error and not by a silent no-op.
    fn restore(&mut self, c: &TransientCheckpoint<D::Mark, A::Mark>) -> Result<()> {
        let Some(discrete) = &c.discrete else {
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                "a step with no analog unknown took no discrete mark, so it cannot be restored: the protocol retook a digital-only step",
            ));
        };
        self.discrete.restore(discrete);
        self.analog.restore(&c.analog);
        self.delivery.restore(c.sink);
        Ok(())
    }

    /// Ends a checkpoint: the discrete side's journal closes, and the analog side may write over its snapshot.
    fn release(&mut self, c: TransientCheckpoint<D::Mark, A::Mark>) {
        if let Some(discrete) = c.discrete {
            self.discrete.release(discrete);
        }
        self.analog.release(c.analog);
    }

    /// Continues from a state both sides were put back to (a transient
    /// re-entered at a captured step, the PSS shooting seam): the last
    /// accepted time is `now`, the discrete side has started, and `samples`
    /// are the continuous values its reactions read there. No operating point
    /// runs; `transient` steps forward from `now`, on from the tick `now` floors
    /// to, as a stop does.
    pub fn resume(&mut self, now: f64, samples: Vec<f64>) {
        let tick = self.floor_tick(now);
        self.resume_at_tick(now, tick, samples);
    }

    /// `resume`, with the tick the discrete side ran its last instant at (its
    /// checkpoint's own): a time off the grid lies within a tick of it, on
    /// either side, so no rounding of `now` recovers it.
    pub fn resume_at_tick(&mut self, now: f64, tick: Tick, samples: Vec<f64>) {
        self.now = now;
        self.now_tick = tick;
        self.epoch = 0;
        self.started = true;
        self.finished = None;
        self.settle_delivered = false;
        self.held_settle = None;
        self.samples = samples;
    }

    /// Puts the protocol's clock at `now` before the operating point of a run that starts there:
    /// the operating point's instant is `(tick(now), 0)`.
    pub fn begin_at(&mut self, now: f64) {
        self.now = now;
        self.now_tick = self.tick(now);
        self.epoch = 0;
    }

    /// Buffers what the discrete side observed.
    pub(super) fn collect(&mut self, analysis: SideAnalysisKind) {
        let discrete = &mut self.discrete;
        self.delivery.collect(analysis, |out| discrete.drain(out));
    }

    /// Runs a transient from the last accepted time (after `operating_point`)
    /// to `stop`.
    pub fn transient(&mut self, stop: f64) -> Result<Ended> {
        if let Some(t) = self.finished {
            return Ok(Ended::Finish(t));
        }
        self.deliver_held_settle()?;
        self.in_transient = true;
        let ended = self.stop_tick(stop).and_then(|stop_tick| {
            self.jump = JumpRetake::new(self.settle_delivered);
            self.delivery.end_at(self.time(stop_tick), stop);
            self.transient_loop(stop_tick)
        });
        self.drop_settle_commits_at_stop();
        self.delivery.flush_all();
        self.in_transient = false;
        ended
    }

    /// Finishes the step whose instant is suspended, or the last instant when the host acted in it, then advances accepted
    /// steps until `stop_tick`, a finishing instant or, in a run a host pauses, what it waits for.
    fn transient_loop(&mut self, stop_tick: Tick) -> Result<Ended> {
        let target = self.host.as_ref().map_or(stop_tick, |host| host.target(stop_tick));
        if let Some(progress) = self.step.take()
            && let Some(ended) = self.end_step(progress)?
        {
            return Ok(ended);
        }
        if let Some(progress) = self.reopened_step(stop_tick)
            && let Some(ended) = self.end_step(progress)?
        {
            return Ok(ended);
        }
        let mut forced: Option<Tick> = None;
        let mut rejections = 0u32;
        while self.now_tick < target {
            self.rebase_epoch(stop_tick);
            let unknowns = self.analog.has_unknowns();
            let c = self.checkpoint(unknowns);
            let now_tick = self.now_tick;
            let retaken = forced.is_some();
            let PlannedStep { tick: tick_c, settle, final_mark, bound, advance: advanced, exact } = self.plan_step(forced.take(), target, stop_tick, unknowns)?;
            let t_c = self.step_time(tick_c);
            self.collect(SideAnalysisKind::Transient);

            // Steps 3 and 4: one analog attempt to t_c.
            let mut closed = ClosedCrossings::default();
            let accepted = if unknowns {
                if let Some(start) = &c.discrete {
                    closed = self.discrete.closed_crossings(start, tick_c);
                }
                self.analog.close_crossings(&closed.over_the_step);
                let landing = !matches!(advanced, AdvanceOutcome::Reached) || self.settle_delivered || exact;
                match self.attempt_step(tick_c, t_c, landing, now_tick)? {
                    StepAttempt::Retake(target) => {
                        self.drop_attempt(c, target, &mut rejections, t_c)?;
                        forced = target;
                        continue;
                    }
                    StepAttempt::Accepted(accepted) => {
                        rejections = 0;
                        accepted
                    }
                }
            } else {
                let due = self.due_motion(tick_c);
                self.differentiate(TangentSolve::Step, due).map_err(|e| Self::at(t_c, e))?;
                AcceptedSolution::default()
            };
            self.samples = accepted.samples;
            // a step retaken to a crossing whose guard turned out false there ends at no time point (docs/spec §13 rule 5)
            let silent = retaken
                && matches!(advanced, AdvanceOutcome::Reached)
                && !accepted.fired.is_empty()
                && accepted.fired.iter().all(|net| closed.at_the_end.contains(net));
            let settle = settle && !silent;
            // what the host waits for that arrives with the step: a time point, whatever the instant is a landing for
            let mut arrival = accepted.host_crossings;
            arrival.extend(self.host.iter().flat_map(|host| host.times_at(tick_c)));
            let step = StepInstant { tick: tick_c, time: t_c, settle: settle || !arrival.is_empty(), unknowns, stop_tick };
            let mut progress = StepInProgress::new(step, Some(Self::step_end(advanced, retaken, bound)), c);
            progress.final_mark = final_mark;
            progress.crossings = accepted.fired;
            progress.arrival = arrival;
            self.open_instant(&mut progress);
            if let Some(ended) = self.end_step(progress)? {
                return Ok(ended);
            }
        }
        Ok(if target < stop_tick { Ended::Paused(self.paused_at(PauseReason::Stop)) } else { Ended::StopTime })
    }

    /// Runs what is left of the instant of `progress`: how the run ended or paused there, `None` when it goes on.
    fn end_step(&mut self, progress: StepInProgress<D::Mark, A::Mark>) -> Result<Option<Ended>> {
        let time = progress.step.time;
        if let Some(paused) = self.finish_step(progress)? {
            return Ok(Some(Ended::Paused(paused)));
        }
        if let Some(finished) = self.finished {
            return Ok(Some(Ended::Finish(finished)));
        }
        self.refuse_cancelled(time)
    }
}

impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// What the host's cancel flag does when it is set, after the step accepted at `time`: a run a host pauses pauses
    /// there and can go on, any other ends with `AnalogError::Cancelled`.
    fn refuse_cancelled(&self, time: f64) -> Result<Option<Ended>> {
        match &self.cancel {
            Some(flags) if flags.is_set() => match self.host {
                Some(_) => Ok(Some(Ended::Paused(self.paused_at(PauseReason::Cancelled)))),
                None => Err(AnalogError::Cancelled { time }),
            },
            _ => Ok(None),
        }
    }

    /// A pause between two steps, where the run is.
    fn paused_at(&self, reason: PauseReason) -> PausedAt {
        PausedAt { time: self.now, tick: self.now_tick, microstep: self.discrete.last_microstep(), reason }
    }

    /// The tick the run ends on: the tick nearest the stop, by rule T2 of §15, as every time the host gives is
    /// scheduled. Every step ends on the tick grid, so the instant run at a step's end is that tick's own.
    fn stop_tick(&self, stop: f64) -> Result<Tick> {
        let stop_tick = self.tick(stop);
        if stop > self.now && stop_tick <= self.now_tick {
            // Every step ends on a later tick, past this stop: a run that took
            // no step would end short of it with no error.
            let [stop, now] = Seconds::apart(stop, self.now);
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                format!(
                    "the stop {stop} lies after t = {now} but inside its tick {}: no step reaches it",
                    self.now_tick
                ),
            ));
        }
        Ok(stop_tick)
    }

    /// `error` of the step to `time`: a run error carries its own code and time, so it is stamped, never wrapped.
    fn at(time: f64, error: AnalogError) -> AnalogError {
        match error {
            AnalogError::Run(_) => error.with_time(time),
            other => AnalogError::wrap(SolverDomain::Transient, format!("at t = {}", Seconds(time)), other),
        }
    }

    /// Steps 1 and 2 of a step from the accepted time: the tick `t_c` aims at (the retake's `forced` tick, else the analog
    /// proposal clamped to the grid, else the stop) and the discrete instants before it, which stop before a landing and
    /// shorten the step to its tick. A landing that does not advance is the solver's error. No step passes `target`, the
    /// tick a host pauses the run at, or `stop_tick`, the end of the run.
    fn plan_step(&mut self, forced: Option<Tick>, target: Tick, stop_tick: Tick, unknowns: bool) -> Result<PlannedStep> {
        let now_tick = self.now_tick;
        // the variables of the host alone bound no step, unless one moves with the time
        let bounded = unknowns && self.analog.bounds_steps();
        let mut bound = ProposalBound::Stop;
        let mut raised = false;
        let mut tick_c = match forced {
            Some(t) => t,
            None if bounded => {
                let pause = (target < stop_tick).then_some(target);
                let next_due = self.discrete.next_due().into_iter().chain(pause).min().map(|tick| self.offset(tick));
                let proposed = self.analog.propose(self.now_offset(), self.offset(stop_tick), next_due);
                bound = self.analog.proposal_bound();
                let least = (now_tick + 1).min(target);
                let floor = self.floor_offset(proposed);
                raised = floor < least;
                if target < stop_tick && floor >= target {
                    bound = ProposalBound::Stop;
                }
                floor.clamp(least, target)
            }
            None => target,
        };
        // Step 2: the discrete instants before t_c, stopping before a landing.
        let (mut settle, mut final_mark) = (true, false);
        self.delivery.stream_instants((!bounded).then_some(self.options.seconds_per_tick));
        // a step the analog side does not bound may hold the whole run, so the look-ahead reads the cancel; a cancel shortens no other step
        let heeds = !bounded && self.cancel.is_some();
        if heeds {
            self.discrete.heed_cancel(self.cancel.clone());
        }
        // a failure is of the instant that was running, not of the end of the step
        let advanced = self.discrete.advance(tick_c, &mut self.delivery).map_err(|e| Self::at(self.time(self.discrete.failed_instant().unwrap_or(tick_c)), e));
        if heeds {
            self.discrete.heed_cancel(None);
        }
        let advanced = advanced?;
        self.delivery.stream_instants(None);
        match advanced {
            // a step made for the variables the host reads alone ends at no time point of the design
            AdvanceOutcome::Reached => settle = tick_c == target || !self.analog.only_observes(),
            AdvanceOutcome::Landing { tick, cause } => {
                tick_c = tick;
                settle = cause.is_time_point();
            }
            AdvanceOutcome::Final(tick) => {
                tick_c = tick;
                final_mark = true;
            }
        }
        if tick_c <= now_tick {
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                format!("a landing at tick {tick_c} does not advance from tick {now_tick} ({})", Seconds(self.now)),
            ));
        }
        let exact = raised || (target < stop_tick && tick_c == target) || self.discrete.next_due() == Some(tick_c);
        Ok(PlannedStep { tick: tick_c, settle, final_mark, bound, advance: advanced, exact })
    }

    /// The failure of a step retaken `rejections` times in a row from the accepted time, last toward `t_c`.
    fn refuse_rejections(&self, rejections: u32, t_c: f64, last: LastRejection) -> Result<()> {
        if rejections >= self.options.max_rejections {
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                format!(
                    "{rejections} consecutive rejected attempts from t = {} (last toward {}): {}",
                    Seconds(self.now),
                    Seconds(t_c),
                    last.sentence()
                ),
            ));
        }
        Ok(())
    }

    /// Steps 3 to 5 up to the accept: one analog attempt to `tick_c` (`t_c` seconds, a `landing` when it is a scheduled
    /// instant) after the traces it drew are kept. A rejected attempt, or a crossing that landed earlier inside the step
    /// (a tick at least one shorter), is a retake; a converged one is accepted and its crossings fired at `(t_c, 0)`.
    fn attempt_step(&mut self, tick_c: Tick, t_c: f64, landing: bool, now_tick: Tick) -> Result<StepAttempt> {
        self.observe_variables().map_err(|e| Self::at(t_c, e))?;
        if let Some(budget) = self.analog.exhausted_budget() {
            return Err(Self::at(t_c, budget.refusal(&self.statistics.since(&self.stretch_statistics))));
        }
        let attempt = self.analog.attempt(self.offset(tick_c), landing).map_err(|e| Self::at(t_c, e))?;
        let analog = &mut self.analog;
        self.delivery.keep_traces(SideAnalysisKind::Transient, |out| analog.drain_traces(out));
        // A retry: `Some(tick)` to attempt again (`None`: propose again).
        let retry = match attempt {
            AttemptOutcome::Converged => None,
            AttemptOutcome::Rejected => Some(None),
            AttemptOutcome::LandedEarlier(t) => {
                let nearest = self.nearest_offset(t);
                let shortest = now_tick + 1;
                if t >= self.offset(tick_c) || tick_c - 1 < shortest {
                    // The crossing lies at or past the step's end, or the step is
                    // too short for a shorter one to fit in it: the step is taken at
                    // its end and the analog side reports the crossing in
                    // `Accepted::fired`.
                    None
                } else {
                    // The nearest tick inside the step, at least one tick shorter.
                    Some(Some(nearest.clamp(shortest, tick_c - 1)))
                }
            }
        };
        if let Some(target) = retry {
            return Ok(StepAttempt::Retake(target));
        }
        // Step 5: accept, fire the crossings at (t_c, 0).
        let accepted = self.analog.accept().map_err(|e| Self::at(t_c, e))?;
        self.keep_analog_warnings(SideAnalysisKind::Transient);
        self.settle_delivered = false;
        let due = self.due_motion(tick_c);
        self.differentiate(TangentSolve::Step, due).map_err(|e| Self::at(t_c, e))?;
        for net in &accepted.fired {
            self.discrete.fire(*net, tick_c).map_err(|e| Self::at(t_c, e))?;
        }
        Ok(StepAttempt::Accepted(accepted))
    }

    /// Brings the values only a variable of the host reads up to date on the analog side, before it solves. Whether one changed.
    pub(super) fn observe_variables(&mut self) -> Result<bool> {
        let changes = self.discrete.take_observed()?;
        if changes.is_empty() {
            return Ok(false);
        }
        self.analog.observe(&changes);
        Ok(true)
    }

    /// How the accepted step ended: on the landing the discrete side found, on the crossing it was
    /// retaken to, or where the analog side's proposal ended (`bound` says what cut it). A step
    /// that ends on the instant that finishes the analysis ends at the stop.
    fn step_end(advanced: AdvanceOutcome, retaken: bool, bound: ProposalBound) -> StepEnd {
        match advanced {
            AdvanceOutcome::Landing { cause, .. } => StepEnd::Landing(cause),
            AdvanceOutcome::Final(_) => StepEnd::Stop,
            AdvanceOutcome::Reached if retaken => StepEnd::Crossing,
            AdvanceOutcome::Reached => match bound {
                ProposalBound::Controller => StepEnd::Proposal,
                ProposalBound::MaxStep => StepEnd::MaxStep,
                ProposalBound::Cap => StepEnd::Cap,
                ProposalBound::Stop => StepEnd::Stop,
            },
        }
    }

    /// §15 S1: the accepted instant `tick` lands the settle commits the last time point held, due
    /// at its microstep 0. Only an instant that is a time point (`settle`) lands them: a forced
    /// landing that is not one runs on the old value (S4; ABI §8.5, Annex D), as does every instant the
    /// step skipped.
    fn land_settle_commits(&mut self, tick: Tick, time_point: bool) {
        if time_point {
            self.discrete.land_settle_commits(tick);
        }
    }

    /// §15 S2 and S3: the settle commits the instant held reach the analog side now, so the solve
    /// that arrives at the next time point reads them and lands on it (`settle_delivered`). That step
    /// reads a jump and the integrator restarts from them, unless they continue the motion of the time
    /// points before and the instant changed nothing else `analog` reads.
    pub(super) fn deliver_settle_boundary(&mut self, unknowns: bool, outcome: &InstantOutcome) -> Result<()> {
        if unknowns && !outcome.settle_boundary.is_empty() {
            let restart = if !outcome.boundary.is_empty() {
                Restart::Integrator
            } else if outcome.settle_jumps() {
                Restart::IntegratorSettled
            } else {
                Restart::None
            };
            self.deliver(&outcome.settle_boundary, restart)?;
            self.settle_delivered = true;
        }
        Ok(())
    }

    /// §15 S6: a settle commit made at the stop time is dropped, and no step follows to read it.
    fn drop_settle_commits_at_stop(&mut self) {
        self.end_sweep();
    }
}
