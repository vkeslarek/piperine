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
mod operating_point;
mod retake;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use host::Waiter;
use retake::JumpRetake;
use super::sides::{
    EventNetId, AcceptedSolution, AdvanceOutcome, AnalogSide, SideAnalysisKind, AttemptOutcome, DigitalSide, SideHorizon, InstantMode, SideOrigin, InstantOutcome, ProposalBound, Restart, Tick,
};
use super::statistics::{InstantCause, StepEnd, StepStatistics};
use super::sink::{SinkDelivery, Sink};
use super::step::{StepObserver, StepView};

/// How the protocol maps time and bounds its loops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProtocolOptions {
    /// The session resolution: seconds per tick.
    pub seconds_per_tick: f64,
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
        ProtocolOptions { seconds_per_tick, max_rounds: 20, max_rejections: Self::MAX_REJECTIONS }
    }

    /// The last tick not after `t` seconds: the tick an analysis that stops at `t` settles last. A time a few ulps short
    /// of a tick (a sum of controller steps) is that tick: the slack is relative, as the error of the sum is, and stays
    /// under half a tick, so a step never ends a tick or more past the proposal (nor past the `CAP` bound the proposal
    /// honors).
    pub fn floor_tick(&self, t: f64) -> Tick {
        let ticks = t / self.seconds_per_tick;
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
    /// Host waiters by event net (ABI Annex D).
    pub(super) waiters: Vec<(EventNetId, Waiter)>,
    /// The host's observer of accepted steps.
    pub(super) observer: Option<Box<dyn StepObserver + 's>>,
    /// The host's flag that ends a transient after an accepted step.
    cancel: Option<Arc<AtomicBool>>,
    /// A settle commit was delivered to the analog side: the step that arrives at the next time
    /// point reads a jump (is sized and tested by §15.2 rule 6), until one is accepted (§15 S3).
    pub(super) settle_delivered: bool,
    /// How the accepted steps ended.
    pub(super) statistics: StepStatistics,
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
        Protocol {
            discrete,
            analog,
            options,
            now: 0.0,
            now_tick: 0,
            epoch: 0,
            in_transient: false,
            delivery: SinkDelivery::default(),
            finished: None,
            started: false,
            samples: Vec::new(),
            waiters: Vec::new(),
            observer: None,
            cancel: None,
            settle_delivered: false,
            statistics: StepStatistics::default(),
        }
    }

    /// Hands every accepted step of a transient to `observer`, after the sink has the
    /// observations up to its time.
    pub fn with_step_observer(mut self, observer: Box<dyn StepObserver + 's>) -> Protocol<'s, D, A> {
        self.observer = Some(observer);
        self
    }

    /// Hands the observer the sides as they stand at `time`: after each flush, and for the start
    /// of a transient (called by its driver).
    pub(crate) fn observe_step(&mut self, time: f64) {
        StepView::observe(&mut self.observer, time, &self.discrete, &self.analog);
    }

    /// Ends a transient with `AnalogError::Cancelled` after the first accepted step at which `flag` is set.
    pub fn with_cancel(mut self, flag: Arc<AtomicBool>) -> Protocol<'s, D, A> {
        self.cancel = Some(flag);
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
        (t / self.options.seconds_per_tick).round() as Tick
    }

    /// The last tick not after `t` (a step never ends past what was proposed): `ProtocolOptions::floor_tick`.
    fn floor_tick(&self, t: f64) -> Tick {
        self.options.floor_tick(t)
    }

    /// Converts a protocol tick to seconds from the start of the run.
    pub(super) fn time(&self, tick: Tick) -> f64 {
        tick as f64 * self.options.seconds_per_tick
    }

    /// The most ticks an `f64` count of seconds holds exactly: past it neighbouring ticks are closer
    /// than the spacing of the numbers (2^52 ticks, about 4.5 s at the default 1 fs). A run at or
    /// past it hands the analog side times since its [`epoch`](Self::epoch) instead.
    const EXACT_TICKS: Tick = 1 << 52;

    /// `tick` as seconds since the epoch: what the analog side is told of an instant. With the
    /// epoch at 0 it is `time(tick)`, bit for bit.
    pub(super) fn offset(&self, tick: Tick) -> f64 {
        (tick - self.epoch) as f64 * self.options.seconds_per_tick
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
        let spt = self.options.seconds_per_tick;
        let moved = (self.now_tick - self.epoch) as f64 * spt;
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

    /// Ends a checkpoint: the discrete side's journal closes (the analog side's snapshot is dropped).
    fn release(&mut self, c: TransientCheckpoint<D::Mark, A::Mark>) {
        if let Some(discrete) = c.discrete {
            self.discrete.release(discrete);
        }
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
        self.in_transient = true;
        let ended = self.transient_loop(stop);
        self.drop_settle_commits_at_stop();
        self.delivery.flush_all();
        self.in_transient = false;
        ended
    }

    /// Advances accepted steps until the stop or a finishing instant.
    fn transient_loop(&mut self, stop: f64) -> Result<Ended> {
        let stop_tick = self.stop_tick(stop)?;
        let mut forced: Option<Tick> = None;
        let mut rejections = 0u32;
        let mut jump = JumpRetake::new(self.settle_delivered);
        while self.now_tick < stop_tick {
            self.rebase_epoch(stop_tick);
            let unknowns = self.analog.has_unknowns();
            let c = self.checkpoint(unknowns);
            let now_tick = self.now_tick;
            let retaken = forced.is_some();
            let PlannedStep { tick: tick_c, settle, final_mark, bound, advance: advanced, exact } = self.plan_step(forced.take(), stop_tick, unknowns)?;
            let t_c = self.step_time(tick_c);
            self.collect(SideAnalysisKind::Transient);

            // Steps 3 and 4: one analog attempt to t_c.
            let mut crossings = Vec::new();
            let samples = if unknowns {
                let landing = !matches!(advanced, AdvanceOutcome::Reached) || self.settle_delivered || exact;
                match self.attempt_step(tick_c, t_c, landing, now_tick)? {
                    StepAttempt::Retake(target) => {
                        self.restore(&c)?;
                        self.release(c);
                        rejections += 1;
                        if target.is_some() {
                            self.statistics.record_retake();
                        }
                        self.refuse_rejections(rejections, t_c)?;
                        forced = target;
                        continue;
                    }
                    StepAttempt::Accepted(accepted) => {
                        rejections = 0;
                        crossings = accepted.fired;
                        accepted.samples
                    }
                }
            } else {
                Vec::new()
            };
            self.samples.clone_from(&samples);
            let step = StepInstant { tick: tick_c, time: t_c, settle, unknowns, stop_tick };
            let outcome = self.run_step_instant(&step, &samples, crossings, &mut jump, &c.analog)?;
            self.deliver_outcome(&outcome, unknowns, &mut jump);
            // Step 6.
            self.statistics.record_end(Self::step_end(advanced, retaken, bound));
            self.collect(SideAnalysisKind::Transient);
            self.delivery.flush(t_c);
            self.observe_step(t_c);
            self.now = t_c;
            self.now_tick = tick_c;
            self.release(c);
            if final_mark || outcome.finish {
                self.finished = Some(t_c);
                return Ok(Ended::Finish(t_c));
            }
            self.refuse_cancelled(t_c)?;
        }
        Ok(Ended::StopTime)
    }
}

impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// `AnalogError::Cancelled` when the host's flag is set, after the step accepted at `time`.
    fn refuse_cancelled(&self, time: f64) -> Result<()> {
        match &self.cancel {
            Some(flag) if flag.load(Ordering::Relaxed) => Err(AnalogError::Cancelled { time }),
            _ => Ok(()),
        }
    }

    /// The tick the run ends on: the tick nearest the stop, by rule T2 of §15, as every time the host gives is
    /// scheduled. Every step ends on the tick grid, so the instant run at a step's end is that tick's own.
    fn stop_tick(&self, stop: f64) -> Result<Tick> {
        let stop_tick = self.tick(stop);
        if stop > self.now && stop_tick <= self.now_tick {
            // Every step ends on a later tick, past this stop: a run that took
            // no step would end short of it with no error.
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                format!(
                    "the stop {stop:e} s lies after t = {:e} s but inside its tick {}: no step reaches it",
                    self.now, self.now_tick
                ),
            ));
        }
        Ok(stop_tick)
    }

    /// `error` of the step to `time`: a run error carries its own code and time, so it is stamped, never wrapped.
    fn at(time: f64, error: AnalogError) -> AnalogError {
        match error {
            AnalogError::Run(_) => error.with_time(time),
            other => AnalogError::wrap(SolverDomain::Transient, format!("at t = {time:e} s"), other),
        }
    }

    /// Steps 1 and 2 of a step from the accepted time: the tick `t_c` aims at (the retake's `forced` tick, else the analog
    /// proposal clamped to the grid, else the stop) and the discrete instants before it, which stop before a landing and
    /// shorten the step to its tick. A landing that does not advance is the solver's error.
    fn plan_step(&mut self, forced: Option<Tick>, stop_tick: Tick, unknowns: bool) -> Result<PlannedStep> {
        let now_tick = self.now_tick;
        let mut bound = ProposalBound::Stop;
        let mut raised = false;
        let mut tick_c = match forced {
            Some(t) => t,
            None if unknowns => {
                let next_due = self.discrete.next_due().map(|tick| self.offset(tick));
                let proposed = self.analog.propose(self.now_offset(), self.offset(stop_tick), next_due);
                bound = self.analog.proposal_bound();
                let least = (now_tick + 1).min(stop_tick);
                raised = self.floor_offset(proposed) < least;
                self.floor_offset(proposed).clamp(least, stop_tick)
            }
            None => stop_tick,
        };
        // Step 2: the discrete instants before t_c, stopping before a landing.
        let (mut settle, mut final_mark) = (true, false);
        self.delivery.stream_instants((!unknowns).then_some(self.options.seconds_per_tick));
        let advanced = self.discrete.advance(tick_c, &mut self.delivery).map_err(|e| Self::at(self.time(tick_c), e))?;
        self.delivery.stream_instants(None);
        match advanced {
            AdvanceOutcome::Reached => {}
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
                format!("a landing at tick {tick_c} does not advance from tick {now_tick} ({:e} s)", self.now),
            ));
        }
        let exact = raised || self.discrete.next_due() == Some(tick_c);
        Ok(PlannedStep { tick: tick_c, settle, final_mark, bound, advance: advanced, exact })
    }

    /// The failure of a step retaken `rejections` times in a row from the accepted time, last toward `t_c`.
    fn refuse_rejections(&self, rejections: u32, t_c: f64) -> Result<()> {
        if rejections >= self.options.max_rejections {
            return Err(AnalogError::simple(
                SolverDomain::Transient,
                format!(
                    "{rejections} consecutive rejected attempts from t = {:e} s (last toward {t_c:e} s): \
                     the step does not converge",
                    self.now
                ),
            ));
        }
        Ok(())
    }

    /// What the instant changed reaches the analog side: the jump the retake read is recorded, the boundary nets are
    /// delivered with the restart the next step starts from, and the settle commits follow.
    fn deliver_outcome(&mut self, outcome: &InstantOutcome, unknowns: bool, jump: &mut JumpRetake) {
        if unknowns {
            jump.delivered(&outcome.boundary, &outcome.settle_boundary);
        }
        if unknowns && !outcome.boundary.is_empty() {
            let restart = if outcome.host_param_write { Restart::IntegratorSmall } else { Restart::Integrator };
            self.analog.deliver(&outcome.boundary, restart);
        }
        self.deliver_settle_boundary(unknowns, outcome);
    }

    /// Steps 3 to 5 up to the accept: one analog attempt to `tick_c` (`t_c` seconds, a `landing` when it is a scheduled
    /// instant) after the traces it drew are kept. A rejected attempt, or a crossing that landed earlier inside the step
    /// (a tick at least one shorter), is a retake; a converged one is accepted and its crossings fired at `(t_c, 0)`.
    fn attempt_step(&mut self, tick_c: Tick, t_c: f64, landing: bool, now_tick: Tick) -> Result<StepAttempt> {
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
        self.settle_delivered = false;
        for net in &accepted.fired {
            self.discrete.fire(*net, tick_c).map_err(|e| Self::at(t_c, e))?;
        }
        Ok(StepAttempt::Accepted(accepted))
    }

    /// Step 5 after the accept: runs the instant of `step` on `samples`, then the retake the jump or a value passed
    /// through calls for (from the analog mark `analog_mark`) and the settle phase that follows it.
    fn run_step_instant(
        &mut self,
        step: &StepInstant,
        samples: &[f64],
        crossings: Vec<EventNetId>,
        jump: &mut JumpRetake,
        analog_mark: &A::Mark,
    ) -> Result<InstantOutcome> {
        let StepInstant { tick: tick_c, time: t_c, settle, unknowns, stop_tick } = *step;
        let mode = InstantMode { is_static: false, settle };
        let crossing = if unknowns { tick_c } else { stop_tick };
        let limit = SideHorizon { stop: stop_tick, crossing };
        self.land_settle_commits(tick_c, settle);
        // A step that may be retaken settles once, after its last round (§15 step 4): its
        // instant runs without the settle phase, and the phase follows the retakes.
        let deferred = unknowns && settle && jump.possible(&crossings);
        let rounds = InstantMode { settle: settle && !deferred, ..mode };
        let mut outcome = if crossings.is_empty() && self.discrete.is_idle_at(tick_c) {
            self.discrete.pass_instant(tick_c);
            InstantOutcome::default()
        } else {
            self.statistics.record_instant(if crossings.is_empty() { InstantCause::Scheduled } else { InstantCause::Crossing });
            self.run_whole_instant(tick_c, samples, limit, rounds).map_err(|e| Self::at(t_c, e))?
        };
        // a value passed through within the instant left the settle phase to follow its retake
        let passed = !outcome.passing.is_empty();
        if unknowns && (passed || jump.wanted(&crossings, &outcome)) {
            let continued = InstantMode { settle: false, ..mode };
            outcome = self
                .read_instant(analog_mark, tick_c, crossings, outcome, jump.reads_jump(), limit, continued)
                .map_err(|e| Self::at(t_c, e))?;
        }
        if deferred || (passed && rounds.settle) {
            // the settle phase follows the instant's last microstep: its records are stamped `(t, last)`
            self.discrete.reopen(tick_c, false);
            let samples = self.samples.clone();
            let settled = self.run_whole_instant(tick_c, &samples, limit, mode).map_err(|e| Self::at(t_c, e))?;
            outcome.absorb_settle(settled);
        }
        Ok(outcome)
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
    /// that arrives at the next time point reads them; the integrator restarts from them, and that
    /// arriving step reads a jump (`settle_delivered`).
    pub(super) fn deliver_settle_boundary(&mut self, unknowns: bool, outcome: &InstantOutcome) {
        if unknowns && !outcome.settle_boundary.is_empty() {
            self.analog.deliver(&outcome.settle_boundary, Restart::Integrator);
            self.settle_delivered = true;
        }
    }

    /// §15 S6: a settle commit made at the stop time is dropped, and no step follows to read it.
    fn drop_settle_commits_at_stop(&mut self) {
        self.end_sweep();
    }
}
