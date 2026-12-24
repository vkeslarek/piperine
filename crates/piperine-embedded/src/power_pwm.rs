//! The PWM of a power stage, which `embedded-hal` 1.0 leaves out: complementary pairs with a dead time, a chosen
//! alignment and update point, events that start an ADC, and a break input that stops the stage without the firmware.

use core::fmt::Debug;

use crate::configuration::{Hertz, Level};
use crate::description::{PinId, TimerId};

/// The two pins of a leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegPins {
    /// The gate of the high side: active for the duty.
    pub high: PinId,
    /// The gate of the low side: its complement, less the dead time.
    pub low: PinId,
}

/// How the pulse sits in the period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alignment {
    /// The pulse starts with the period: the counter counts up.
    #[default]
    Edge,
    /// The pulse is centred in the period: the counter counts up and down.
    Centre,
}

/// The time neither side of a leg is active, at each edge of the high side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeadTime {
    /// Before the high side turns on, in nanoseconds.
    pub rising_ns: u32,
    /// After the high side turns off, in nanoseconds.
    pub falling_ns: u32,
}

impl DeadTime {
    /// The same dead time at both edges.
    pub const fn symmetric_ns(nanoseconds: u32) -> DeadTime {
        DeadTime { rising_ns: nanoseconds, falling_ns: nanoseconds }
    }
}

/// When a duty that was written takes effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdatePoint {
    /// At the start of the next period.
    #[default]
    PeriodStart,
    /// At the centre of the period.
    PeriodCentre,
    /// At once.
    Immediate,
}

/// The levels of a leg while its outputs are disabled or its break has tripped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdleLevels {
    /// The high side.
    pub high: Level,
    /// The low side.
    pub low: Level,
}

/// The configuration of a power PWM: 100 kHz, edge-aligned, 100 ns of dead time, updated at the start of a period and idle
/// with both sides low unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PowerPwmConfig {
    /// The frequency.
    pub frequency: Hertz,
    /// How the pulse sits in the period.
    pub alignment: Alignment,
    /// The dead time.
    pub dead_time: DeadTime,
    /// When a duty takes effect.
    pub update: UpdatePoint,
    /// The idle levels.
    pub idle: IdleLevels,
}

impl Default for PowerPwmConfig {
    fn default() -> PowerPwmConfig {
        PowerPwmConfig {
            frequency: Hertz::kilo(100),
            alignment: Alignment::Edge,
            dead_time: DeadTime::symmetric_ns(100),
            update: UpdatePoint::PeriodStart,
            idle: IdleLevels { high: Level::Low, low: Level::Low },
        }
    }
}

impl PowerPwmConfig {
    /// This configuration at `frequency`.
    pub const fn with_frequency(mut self, frequency: Hertz) -> PowerPwmConfig {
        self.frequency = frequency;
        self
    }

    /// This configuration with `alignment`.
    pub const fn with_alignment(mut self, alignment: Alignment) -> PowerPwmConfig {
        self.alignment = alignment;
        self
    }

    /// This configuration with `dead_time`.
    pub const fn with_dead_time(mut self, dead_time: DeadTime) -> PowerPwmConfig {
        self.dead_time = dead_time;
        self
    }

    /// This configuration updated at `update`.
    pub const fn with_update(mut self, update: UpdatePoint) -> PowerPwmConfig {
        self.update = update;
        self
    }

    /// This configuration with the idle levels `idle`.
    pub const fn with_idle(mut self, idle: IdleLevels) -> PowerPwmConfig {
        self.idle = idle;
        self
    }
}

/// An instant of a PWM's period.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PwmEvent {
    /// The start of the period.
    PeriodStart,
    /// Its centre.
    PeriodCentre,
    /// The count given, from the start of the period.
    Compare(u32),
}

/// An event of a timer that starts something in hardware, such as a conversion. `PowerPwm::trigger` gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TriggerSource {
    /// The timer.
    timer: TimerId,
    /// The instant of its period.
    event: PwmEvent,
}

impl TriggerSource {
    /// The `event` of `timer`: what a backend's `PowerPwm::trigger` returns.
    pub const fn of(timer: TimerId, event: PwmEvent) -> TriggerSource {
        TriggerSource { timer, event }
    }

    /// The timer.
    pub const fn timer(&self) -> TimerId {
        self.timer
    }

    /// The instant of its period.
    pub const fn event(&self) -> PwmEvent {
        self.event
    }
}

/// The configuration of a break input: active high with no filter unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BreakConfig {
    /// The pin watched.
    pub pin: PinId,
    /// The level that stops the stage.
    pub active: Level,
    /// How long, in nanoseconds, the level must hold before it counts.
    pub filter_ns: u32,
}

impl BreakConfig {
    /// A break at `pin`, active high, with no filter.
    pub const fn at(pin: PinId) -> BreakConfig {
        BreakConfig { pin, active: Level::High, filter_ns: 0 }
    }

    /// This configuration with the active level `active`.
    pub const fn with_active(mut self, active: Level) -> BreakConfig {
        self.active = active;
        self
    }

    /// This configuration with a filter of `nanoseconds`.
    pub const fn with_filter_ns(mut self, nanoseconds: u32) -> BreakConfig {
        self.filter_ns = nanoseconds;
        self
    }
}

/// A PWM for power stages: one timer and its legs.
pub trait PowerPwm {
    /// Why a call failed.
    type Error: Debug;
    /// One complementary pair; its duty is the high side's, in counts of the period.
    type Leg: embedded_hal::pwm::SetDutyCycle;

    /// The leg `index`; a leg the PWM does not have is a panic naming it.
    fn leg(&mut self, index: usize) -> &mut Self::Leg;

    /// The counts of a period, the resolution of a duty: the timer's clock over the frequency.
    fn period_counts(&self) -> u32;

    /// Changes the frequency from the next period on.
    fn set_frequency(&mut self, frequency: Hertz) -> Result<(), Self::Error>;

    /// Lets the legs switch.
    fn enable_outputs(&mut self);

    /// Puts every leg to its idle levels.
    fn disable_outputs(&mut self);

    /// The source that starts an ADC at `event` of this PWM.
    fn trigger(&self, event: PwmEvent) -> TriggerSource;
}

/// A power PWM whose break input was configured.
pub trait BreakInput: PowerPwm {
    /// Whether the break has tripped; the legs stay idle until it is cleared.
    fn tripped(&self) -> bool;

    /// Lets the legs switch again. A break whose input is still active trips again at once.
    fn clear(&mut self);
}
