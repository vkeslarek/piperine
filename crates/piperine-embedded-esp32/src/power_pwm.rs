//! The power PWM over the MCPWM: one operator and one timer of a unit make a leg, its two outputs complementary with the
//! dead time of the operator. It has no break input: the fault detection of the unit is not implemented by `esp-hal`.
//!
//! The counter of an edge-aligned PWM counts up and a period starts at zero. That of a centre-aligned one counts up and
//! down with the pulse around zero, so a period starts at the peak and its centre is at zero.
//!
//! Disabled, each output is set to its idle level at the next zero of the counter, not at once: `esp-hal` exposes no
//! force register.

use core::convert::Infallible;

use esp_hal::gpio::AnyPin;
use esp_hal::mcpwm::operator::{DeadTimeCfg, LinkedPins, PwmActions, PwmPinConfig, PwmUpdateMethod, UpdateAction};
use esp_hal::mcpwm::timer::{PeriodUpdatingMethod, PwmWorkingMode, Timer};
use esp_hal::mcpwm::{McPwm, PeripheralClockConfig, PwmPeripheral};
use esp_hal::peripherals::{MCPWM0, MCPWM1};
use piperine_embedded::configuration_error::ConfigQuantity;
use piperine_embedded::description::TimerId;
use piperine_embedded::hal::pwm::{ErrorType, SetDutyCycle};
use piperine_embedded::power_pwm::{Alignment, IdleLevels, PowerPwm, PowerPwmConfig, PwmEvent, TriggerSource, UpdatePoint};
use piperine_embedded::{ConfigError, Hertz, Level};

use crate::interrupts::Esp32Interrupts;

/// The largest count of a period: a duty is a `u16`.
const MOST_COUNTS: u32 = u16::MAX as u32;

/// The clock of the units and the count of a period at a frequency.
#[derive(Clone, Copy)]
struct Timebase {
    /// The clock of the unit.
    clock: PeripheralClockConfig,
    /// How the counter runs.
    alignment: Alignment,
    /// The prescaler of the timer.
    prescaler: u8,
    /// The counts of a period.
    counts: u32,
}

impl Timebase {
    /// The timebase of `frequency`, its counts as fine as 16 bits allow.
    fn of(frequency: Hertz, alignment: Alignment) -> Result<Timebase, ConfigError> {
        let clock = PeripheralClockConfig::with_prescaler(0);
        let hertz = clock.frequency().as_hz();
        let refused = |limit: u32| ConfigError::OutOfRange { what: ConfigQuantity::Frequency, asked: u64::from(frequency.0), limit: u64::from(limit) };
        let total = hertz.checked_div(frequency.0).ok_or_else(|| refused(1))?;
        if total < 2 {
            return Err(refused(hertz / 2));
        }
        let divider = total.div_ceil(MOST_COUNTS);
        let prescaler = u8::try_from(divider - 1).map_err(|_| refused(hertz / (256 * MOST_COUNTS) + 1))?;
        // A centred period is an even count: up and down.
        let counts = match alignment {
            Alignment::Edge => total / divider,
            Alignment::Centre => (total / divider / 2) * 2,
        };
        Ok(Timebase { clock, alignment, prescaler, counts })
    }

    /// The value of the period register.
    fn period(&self) -> u16 {
        // `counts` is at most `MOST_COUNTS`.
        match self.alignment {
            Alignment::Edge => (self.counts - 1) as u16,
            Alignment::Centre => (self.counts / 2) as u16,
        }
    }

    /// Starts `timer`, the period taking effect at its next zero.
    fn start<PWM: PwmPeripheral>(&self, timer: &mut Timer<0, PWM>) {
        let mode = match self.alignment {
            Alignment::Edge => PwmWorkingMode::Increase,
            Alignment::Centre => PwmWorkingMode::UpDown,
        };
        let config = self.clock.timer_clock_with_prescaler(self.period(), mode, self.prescaler);
        timer.start(config.with_period_updating_method(PeriodUpdatingMethod::TimerEqualsZero));
    }

