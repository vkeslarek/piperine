//! The PWM for power stages: complementary pairs with a dead time, and the break input.
//!
//! The counts of a period are the power timer's clock over the frequency, the clock divided by the least number with which
//! they fit 65535. A call acts at its instant and then costs a register access.

use piperine_embedded::chip::{Chip, ProvidesBreakInput, ProvidesPowerPwm};
use piperine_embedded::configuration::{Duration, Hertz};
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{PeripheralKind, PinFunction, TimerId};
use piperine_embedded::power_pwm::{BreakConfig, BreakInput, DeadTime, LegPins, PowerPwm, PowerPwmConfig, PwmEvent, TriggerSource};

use crate::drivers::DriverHandle;
use crate::drivers::pwm::SimulatedPwm;
use crate::peripheral::PadIndex;
use crate::peripherals::pwm_timer::{BreakPad, PwmOutput, PwmTimer, PwmTiming};
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// A timer whose outputs are pairs, the low side the complement of the high one.
pub struct SimulatedPowerPwm {
    /// The timer.
    handle: DriverHandle<PwmTimer>,
    /// Which timer it is.
    timer: TimerId,
    /// Its clock.
    counter: Hertz,
    /// How the legs are driven.
    config: PowerPwmConfig,
    /// The legs, in the order they were added.
    legs: Vec<SimulatedPwm>,
}

impl SimulatedPowerPwm {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<PwmTimer> {
        &self.handle
    }

    /// Takes `pins` as the next leg, in phase with the others.
    pub fn add_leg(&mut self, chip: &mut Simulated, pins: LegPins) -> Result<(), ConfigError> {
        let description = chip.description();
        let (kind, index) = (PeripheralKind::PowerLeg, self.legs.len());
        if index >= usize::from(description.count(kind)) {
            return Err(ConfigError::NoSuchInstance { kind, index: index as u8 });
        }
        for pin in [pins.high, pins.low] {
            description.check(pin, PinFunction::Output)?;
        }
        chip.claim(Claim::Pin(pins.high, PinFunction::Output), "the high side of a power PWM")?;
        chip.claim(Claim::Pin(pins.low, PinFunction::Output), "the low side of a power PWM")?;
        let ticks = |nanoseconds: u32| self.handle.clock().ticks(Duration::nanoseconds(u64::from(nanoseconds)));
        let pair = PwmOutput::Pair {
            high: PadIndex::of(pins.high),
            low: PadIndex::of(pins.low),
            rising: ticks(self.config.dead_time.rising_ns),
            falling: ticks(self.config.dead_time.falling_ns),
            idle: self.config.idle,
        };
        let output = self.handle.change(|timer| timer.add(pair));
        self.handle.clock().call(CallKind::Register);
        self.legs.push(SimulatedPwm::over(self.handle.clone(), output));
        Ok(())
    }

    /// Refuses a dead time over half a period of `counts` counts of `counter`, naming it and the longest one, both in
    /// nanoseconds.
    fn check_dead_time(dead_time: DeadTime, counts: u32, counter: Hertz) -> Result<(), ConfigError> {
        // Half a period is counts / (2 · counter) seconds.
        let limit = u64::from(counts) * 1_000_000_000 / (2 * u64::from(counter.0));
        let longest = u64::from(dead_time.rising_ns.max(dead_time.falling_ns));
        if longest > limit {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::DeadTime, asked: longest, limit });
        }
        Ok(())
    }

    /// Refuses `config` when the timer cannot count its frequency or its dead time is too long for it.
    fn check(timer: &PwmTimer, counter: Hertz, config: &PowerPwmConfig) -> Result<(), ConfigError> {
        timer.check_frequency(config.frequency)?;
        SimulatedPowerPwm::check_dead_time(config.dead_time, counter.0 / config.frequency.0, counter)
    }

    /// Gives the timer the frequency, the alignment and the update point of the configuration.
    fn configure(&self) {
        let timing = PwmTiming { frequency: self.config.frequency, alignment: self.config.alignment, update: self.config.update };
        self.handle.change(|timer| timer.configure(timing));
    }
}

impl PowerPwm for SimulatedPowerPwm {
    type Error = ConfigError;
    type Leg = SimulatedPwm;

