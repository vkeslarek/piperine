//! A PWM channel: an output of a timer.

use std::fmt;

use piperine_embedded::chip::ProvidesPwm;
use piperine_embedded::configuration::PwmConfig;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{PinId, TimerId};
use piperine_embedded::hal::pwm::{Error, ErrorKind, ErrorType, SetDutyCycle};

use crate::drivers::DriverHandle;
use crate::peripherals::pwm_timer::PwmTimer;
use crate::simulated::Simulated;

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

/// One output of a timer: a channel, or a leg of a power PWM.
pub struct SimulatedPwm;

impl SimulatedPwm {
    /// The output `output` of the timer of `handle`.
    pub fn over(_handle: DriverHandle<PwmTimer>, _output: usize) -> SimulatedPwm {
        panic!("not built yet (mcu-toolkit T30): a PWM channel")
    }

    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<PwmTimer> {
        panic!("not built yet (mcu-toolkit T30): the timer of a PWM channel")
    }
}

impl ErrorType for SimulatedPwm {
    type Error = DutyOutOfRange;
}

impl SetDutyCycle for SimulatedPwm {
    /// The counts of a period.
    fn max_duty_cycle(&self) -> u16 {
        panic!("not built yet (mcu-toolkit T30): the counts of a PWM channel")
    }

    /// Sets the duty, in counts, at the update point of the timer.
    fn set_duty_cycle(&mut self, _duty: u16) -> Result<(), DutyOutOfRange> {
        panic!("not built yet (mcu-toolkit T30): the duty of a PWM channel")
    }
}

impl ProvidesPwm for Simulated {
    type Pwm = SimulatedPwm;

    /// Takes `pin` as a channel of `timer`, at duty 0.
    fn pwm(&mut self, _timer: TimerId, _pin: PinId, _config: &PwmConfig) -> Result<SimulatedPwm, ConfigError> {
        panic!("not built yet (mcu-toolkit T30): a PWM channel")
    }
}