    /// The counts of the unit's clock of `nanoseconds` of dead time, rounded up.
    fn dead_time(&self, nanoseconds: u32) -> Result<u16, ConfigError> {
        let hertz = u64::from(self.clock.frequency().as_hz());
        let counts = (u64::from(nanoseconds) * hertz).div_ceil(1_000_000_000);
        u16::try_from(counts).map_err(|_| ConfigError::OutOfRange {
            what: ConfigQuantity::DeadTime,
            asked: u64::from(nanoseconds),
            limit: u64::from(u16::MAX) * 1_000_000_000 / hertz,
        })
    }
}

/// The hardware of a leg on one unit.
struct McpwmLeg<PWM> {
    /// The timer 0 of the unit.
    timer: Timer<0, PWM>,
    /// The two outputs of operator 0.
    pins: LinkedPins<'static, PWM, 0>,
}

/// What a leg's driver does to its unit, the same for both units.
trait McpwmUnit {
    /// Writes the compare value of the leg.
    fn compare(&mut self, value: u16);

    /// The outputs switching: the high side from the compare, the low side its complement less the dead time.
    fn switch(&mut self, alignment: Alignment);

    /// The outputs held at `idle`.
    fn hold(&mut self, idle: IdleLevels);

    /// Restarts the timer on `timebase`.
    fn retime(&mut self, timebase: Timebase);
}

impl<PWM: PwmPeripheral> McpwmUnit for McpwmLeg<PWM> {
    fn compare(&mut self, value: u16) {
        self.pins.set_timestamp_a(value);
    }

    fn switch(&mut self, alignment: Alignment) {
        self.pins.set_actions_a(match alignment {
            Alignment::Edge => PwmActions::UP_ACTIVE_HIGH,
            Alignment::Centre => PwmActions::UP_DOWN_ACTIVE_HIGH,
        });
        self.pins.set_actions_b(PwmActions::empty());
        self.pins.set_deadtime_cfg(DeadTimeCfg::new_ahc());
    }

    fn hold(&mut self, idle: IdleLevels) {
        let action = |level: Level| match level {
            Level::High => UpdateAction::SetHigh,
            Level::Low => UpdateAction::SetLow,
        };
        self.pins.set_actions_a(PwmActions::empty().on_up_counting_timer_equals_zero(action(idle.high)));
        self.pins.set_actions_b(PwmActions::empty().on_up_counting_timer_equals_zero(action(idle.low)));
        self.pins.set_deadtime_cfg(DeadTimeCfg::new_bypass());
    }

    fn retime(&mut self, timebase: Timebase) {
        timebase.start(&mut self.timer);
    }
}