    /// The leg `index`, 0 the first. An index with no leg is a panic of the firmware.
    fn leg(&mut self, index: usize) -> &mut SimulatedPwm {
        let count = self.legs.len();
        match self.legs.get_mut(index) {
            Some(leg) => leg,
            None => panic!("the power PWM has no leg {index}: it has {count}"),
        }
    }

    /// The counts of a period.
    fn period_counts(&self) -> u32 {
        self.handle.ask(|timer| timer.period_counts())
    }

    /// Changes the frequency from the next period on. The duties keep their counts, so a firmware that wants the same
    /// fraction writes them again.
    fn set_frequency(&mut self, frequency: Hertz) -> Result<(), ConfigError> {
        let config = self.config.with_frequency(frequency);
        self.handle.ask(|timer| SimulatedPowerPwm::check(timer, self.counter, &config))?;
        self.config = config;
        self.configure();
        self.handle.clock().call(CallKind::Register);
        Ok(())
    }

    /// Lets every leg switch.
    fn enable_outputs(&mut self) {
        self.handle.change(|timer| timer.enable(true));
        self.handle.clock().call(CallKind::Register);
    }

    /// Puts every leg to its idle levels.
    fn disable_outputs(&mut self) {
        self.handle.change(|timer| timer.enable(false));
        self.handle.clock().call(CallKind::Register);
    }

    /// What starts a conversion at `event`. Its interrupt is raised from now on. An event past the period is a panic of the
    /// firmware.
    fn trigger(&self, event: PwmEvent) -> TriggerSource {
        self.handle.change(|timer| timer.source(event));
        TriggerSource::of(self.timer, event)
    }
}

impl BreakInput for SimulatedPowerPwm {
    /// Whether the break has tripped.
    fn tripped(&self) -> bool {
        let has_tripped = self.handle.ask(|timer| timer.tripped());
        self.handle.clock().call(CallKind::Register);
        has_tripped
    }

    /// Lets the legs switch again. With the input still active the break trips again at the same instant.
    fn clear(&mut self) {
        self.handle.change(|timer| timer.clear());
        self.handle.clock().call(CallKind::Register);
    }
}

impl ProvidesPowerPwm for Simulated {
    type PowerPwm = SimulatedPowerPwm;

    /// Takes `timer` and `pins` as its leg 0, at the idle levels until the outputs are enabled.
    fn power_pwm(&mut self, timer: TimerId, pins: LegPins, config: &PowerPwmConfig) -> Result<SimulatedPowerPwm, ConfigError> {
        let kind = PeripheralKind::PowerTimer;
        if timer.kind() != kind {
            return Err(ConfigError::NoSuchInstance { kind, index: timer.index() });
        }
        let description = self.description();
        description.check_instance(kind, timer.index())?;
        for pin in [pins.high, pins.low] {
            description.check(pin, PinFunction::Output)?;
        }
        let (handle, counter) = (self.pwm_timer(timer), description.clocks.power_timer);
        handle.ask(|made| SimulatedPowerPwm::check(made, counter, config))?;
        self.claim(Claim::Timer(timer), "a power PWM")?;
        let mut pwm = SimulatedPowerPwm { handle, timer, counter, config: *config, legs: Vec::new() };
        pwm.configure();
        pwm.add_leg(self, pins)?;
        Ok(pwm)
    }
}

impl ProvidesBreakInput for Simulated {
    /// Watches the pin of `config`, which puts every leg of `pwm` to its idle levels. The firmware first waits for the solver
    /// to reach the instant of the call, so that a level already active trips the break here.
    fn break_input(&mut self, pwm: &mut SimulatedPowerPwm, config: &BreakConfig) -> Result<(), ConfigError> {
        self.description().check(config.pin, PinFunction::Input)?;
        self.claim(Claim::Pin(config.pin, PinFunction::Input), "a break input")?;
        self.clock().catch_up();
        let clock = pwm.handle.clock();
        let filter = clock.ticks(Duration::nanoseconds(u64::from(config.filter_ns)));
        pwm.handle.change(|timer| timer.watch_break(BreakPad { pad: PadIndex::of(config.pin), active: config.active, filter }));
        clock.call(CallKind::Register);
        Ok(())
    }
}
