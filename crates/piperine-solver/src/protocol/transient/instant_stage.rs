//! A step whose attempt was accepted and whose instant is not over, held as a value: the instant can be suspended for the
//! host in its rounds, in a reading of `retake` or in its settle phase, and goes on from there in a later call. Every
//! step of a transient runs through it, whether a host pauses the run or not, with the same calls to both sides.

use piperine_analog_solver::error::Result;

use super::super::sides::{AnalogSide, DigitalSide, EventNetId, HostStop, InstantMode, InstantOutcome, Restart, SideAnalysisKind, SideHorizon, Tick};
use super::super::statistics::{InstantCause, StepEnd};
use super::retake::{Readings, Round};
use super::{PauseReason, PausedAt, Protocol, StepInstant, TransientCheckpoint};

/// Which part of its instant a step is in.
pub(super) enum InstantStage {
    /// The rounds of the instant, before anything is read at its time again.
    Rounds,
    /// The readings of docs/spec §15.2 rule 4.
    Reading(ReadingStage),
    /// The settle phase, put off until the readings were over.
    Settling,
    /// Nothing of the instant is left to run.
    Over,
}

/// Where the readings of an instant are.
pub(super) struct ReadingStage {
    /// The readings so far.
    pub(super) readings: Readings,
    /// The round to be read next, or the one being run.
    pub(super) round: Round,
    /// What the round being run did so far; `None` between two rounds.
    pub(super) running: Option<InstantOutcome>,
}

/// An accepted step whose instant is not over.
pub(super) struct StepInProgress<D, A> {
    /// The instant at its end.
    pub(super) step: StepInstant,
    /// How the step ended; `None` for an instant the host reopened, which ends no step.
    pub(super) end: Option<StepEnd>,
    /// Whether the discrete side marked it the final instant.
    pub(super) final_mark: bool,
    /// The crossings its solution made, and those of the readings that are over.
    pub(super) crossings: Vec<EventNetId>,
    /// The waits its arrival fires: the crossings of the host's it made, and the times waited for. The stop after
    /// microstep 0 reports them. A crossing only a later solve at the same time made is reported by the next stop, or
    /// once the instant is over.
    pub(super) arrival: Vec<u32>,
    /// Both sides at the start of the step.
    pub(super) checkpoint: TransientCheckpoint<D, A>,
    /// What the instant did so far.
    pub(super) outcome: InstantOutcome,
    /// What the settle phase, run on its own, did so far.
    pub(super) settling: InstantOutcome,
    /// The part of the instant to run next.
    pub(super) stage: InstantStage,
    /// The settle phase follows the readings, since the step may be retaken.
    pub(super) deferred: bool,
}

impl<D, A> StepInProgress<D, A> {
    /// The step to `step`, from `checkpoint`, before its instant is opened.
    pub(super) fn new(step: StepInstant, end: Option<StepEnd>, checkpoint: TransientCheckpoint<D, A>) -> StepInProgress<D, A> {
        StepInProgress {
            step,
            end,
            final_mark: false,
            crossings: Vec::new(),
            arrival: Vec::new(),
            checkpoint,
            outcome: InstantOutcome::default(),
            settling: InstantOutcome::default(),
            stage: InstantStage::Rounds,
            deferred: false,
        }
    }

    /// The analysis its observations belong to: what the host does at the start of a run, after the operating point
    /// settled, is the operating point's.
    fn analysis(&self) -> SideAnalysisKind {
        if self.end.is_none() && self.step.time <= 0.0 { SideAnalysisKind::OperatingPoint } else { SideAnalysisKind::Transient }
    }
}

impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// Opens the instant of an accepted step: the settle commits held land in a time point, and an instant with nothing
    /// to do is passed over.
    pub(super) fn open_instant(&mut self, progress: &mut StepInProgress<D::Mark, A::Mark>) {
        let StepInstant { tick, settle, unknowns, .. } = progress.step;
        if !progress.arrival.is_empty() {
            self.discrete.stop_first_microstep(tick);
        }
        self.land_settle_commits(tick, settle);
        // A step that may be retaken settles once, after its last round (§15 step 4): its
        // instant runs without the settle phase, and the phase follows the retakes.
        progress.deferred = unknowns && settle && self.jump.possible(&progress.crossings);
        if progress.crossings.is_empty() && progress.arrival.is_empty() && self.discrete.is_idle_at(tick) {
            self.discrete.pass_instant(tick);
            progress.stage = InstantStage::Over;
            return;
        }
        self.statistics.record_instant(if progress.crossings.is_empty() { InstantCause::Scheduled } else { InstantCause::Crossing });
    }

    /// The last instant, when the host acted in it after it was over: it goes on from its next microstep, with no settle
    /// phase, and ends no step.
    pub(super) fn reopened_step(&mut self, stop_tick: Tick) -> Option<StepInProgress<D::Mark, A::Mark>> {
        self.host.as_mut()?.take_reopened().then(|| {
            let unknowns = self.analog.has_unknowns();
            let step = StepInstant { tick: self.now_tick, time: self.now, settle: false, unknowns, stop_tick };
            StepInProgress::new(step, None, self.checkpoint(unknowns))
        })
    }

    /// Runs what is left of the instant of `progress` and closes the step (`None`), or keeps the step and says where its
    /// instant was suspended for the host.
    pub(super) fn finish_step(&mut self, mut progress: StepInProgress<D::Mark, A::Mark>) -> Result<Option<PausedAt>> {
        let StepInstant { tick, time, .. } = progress.step;
        while let Some(stop) = self.run_stages(&mut progress).map_err(|e| Self::at(time, e))? {
            let arrival = std::mem::take(&mut progress.arrival);
            // a stop no wait asked for is run past
            let Some(first) = stop.fired.iter().copied().chain(arrival).min() else { continue };
            self.collect(progress.analysis());
            self.delivery.flush(time);
            self.step = Some(progress);
            return Ok(Some(PausedAt { time, tick, microstep: stop.microstep, reason: PauseReason::Wait(first) }));
        }
        let late = std::mem::take(&mut progress.arrival);
        self.close_step(progress).map_err(|e| Self::at(time, e))?;
        Ok(late.into_iter().min().map(|first| self.paused_at(PauseReason::Wait(first))))
    }

    /// Runs the instant stage by stage to its end (`None`), or to where it is suspended for the host.
    fn run_stages(&mut self, progress: &mut StepInProgress<D::Mark, A::Mark>) -> Result<Option<HostStop>> {
        loop {
            let suspended = match progress.stage {
                InstantStage::Rounds => self.run_rounds(progress)?,
                InstantStage::Reading(_) => self.run_readings(progress)?,
                InstantStage::Settling => self.run_settle_phase(progress)?,
                InstantStage::Over => return Ok(None),
            };
            if suspended.is_some() {
                return Ok(suspended);
            }
        }
    }

    /// The rounds of the instant; then the readings a jump or a value passed through calls for, or the stage after them.
    fn run_rounds(&mut self, progress: &mut StepInProgress<D::Mark, A::Mark>) -> Result<Option<HostStop>> {
        let StepInstant { tick, settle, unknowns, .. } = progress.step;
        let limit = self.horizon(&progress.step);
        let rounds = InstantMode { is_static: false, settle: settle && !progress.deferred };
        if let Some(stop) = self.run_to_quiet(tick, limit, rounds, &mut progress.outcome)? {
            return Ok(Some(stop));
        }
        // a value passed through within the instant left the settle phase to follow its retake
        let passed = !progress.outcome.passing.is_empty();
        progress.deferred |= passed && rounds.settle;
        if unknowns && (passed || self.jump.wanted(&progress.crossings, &progress.outcome)) {
            progress.stage = self.reading_stage(progress);
        } else {
            progress.stage = self.stage_after_readings(tick, progress.deferred);
        }
        Ok(None)
    }

    /// The stage that reads what the instant of `progress` changed and passed through so far.
    fn reading_stage(&self, progress: &mut StepInProgress<D::Mark, A::Mark>) -> InstantStage {
        let round = Round::first(&mut progress.outcome, &progress.crossings);
        let readings = Readings::new(self.jump.reads_jump(), &round);
        InstantStage::Reading(ReadingStage { readings, round, running: None })
    }

    /// The readings of the instant (`retake`), then the stage after them.
    fn run_readings(&mut self, progress: &mut StepInProgress<D::Mark, A::Mark>) -> Result<Option<HostStop>> {
        let limit = self.horizon(&progress.step);
        let StepInProgress { step, checkpoint, outcome, stage, deferred, arrival, crossings, .. } = progress;
        if let InstantStage::Reading(reading) = stage {
            let stop = self.read_instant(&checkpoint.analog, step.tick, reading, outcome, limit)?;
            arrival.extend(reading.readings.take_host_crossings());
            if stop.is_some() {
                return Ok(stop);
            }
            // readings after the settle phase fire none of them again
            *crossings = reading.readings.fired().to_vec();
        }
        *stage = self.stage_after_readings(step.tick, *deferred);
        Ok(None)
    }

    /// The stage after the readings: the settle phase that was put off, or none.
    fn stage_after_readings(&mut self, tick: Tick, deferred: bool) -> InstantStage {
        if !deferred {
            return InstantStage::Over;
        }
        // the settle phase follows the instant's last microstep: its records are stamped `(t, last)`
        self.discrete.reopen(tick, false);
        InstantStage::Settling
    }

    /// The settle phase after the readings. It commits nothing in the instant itself, but a wait may suspend it and the
    /// host act there: a value that passed in what ran after that is read as one of the rounds is, and the phase, which
    /// ran, does not follow again.
    fn run_settle_phase(&mut self, progress: &mut StepInProgress<D::Mark, A::Mark>) -> Result<Option<HostStop>> {
        let limit = self.horizon(&progress.step);
        let mode = InstantMode { is_static: false, settle: true };
        if let Some(stop) = self.run_to_quiet(progress.step.tick, limit, mode, &mut progress.settling)? {
            return Ok(Some(stop));
        }
        progress.outcome.absorb_settle(std::mem::take(&mut progress.settling));
        progress.deferred = false;
        let passed = progress.step.unknowns && !progress.outcome.passing.is_empty();
        progress.stage = if passed { self.reading_stage(progress) } else { InstantStage::Over };
        Ok(None)
    }

    /// Closes a step whose instant is over: what the instant changed reaches the analog side, the observations up to its
    /// time go to the sink and the step to the observer, and the clock stands at its end.
    fn close_step(&mut self, progress: StepInProgress<D::Mark, A::Mark>) -> Result<()> {
        let analysis = progress.analysis();
        let StepInProgress { step, end, final_mark, checkpoint, outcome, .. } = progress;
        // an instant the host reopened and changed nothing in leaves the jump the next step reads as it was
        if end.is_some() || !outcome.boundary.is_empty() || !outcome.settle_boundary.is_empty() {
            self.deliver_outcome(&outcome, step.unknowns)?;
        }
        self.move_slots(&[], false)?;
        // Step 6.
        if let Some(end) = end {
            self.statistics.record_end(end);
        }
        self.collect(analysis);
        self.delivery.flush(step.time);
        if end.is_some() {
            self.view_point()?;
            self.observe_step(step.time);
        }
        self.now = step.time;
        self.now_tick = step.tick;
        self.release(checkpoint);
        if final_mark || outcome.finish {
            self.finished = Some(step.time);
        }
        Ok(())
    }

    /// What the instant changed reaches the analog side: the jump the next step reads is recorded, the boundary nets are
    /// delivered with the restart it starts from, and the settle commits follow.
    fn deliver_outcome(&mut self, outcome: &InstantOutcome, unknowns: bool) -> Result<()> {
        if unknowns {
            self.jump.delivered(&outcome.boundary, &outcome.settle_boundary);
        }
        if unknowns && !outcome.boundary.is_empty() {
            let restart = if outcome.host_param_write { Restart::IntegratorSmall } else { Restart::Integrator };
            self.deliver(&outcome.boundary, restart)?;
        }
        self.deliver_settle_boundary(unknowns, outcome)
    }

    /// The horizon of the reactions of the instant of `step`: the stop of the run, or the instant itself for one a
    /// crossing can reach while there are unknowns (variables the host reads alone make none). In a run a host pauses, no further than where the host may act next.
    fn horizon(&self, step: &StepInstant) -> SideHorizon {
        let stop = self.host.as_ref().map_or(step.stop_tick, |host| host.horizon(step.tick, step.stop_tick));
        SideHorizon { stop, crossing: if step.unknowns && !self.analog.only_observes() { step.tick } else { stop } }
    }
}
