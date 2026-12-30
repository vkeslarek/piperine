//! What the analog side reads at a time point `t` after the step that arrived there (docs/spec
//! §15.2 rule 4), round by round, in one loop:
//!
//! - a crossing made by a jump fires after the step that read the jump, and when its reactions
//!   change what `analog` reads, that step is taken again to `t` with the change (a **retake**);
//! - a value `analog` reads that passes within the instant (held at the end of one microstep and
//!   lost at a later one, as a pulse is) is read by a **zero-width solve** at `t`: a backward-Euler
//!   step of width ε = 1e-6 tick, so every `ddt` state moves by at most ε times its derivative,
//!   far below any tolerance, and no integrand gains area a tolerance sees; a read that forces a state (an
//!   `idt` whose `reset` pulses, the seat of `idtmod`'s wrap) takes effect there. After a
//!   zero-width solve, a change the next round makes is read by another one, so the earlier
//!   reading is never undone.
//!
//! One solution per time point: each solution replaces the one before it at `t`, the reactions that
//! ran are not run again, and a crossing only the new solution makes fires at the next microstep of
//! the instant (its numbering goes on) and may read again, up to the round bound (`E0504`).

use piperine_analog_solver::error::{AnalogError, Result, RunCode, Seconds, SolverDomain};

use super::super::gradient::TangentSolve;
use super::super::sides::{EventNetId, AcceptedSolution, AnalogSide, SideAnalysisKind, AttemptOutcome, DeliveredChange, DigitalSide, HostStop, SideHorizon, InstantMode, InstantOutcome, Restart, Tick};
use super::super::statistics::ZeroWidthCause;
use super::Protocol;
use super::instant_stage::ReadingStage;

/// Whether the step being taken reads a jump: the previous instant of the transient delivered a
/// change the analog side reads. It is the owner's whole memory between two steps.
#[derive(Clone, Copy, Debug)]
pub(super) struct JumpRetake {
    reads_jump: bool,
}

impl JumpRetake {
    /// A transient's start: its first step reads a jump when the operating point it follows holds
    /// a settle commit (`settle_pending`: that step reads a jump, §15 S3), and none otherwise.
    pub(super) fn new(settle_pending: bool) -> JumpRetake {
        JumpRetake { reads_jump: settle_pending }
    }

    /// Records what the instant just run delivered: the next step reads a jump when the instant
    /// changed something `analog` reads, or its settle phase holds a commit the next solve reads
    /// that continues no motion (§15 S2 and S3: a change due before that solve).
    pub(super) fn delivered(&mut self, outcome: &InstantOutcome) {
        self.reads_jump = !outcome.boundary.is_empty() || outcome.settle_jumps();
    }

    /// Whether the step just accepted read a jump.
    pub(super) fn reads_jump(&self) -> bool {
        self.reads_jump
    }

    /// Whether the instant after the accepted step that made the crossings `fired` may have to
    /// retake it: the step read a jump and a crossing of its own fired. The owner then defers the
    /// settle phase of the instant until the retakes are over.
    pub(super) fn possible(&self, fired: &[EventNetId]) -> bool {
        self.reads_jump && !fired.is_empty()
    }

    /// Whether the instant after the accepted step `fired` crossings must retake that step: it
    /// read a jump, a crossing of its own fired, and the instant changed what `analog` reads.
    pub(super) fn wanted(&self, fired: &[EventNetId], outcome: &InstantOutcome) -> bool {
        self.possible(fired) && !outcome.boundary.is_empty()
    }
}

/// What one round reads at `t`.
enum RetakeReading {
    /// The step to `t` read a jump, a crossing of its own fired and the instant changed what
    /// `analog` reads: the step is retaken to `t` with every change read so far.
    Retake,
    /// Values passed through, or a change made after a zero-width solve: read by a zero-width
    /// solve at `t`, for this cause.
    ZeroWidth(Vec<DeliveredChange>, ZeroWidthCause),
}

/// What one round of the instant changed, passed through and fired.
pub(super) struct Round {
    /// The changes of what `analog` reads, not read yet.
    boundary: Vec<DeliveredChange>,
    /// The values passed through (`InstantOutcome::passing`).
    passing: Vec<DeliveredChange>,
    /// The crossings the solve before the round made.
    made: Vec<EventNetId>,
}

impl Round {
    /// The first round of an instant whose rounds came to `whole`, after a step whose solution `fired` crossings: what
    /// it changed and passed through is taken out of `whole`.
    pub(super) fn first(whole: &mut InstantOutcome, fired: &[EventNetId]) -> Round {
        Round { boundary: std::mem::take(&mut whole.boundary), passing: std::mem::take(&mut whole.passing), made: fired.to_vec() }
    }
}