/// The unit of a leg.
enum Esp32PowerUnit {
    /// MCPWM0, the power timer 0.
    Zero(McpwmLeg<MCPWM0<'static>>),
    /// MCPWM1, the power timer 1.
    One(McpwmLeg<MCPWM1<'static>>),
}

impl Esp32PowerUnit {
    /// The unit as what a leg does to it.
    fn driver(&mut self) -> &mut dyn McpwmUnit {
        match self {
            Esp32PowerUnit::Zero(leg) => leg,
            Esp32PowerUnit::One(leg) => leg,
        }
    }

    /// The leg of operator 0 of a unit, its timer started and its outputs held at their idle levels.
    fn start<PWM: PwmPeripheral + 'static>(
        peripheral: PWM,
        pins: [AnyPin<'static>; 2],
        config: &PowerPwmConfig,
        timebase: Timebase,
        method: PwmUpdateMethod,
    ) -> Result<McpwmLeg<PWM>, ConfigError> {
        let rising = timebase.dead_time(config.dead_time.rising_ns)?;
        let falling = timebase.dead_time(config.dead_time.falling_ns)?;
        let unit = McPwm::new(peripheral, timebase.clock);
        let mut operator = unit.operator0;
        let mut timer = unit.timer0;
        operator.set_timer(&timer);
        let [high, low] = pins;
        let pins = operator.with_linked_pins(
            high,
            PwmPinConfig::new(PwmActions::empty(), method),
            low,
            PwmPinConfig::new(PwmActions::empty(), method),
            DeadTimeCfg::new_bypass(),
        );
        timebase.start(&mut timer);
        let mut leg = McpwmLeg { timer, pins };
        leg.pins.set_rising_edge_deadtime(rising);
        leg.pins.set_falling_edge_deadtime(falling);
        leg.hold(config.idle);
        Ok(leg)
    }
}

/// One complementary pair of a unit.
pub struct Esp32Leg {
    /// Its unit.
    unit: Esp32PowerUnit,
    /// The timebase of the timer.
    timebase: Timebase,
    /// The duty of the high side, in counts of the period.
    duty: u16,
}

impl Esp32Leg {
    /// Writes the compare value of the duty; a centred pulse counts it once up and once down.
    fn apply(&mut self) {
        let value = match self.timebase.alignment {
            Alignment::Edge => self.duty,
            Alignment::Centre => self.duty / 2,
        };
        self.unit.driver().compare(value);
    }
}

impl ErrorType for Esp32Leg {
    type Error = Infallible;
}

impl SetDutyCycle for Esp32Leg {
    fn max_duty_cycle(&self) -> u16 {
        // `counts` is at most `MOST_COUNTS`.
        self.timebase.counts as u16
    }

    fn set_duty_cycle(&mut self, duty: u16) -> Result<(), Infallible> {
        self.duty = duty.min(self.max_duty_cycle());
        self.apply();
        Ok(())
    }
}

/// A timer of the MCPWM with one leg.
pub struct Esp32PowerPwm {
    /// The power timer of the description.
    timer: TimerId,
    /// Its leg.
    leg: Esp32Leg,
    /// The idle levels.
    idle: IdleLevels,
}

impl Esp32PowerPwm {
    /// The PWM of the unit of `timer` on the two taken pins `[high, low]`, disabled. An edge-aligned period has no centre
    /// to update at.
    pub(crate) fn new(timer: TimerId, pins: [AnyPin<'static>; 2], config: &PowerPwmConfig) -> Result<Esp32PowerPwm, ConfigError> {
        let method = match (config.update, config.alignment) {
            (UpdatePoint::Immediate, _) => PwmUpdateMethod::SYNC_IMMEDIATELY,
            (UpdatePoint::PeriodStart, Alignment::Edge) | (UpdatePoint::PeriodCentre, Alignment::Centre) => PwmUpdateMethod::SYNC_ON_ZERO,
            (UpdatePoint::PeriodStart, Alignment::Centre) => PwmUpdateMethod::SYNC_ON_PERIOD,
            (UpdatePoint::PeriodCentre, Alignment::Edge) => return Err(ConfigError::Native(crate::chip::NATIVE_UPDATE_AT_CENTRE)),
        };
        let timebase = Timebase::of(config.frequency, config.alignment)?;
        Esp32Interrupts::counts(timer, config.alignment);
        // SAFETY: the caller has recorded the power timer, one per unit, as taken.
        let unit = match timer.index() {
            0 => Esp32PowerUnit::Zero(Esp32PowerUnit::start(unsafe { MCPWM0::steal() }, pins, config, timebase, method)?),
            _ => Esp32PowerUnit::One(Esp32PowerUnit::start(unsafe { MCPWM1::steal() }, pins, config, timebase, method)?),
        };
        Ok(Esp32PowerPwm { timer, leg: Esp32Leg { unit, timebase, duty: 0 }, idle: config.idle })
    }
}

impl PowerPwm for Esp32PowerPwm {
    type Error = ConfigError;
    type Leg = Esp32Leg;

    fn leg(&mut self, index: usize) -> &mut Esp32Leg {
        assert!(index == 0, "a power PWM of the ESP32 has the leg 0 alone, not {index}");
        &mut self.leg
    }

    fn period_counts(&self) -> u32 {
        self.leg.timebase.counts
    }

    fn set_frequency(&mut self, frequency: Hertz) -> Result<(), ConfigError> {
        let timebase = Timebase::of(frequency, self.leg.timebase.alignment)?;
        self.leg.timebase = timebase;
        self.leg.unit.driver().retime(timebase);
        self.leg.duty = self.leg.duty.min(timebase.counts as u16);
        self.leg.apply();
        Ok(())
    }

    fn enable_outputs(&mut self) {
        let alignment = self.leg.timebase.alignment;
        self.leg.apply();
        self.leg.unit.driver().switch(alignment);
    }

    fn disable_outputs(&mut self) {
        let idle = self.idle;
        self.leg.unit.driver().hold(idle);
    }

    fn trigger(&self, event: PwmEvent) -> TriggerSource {
        TriggerSource::of(self.timer, event)
    }
}
