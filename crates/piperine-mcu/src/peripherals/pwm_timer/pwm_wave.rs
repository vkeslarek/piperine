//! The wave of one output as a function of time: the periods of the counter, the duties in force, and the level they give.
//!
//! The output compares the counter with its duty at every instant, so a duty that changes inside a period acts on the rest
//! of that period: the level is always the one the duty in force gives at that place of the period.

use piperine_embedded::power_pwm::{Alignment, PwmEvent};

use crate::peripherals::pwm_timer::count_clock::CountClock;
use crate::tick::Tick;

/// Periods of one length and one alignment, from an instant on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PwmPeriods {
    /// The start of the first one.
    pub(crate) epoch: Tick,
    /// The clock of half a count: a pulse of an odd number of counts is centred at half a count.
    pub(crate) halves: CountClock,
    /// The counts of a period.
    pub(crate) counts: u32,
    /// How a pulse sits in a period.
    pub(crate) alignment: Alignment,
}

impl PwmPeriods {
    /// The instant `half` half counts into period `period`; `None` past the range of ticks.
    fn instant(&self, period: u128, half: u128) -> Option<Tick> {
        let span = self.halves.instant(period.checked_mul(2 * u128::from(self.counts))?.checked_add(half)?)?;
        self.epoch.0.checked_add(span.0).map(Tick)
    }

    /// The period `at` is in: the last one that starts at `at` or before.
    fn period_at(&self, at: Tick) -> u128 {
        self.halves.count_at(at.since(self.epoch)) / (2 * u128::from(self.counts))
    }

    /// The first half count of the pulse of `duty` counts, and the first after it.
    fn pulse(&self, duty: u32) -> (u128, u128) {
        let (counts, duty) = (u128::from(self.counts), u128::from(duty.min(self.counts)));
        match self.alignment {
            Alignment::Edge => (0, 2 * duty),
            Alignment::Centre => (counts - duty, counts + duty),
        }
    }

    /// Whether the pulse of `duty` counts is on at `at`.
    fn is_on(&self, duty: u32, at: Tick) -> bool {
        let period = self.period_at(at);
        let (rise, fall) = self.pulse(duty);
        self.instant(period, rise).is_some_and(|rise| rise <= at) && self.instant(period, fall).is_none_or(|fall| at < fall)
    }

    /// The first edge of the pulses of `duty` counts after `at`; `None` for a duty of 0 or full, which has none.
    fn edge_after(&self, duty: u32, at: Tick) -> Option<Tick> {
        if duty == 0 || duty >= self.counts {
            return None;
        }
        let period = self.period_at(at);
        let (rise, fall) = self.pulse(duty);
        let edges = [self.instant(period, rise), self.instant(period, fall), self.instant(period + 1, rise)];
        edges.into_iter().flatten().filter(|edge| *edge > at).min()
    }

    /// The first `event` at `from` or after.
    fn event_from(&self, event: PwmEvent, from: Tick) -> Option<Tick> {
        let half = match event {
            PwmEvent::PeriodStart => 0,
            PwmEvent::PeriodCentre => u128::from(self.counts),
            PwmEvent::Compare(count) if count < self.counts => 2 * u128::from(count),
            PwmEvent::Compare(_) => return None,
        };
        let period = self.period_at(from);
        [self.instant(period, half), self.instant(period + 1, half)].into_iter().flatten().find(|at| *at >= from)
    }
}

/// The periods of a counter: those that run, and those that take their place at a boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PwmProgram {
    /// The periods that run.
    running: PwmPeriods,
    /// The periods from their epoch on, a boundary of `running`.
    following: Option<PwmPeriods>,
}

impl PwmProgram {
    /// A counter that runs `periods`.
    pub(crate) fn starting(periods: PwmPeriods) -> PwmProgram {
        PwmProgram { running: periods, following: None }
    }

    /// Runs `periods` from the first boundary after `now` on, in place of any change still to come.
    pub(crate) fn follow_with(&mut self, now: Tick, periods: PwmPeriods) {
        self.following = self.boundary_after(now).map(|epoch| PwmPeriods { epoch, ..periods });
    }

    /// Lets go of the periods that ended at `now` or before.
    pub(crate) fn reach(&mut self, now: Tick) {
        if let Some(following) = self.following.take_if(|following| following.epoch <= now) {
            self.running = following;
        }
    }

    /// The first boundary of the periods that run after `now`.
    fn boundary_after(&self, now: Tick) -> Option<Tick> {
        self.running.instant(self.running.period_at(now) + 1, 0)
    }

    /// The periods in force at `at`.
    fn periods_at(&self, at: Tick) -> &PwmPeriods {
        match &self.following {
            Some(following) if following.epoch <= at => following,
            _ => &self.running,
        }
    }

    /// The first `event` at `from` or after.
    pub(crate) fn event_from(&self, event: PwmEvent, from: Tick) -> Option<Tick> {
        let found = self.periods_at(from).event_from(event, from);
        match &self.following {
            Some(following) if from < following.epoch && found.is_none_or(|at| at >= following.epoch) => following.event_from(event, following.epoch),
            _ => found,
        }
    }
}

/// The duty of an output, in counts: the one in force, and the one written that waits for its instant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DutyPlan {
    /// The duty in force.
    in_force: u32,
    /// The instant of the next one, and that duty.
    following: Option<(Tick, u32)>,
}

impl DutyPlan {
    /// Puts `duty` in force at `at`, in place of any other still to come.
    pub(crate) fn write(&mut self, duty: u32, at: Tick) {
        self.following = Some((at, duty));
    }

    /// Puts in force the duty whose instant is `now` or before.
    pub(crate) fn reach(&mut self, now: Tick) {
        if let Some((_, duty)) = self.following.take_if(|(at, _)| *at <= now) {
            self.in_force = duty;
        }
    }

    /// The duty in force at `at`.
    fn duty_at(&self, at: Tick) -> u32 {
        match self.following {
            Some((from, duty)) if from <= at => duty,
            _ => self.in_force,
        }
    }

    /// Whether the output is on at `at`, with no dead time.
    pub(crate) fn is_on(&self, program: &PwmProgram, at: Tick) -> bool {
        program.periods_at(at).is_on(self.duty_at(at), at)
    }

    /// The first instant after `at` where the output may change: an edge of the present pulses, a new duty or new periods.
    pub(crate) fn change_after(&self, program: &PwmProgram, at: Tick) -> Option<Tick> {
        let edge = program.periods_at(at).edge_after(self.duty_at(at), at);
        let duty = self.following.map(|(from, _)| from);
        let periods = program.following.map(|following| following.epoch);
        [edge, duty, periods].into_iter().flatten().filter(|change| *change > at).min()
    }
}
