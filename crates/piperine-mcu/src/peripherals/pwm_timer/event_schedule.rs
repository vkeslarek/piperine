//! `EventSchedule`: the instants of one event of a PWM's period, each told once.

use piperine_embedded::power_pwm::PwmEvent;

use crate::peripherals::pwm_timer::pwm_wave::PwmProgram;
use crate::tick::Tick;

/// One event, and the last instant it was told at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventSchedule {
    /// The event.
    pub(crate) event: PwmEvent,
    /// The last instant it was told at.
    told: Option<Tick>,
}

impl EventSchedule {
    /// The schedule of `event`, from the next instant it happens at on, the present one included.
    pub(crate) fn of(event: PwmEvent) -> EventSchedule {
        EventSchedule { event, told: None }
    }

    /// Whether the event happens at `now` and was not told yet; it counts as told from then on.
    pub(crate) fn take(&mut self, program: &PwmProgram, now: Tick) -> bool {
        let happens = self.told != Some(now) && program.event_from(self.event, now) == Some(now);
        if happens {
            self.told = Some(now);
        }
        happens
    }

    /// The first instant after `now` the event happens at.
    pub(crate) fn after(&self, program: &PwmProgram, now: Tick) -> Option<Tick> {
        program.event_from(self.event, now.after(Tick(1)))
    }
}