/// The readings of one instant so far.
pub(super) struct Readings {
    /// The crossing nets fired in the instant, those of the step's own solution first.
    fired: Vec<EventNetId>,
    /// The last solution at `t` read a jump.
    reads_jump: bool,
    /// A zero-width solve replaced the solution at `t`.
    zero_width: bool,
    /// The changes the retaken step reads.
    retaken: Vec<DeliveredChange>,
    /// Every change of the instant, in order: what the first step after `t` reads after a
    /// zero-width solve, which leaves the analog copy at the values passed through.
    changed: Vec<DeliveredChange>,
    /// The solves made at `t` after the first.
    rounds: u32,
    /// The crossings the host waits for that those solves made.
    host_crossings: Vec<u32>,
}

impl Readings {
    /// The readings of an instant whose step read a jump or not (`reads_jump`) and whose first round is `first`.
    pub(super) fn new(reads_jump: bool, first: &Round) -> Readings {
        Readings { fired: first.made.clone(), reads_jump, zero_width: false, retaken: Vec::new(), changed: first.boundary.clone(), rounds: 0, host_crossings: Vec::new() }
    }

    /// What `round` asks to be read at `t`, if anything: what it passed through, else rule 4's
    /// jump case (the last solution read a jump, made a crossing, and the round changed what
    /// `analog` reads), by a retake until a zero-width solve was made and by a zero-width solve after.
    fn next(&self, round: &mut Round) -> Option<RetakeReading> {
        if !round.passing.is_empty() {
            return Some(RetakeReading::ZeroWidth(std::mem::take(&mut round.passing), ZeroWidthCause::PassedValue));
        }
        if !self.reads_jump || round.made.is_empty() || round.boundary.is_empty() {
            return None;
        }
        Some(if self.zero_width { RetakeReading::ZeroWidth(round.boundary.clone(), ZeroWidthCause::CrossingChange) } else { RetakeReading::Retake })
    }

    /// The crossing nets fired in the instant so far.
    pub(super) fn fired(&self) -> &[EventNetId] {
        &self.fired
    }

    /// Takes the crossings the host waits for that the solves so far made.
    pub(super) fn take_host_crossings(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.host_crossings)
    }

    /// What the first step after `t` reads, the last round left `unread`: every change of the
    /// instant after a zero-width solve, else what no retake read.
    fn left(&mut self, unread: Vec<DeliveredChange>) -> Vec<DeliveredChange> {
        if self.zero_width { std::mem::take(&mut self.changed) } else { unread }
    }
}

impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// Reads at `tick` what the instant run after the accepted step changed or passed through,
    /// round by round (rule 4), from where `stage` stands. `mark` is the analog checkpoint of the step, `whole` the
    /// outcome of the instant so far. Each continued instant runs without its settle phase (the caller runs it
    /// after). When it is over (`None`), `whole` holds the finish and host writes of every round,
    /// `passing` empty, and in `boundary` what the first step after `tick` reads; a round suspended for the host
    /// (`Some`) goes on in the next call.
    pub(super) fn read_instant(
        &mut self,
        mark: &A::Mark,
        tick: Tick,
        stage: &mut ReadingStage,
        whole: &mut InstantOutcome,
        limit: SideHorizon,
    ) -> Result<Option<HostStop>> {
        let ReadingStage { readings, round, running } = stage;
        let mode = InstantMode { is_static: false, settle: false };
        loop {
            if running.is_none() && !self.read_and_fire(mark, tick, readings, round)? {
                break;
            }
            if let Some(stop) = self.run_to_quiet(tick, limit, mode, running.get_or_insert_default())? {
                return Ok(Some(stop));
            }
            let ran = running.take().unwrap_or_default();
            whole.finish |= ran.finish;
            whole.host_param_write |= ran.host_param_write;
            readings.changed.extend(ran.boundary.iter().cloned());
            *round = Round { boundary: ran.boundary, passing: ran.passing, made: std::mem::take(&mut round.made) };
        }
        whole.boundary = readings.left(std::mem::take(&mut round.boundary));
        Ok(None)
    }

    /// Reads what `round` asks to be read at `tick`, and fires the crossings only the new solution made at the next
    /// microstep of the instant, from where it is to go on. `false` when nothing is left to read or no crossing was made.
    fn read_and_fire(&mut self, mark: &A::Mark, tick: Tick, readings: &mut Readings, round: &mut Round) -> Result<bool> {
        let Some(reading) = readings.next(round) else { return Ok(false) };
        readings.rounds += 1;
        if readings.rounds > self.options.max_rounds {
            return Err(self.too_many_retakes(self.time(tick), &readings.changed));
        }
        let accepted = self.read_round(mark, tick, reading, readings, round)?;
        let made: Vec<EventNetId> = accepted.fired.iter().copied().filter(|net| !readings.fired.contains(net)).collect();
        self.samples = accepted.samples;
        readings.host_crossings.extend(accepted.host_crossings);
        if made.is_empty() {
            return Ok(false);
        }
        // the crossings fire at the next microstep of `t`, and the instant goes on from there
        self.discrete.reopen(tick, true);
        for net in &made {
            self.discrete.fire(*net, tick)?;
        }
        readings.fired.extend(&made);
        round.made = made;
        Ok(true)
    }

    /// Solves at `tick` once more, as `reading` says, and accepts the solution in place of the one
    /// there: the step retaken on every change read so far, or a zero-width solve on the values.
    fn read_round(
        &mut self,
        mark: &A::Mark,
        tick: Tick,
        reading: RetakeReading,
        readings: &mut Readings,
        round: &mut Round,
    ) -> Result<AcceptedSolution> {
        let time = self.time(tick);
        // the solution this round accepts replaces the one there, and its warnings with it
        self.delivery.revoke_warnings();
        let accepted = match reading {
            RetakeReading::Retake => {
                readings.retaken.extend(std::mem::take(&mut round.boundary));
                self.analog.retake(mark);
                self.deliver(&readings.retaken, Restart::Integrator)?;
                self.observe_variables()?;
                let attempt = self.analog.attempt(self.offset(tick), true)?;
                self.keep_analog_traces();
                if attempt != AttemptOutcome::Converged {
                    return Err(self.retake_failed(time, &readings.retaken));
                }
                let accepted = self.analog.accept()?;
                self.differentiate(TangentSolve::Retake, None)?;
                accepted
            }
            RetakeReading::ZeroWidth(values, cause) => {
                self.deliver_passed(&values, Restart::Integrator)?;
                self.observe_variables()?;
                let solved = self.analog.zero_width()?;
                self.keep_analog_traces();
                self.statistics.record_zero_width(cause);
                readings.zero_width = true;
                let accepted = solved.ok_or_else(|| self.zero_width_failed(time, &values))?;
                self.differentiate(TangentSolve::ZeroWidth, None)?;
                accepted
            }
        };
        self.keep_analog_warnings(SideAnalysisKind::Transient);
        readings.reads_jump = true;
        Ok(accepted)
    }

    /// Keeps the warnings of the solution just accepted.
    pub(super) fn keep_analog_warnings(&mut self, analysis: SideAnalysisKind) {
        let analog = &mut self.analog;
        self.delivery.keep_warnings(analysis, |out| analog.drain_warnings(out));
    }

    /// Keeps the trace records of the solve just made.
    fn keep_analog_traces(&mut self) {
        let analog = &mut self.analog;
        self.delivery.keep_traces(SideAnalysisKind::Transient, |out| analog.drain_traces(out));
    }

    /// The `E0504` of an instant whose crossings or passing values retake the step more often than the round bound.
    fn too_many_retakes(&self, time: f64, delivered: &[DeliveredChange]) -> AnalogError {
        AnalogError::run(
            RunCode::E0504,
            SolverDomain::Transient,
            format!(
                "the instant at t = {} retakes its step more than {} times; the nets changed: {}",
                Seconds(time),
                self.options.max_rounds,
                self.changed_nets(delivered)
            ),
        )
        .with_time(time)
    }

    /// The `E0504` of a zero-width solve that does not converge.
    fn zero_width_failed(&self, time: f64, read: &[DeliveredChange]) -> AnalogError {
        AnalogError::run(
            RunCode::E0504,
            SolverDomain::Transient,
            format!("the zero-width solve at t = {}, reading {}, does not converge", Seconds(time), self.changed_nets(read)),
        )
        .with_time(time)
    }

    /// The `E0504` of a retaken step that does not converge.
    fn retake_failed(&self, time: f64, delivered: &[DeliveredChange]) -> AnalogError {
        AnalogError::run(
            RunCode::E0504,
            SolverDomain::Transient,
            format!(
                "the step retaken at t = {}, after its instant changed {}, does not converge",
                Seconds(time),
                self.changed_nets(delivered)
            ),
        )
        .with_time(time)
    }

    /// The names of the nets `boundary` changed, each once, in order.
    fn changed_nets(&self, boundary: &[DeliveredChange]) -> String {
        let mut names: Vec<String> = Vec::new();
        for change in boundary {
            let name = self.discrete.net_name(change.slot);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names.join(", ")
    }
}
