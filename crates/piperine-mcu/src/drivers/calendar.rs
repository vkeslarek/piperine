//! The calendar: simulated seconds, with an alarm.

use piperine_embedded::calendar::Calendar;
use piperine_embedded::chip::ProvidesCalendar;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::DriverHandle;
use crate::peripheral::{Attention, Peripheral, PeripheralBus};
use crate::simulated::{Claim, Simulated};
use crate::tick::{CallKind, Tick, TickLength, TimeUnit};

/// The seconds counted from an instant, and the alarm.
struct SecondCounter {
    /// The session's tick.
    resolution: TickLength,
    /// The instant `base` began at.
    origin: Tick,
    /// The seconds at `origin`.
    base: u64,
    /// The seconds of the alarm, until it is raised.
    alarm: Option<u64>,
}

impl SecondCounter {
    /// The milliseconds of a second: the longest unit of a `TickLength` is one.
    const MILLISECONDS: u64 = 1_000;

    /// The seconds at `now`.
    fn at(&self, now: Tick) -> u64 {
        let passed = self.resolution.whole_units(now.since(self.origin), TimeUnit::Millisecond) / SecondCounter::MILLISECONDS;
        self.base.saturating_add(passed)
    }

    /// Makes `seconds` begin at `now`.
    fn set(&mut self, seconds: u64, now: Tick) {
        (self.origin, self.base) = (now, seconds);
    }

    /// The instant `seconds` begins at; `None` past the last tick, which no run reaches.
    fn instant(&self, seconds: u64) -> Option<Tick> {
        let milliseconds = seconds.saturating_sub(self.base).checked_mul(SecondCounter::MILLISECONDS)?;
        let span = self.resolution.units_up(milliseconds, TimeUnit::Millisecond)?;
        self.origin.0.checked_add(span.0).map(Tick)
    }
}

impl Peripheral for SecondCounter {
    /// Raises the alarm once its second has begun.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let Some(at) = self.alarm.and_then(|seconds| self.instant(seconds)) else { return Attention::IDLE };
        if at > bus.now() {
            return Attention::at(at);
        }
        self.alarm = None;
        bus.raise(InterruptSource::Alarm);
        Attention::IDLE
    }
}

/// The calendar of the chip, at 0 when the firmware starts.
pub struct SimulatedCalendar {
    /// The seconds.
    handle: DriverHandle<SecondCounter>,
}

impl Calendar for SimulatedCalendar {
    /// The seconds.
    fn seconds(&self) -> u64 {
        let at = self.handle.clock().call(CallKind::Register);
        self.handle.ask(|counter| counter.at(at))
    }

    /// Sets the seconds, which begin now. An alarm they have reached is raised at once.
    fn set_seconds(&mut self, seconds: u64) {
        let now = self.handle.clock().now();
        self.handle.change(|counter| counter.set(seconds, now));
        self.handle.clock().call(CallKind::Register);
    }

    /// Raises the interrupt given at `at_seconds`, in place of the alarm before; at once when they are reached already. As
    /// every interrupt, it is lost while its source is not enabled: enable `InterruptSource::Alarm` first.
    fn alarm(&mut self, at_seconds: u64) -> InterruptSource {
        self.handle.change(|counter| counter.alarm = Some(at_seconds));
        self.handle.clock().call(CallKind::Register);
        InterruptSource::Alarm
    }
}

impl ProvidesCalendar for Simulated {
    type Calendar = SimulatedCalendar;

    /// Takes the calendar.
    fn calendar(&mut self) -> Result<SimulatedCalendar, ConfigError> {
        self.claim(Claim::Calendar, "the calendar")?;
        let clock = self.clock();
        let counter = SecondCounter { resolution: clock.timing().resolution, origin: clock.started(), base: 0, alarm: None };
        Ok(SimulatedCalendar { handle: DriverHandle::new(clock, clock.attach(counter)) })
    }
}
