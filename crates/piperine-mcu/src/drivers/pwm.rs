//! A PWM channel: an output of a timer.
//!
//! The channels of one timer share its counter, so they are in phase and have one frequency. A call acts at its instant and
//! then costs a register access.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use piperine_embedded::chip::{Chip, ProvidesPwm};
use piperine_embedded::configuration::PwmConfig;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{PeripheralKind, PinFunction, PinId, TimerId};
use piperine_embedded::hal::pwm::{Error, ErrorKind, ErrorType, SetDutyCycle};
use piperine_embedded::power_pwm::{Alignment, UpdatePoint};

use crate::drivers::DriverHandle;
use crate::peripheral::{PadIndex, PadMask, Peripheral};
use crate::peripherals::pwm_timer::{PwmOutput, PwmTimer, PwmTiming};
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// A duty over the counts of a period; the channel kept its duty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DutyOutOfRange {
    /// The duty.
    pub duty: u16,
    /// The counts of a period.
    pub max_duty: u16,
}

impl fmt::Display for DutyOutOfRange {
    /// Names the duty and the range.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the duty {} is out of the range 0..={}", self.duty, self.max_duty)
    }
}

impl Error for DutyOutOfRange {
    /// No kind of `embedded-hal` says it.
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}

impl<P: Peripheral> DriverHandle<P> {
    /// Waits, with no time passing for the firmware, until the solver has reached the firmware time: the levels a peripheral
    /// reads next are then those of this instant, not of the last meeting.
    pub(crate) fn meet_solver(&self) {
        let mut has_met = false;
        self.clock().block_until(Some(self.clock().now()), PadMask::NONE, &mut |_| std::mem::replace(&mut has_met, true));
    }
}

/// One output of a timer: a channel, or a leg of a power PWM.
pub struct SimulatedPwm {
    /// The timer.
    handle: DriverHandle<PwmTimer>,
    /// The output of the timer.
    output: usize,
}

impl SimulatedPwm {
    /// The output `output` of the timer of `handle`.
    pub fn over(handle: DriverHandle<PwmTimer>, output: usize) -> SimulatedPwm {
        SimulatedPwm { handle, output }
    }

    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<PwmTimer> {
        &self.handle
    }
}

impl ErrorType for SimulatedPwm {
    type Error = DutyOutOfRange;
}

impl SetDutyCycle for SimulatedPwm {
    /// The counts of a period, which always fit: the timer has a prescaler, or refuses the frequency.
    fn max_duty_cycle(&self) -> u16 {
        let counts = self.handle.ask(|timer| timer.period_counts());
        u16::try_from(counts).unwrap_or_else(|_| panic!("a period of {counts} counts is over the 65535 of a duty"))
    }

    /// Sets the duty, in counts, at the update point of the timer.
    fn set_duty_cycle(&mut self, duty: u16) -> Result<(), DutyOutOfRange> {
        let max_duty = self.max_duty_cycle();
        if duty > max_duty {
            return Err(DutyOutOfRange { duty, max_duty });
        }
        self.handle.change(|timer| timer.set_duty(self.output, u32::from(duty)));
        self.handle.clock().call(CallKind::Register);
        Ok(())
    }
}

/// Whether the PWM channels have taken a timer, which every channel of it after the first shares.
#[derive(Debug, Default)]
struct ChannelTimer {
    /// Whether the timer was claimed for them.
    is_taken: bool,
}

impl Simulated {
    /// The counter behind the PWM of `timer`, made at the first call and stopped until it is configured. The converter that a
    /// PWM triggers finds it here too. Its place among the shared peripherals is `k` for timer `k`, and the chip's number of
    /// timers plus `k` for power timer `k`.
    pub fn pwm_timer(&mut self, timer: TimerId) -> DriverHandle<PwmTimer> {
        let description = self.description();
        let (counter, place) = match timer.kind() {
            PeripheralKind::PowerTimer => (description.clocks.power_timer, description.peripherals.timers + timer.index()),
            _ => (description.clocks.timer, timer.index()),
        };
        let resolution = self.clock().timing().resolution;
        let peripheral = self.shared_peripheral(place, || PwmTimer::new(timer, counter, resolution));
        DriverHandle::new(self.clock(), peripheral)
    }

    /// Takes `timer` for the PWM channels, unless a channel before has.
    fn claim_channel_timer(&mut self, timer: TimerId) -> Result<(), ConfigError> {
        let channels = self.shared(timer.index(), |_| Rc::new(RefCell::new(ChannelTimer::default())));
        if !channels.borrow().is_taken {
            self.claim(Claim::Timer(timer), "the PWM channels")?;
            channels.borrow_mut().is_taken = true;
        }
        Ok(())
    }
}

impl ProvidesPwm for Simulated {
    type Pwm = SimulatedPwm;

    /// Takes `pin` as a channel of `timer`, at duty 0. A frequency other than that of the timer's channels is refused: they
    /// share its counter.
    fn pwm(&mut self, timer: TimerId, pin: PinId, config: &PwmConfig) -> Result<SimulatedPwm, ConfigError> {
        let kind = PeripheralKind::Timer;
        if timer.kind() != kind {
            return Err(ConfigError::NoSuchInstance { kind, index: timer.index() });
        }
        let description = self.description();
        description.check_instance(kind, timer.index())?;
        description.check(pin, PinFunction::Output)?;
        let handle = self.pwm_timer(timer);
        handle.ask(|counter| counter.check_frequency(config.frequency))?;
        let timing = PwmTiming { frequency: config.frequency, alignment: Alignment::Edge, update: UpdatePoint::PeriodStart };
        let running = handle.ask(|counter| counter.timing());
        if running.is_some_and(|running| running != timing) {
            return Err(ConfigError::AlreadyTaken { kind, index: timer.index() });
        }
        self.claim_channel_timer(timer)?;
        self.claim(Claim::Pin(pin, PinFunction::Output), "a PWM channel")?;
        let output = handle.change(|counter| {
            if running.is_none() {
                counter.configure(timing);
            }
            counter.add(PwmOutput::Single(PadIndex::of(pin)))
        });
        handle.clock().call(CallKind::Register);
        Ok(SimulatedPwm::over(handle, output))
    }
}
