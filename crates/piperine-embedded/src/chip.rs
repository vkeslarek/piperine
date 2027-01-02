//! `Chip`, a microcontroller as a firmware sees it, and one capability trait per peripheral.
//!
//! Every capability has one form: an associated driver type bound by the driver's trait, and one method that takes the
//! instance and the pins (values, checked against the description) with a configuration, and gives the driver or a
//! `ConfigError`. A chip without a peripheral does not implement its capability, so a firmware that asks for it does not
//! build for that chip.

use crate::adc::{AdcConfig, AdcSequence, OneShot, SampleStream, TriggeredAdc};
use crate::bus::{CanConfig, CanPins, I2cConfig, I2cPins, SpiConfig, SpiPins, UartConfig, UartPins};
use crate::calendar::Calendar;
use crate::capture::{CaptureConfig, EdgeCapture};
use crate::configuration::{Duration, Hertz, Level, Pull, PwmConfig};
use crate::configuration_error::ConfigError;
use crate::dac::{AnalogOutput, DacConfig};
use crate::description::{AdcPin, ChipDescription, DacPin, PinId, TimerId};
use crate::encoder::{EncoderConfig, EncoderPins, QuadratureEncoder};
use crate::interrupt::InterruptTable;
use crate::power_pwm::{BreakConfig, BreakInput, LegPins, PowerPwm, PowerPwmConfig, TriggerSource};
use crate::random::RandomSource;
use crate::timer::PeriodicTimer;
use crate::watchdog::Watchdog;

/// A microcontroller as a firmware sees it. A backend has one type that implements it.
pub trait Chip: Sized + 'static {
    /// The backend's own peripherals, for what this crate does not cover (the escape hatch).
    type Native;
    /// A delay that is the chip's. A firmware that awaits a delay asks for `Chip<Delay: hal_async::delay::DelayNs>`.
    type Delay: embedded_hal::delay::DelayNs;

    /// What the chip is: its pins and their functions, its peripherals, clocks, limits and costs.
    fn description(&self) -> &'static ChipDescription;

    /// A delay handle; a firmware may take as many as it needs.
    fn delay(&mut self) -> Self::Delay;

    /// Microseconds since the firmware started.
    fn uptime_us(&self) -> u64;

    /// Declares that the code just run takes this long on the chip. The simulator advances its clock by it; a chip, where
    /// the time has already passed, does nothing.
    fn spend_us(&mut self, _microseconds: u32) {}

    /// The backend's own peripherals that this crate has not taken. Code that uses it names the chip.
    fn native(&mut self) -> &mut Self::Native;
}

/// A chip with digital pins.
pub trait ProvidesGpio: Chip {
    /// A digital input.
    type Input: embedded_hal::digital::InputPin;
    /// A push-pull output.
    type Output: embedded_hal::digital::StatefulOutputPin;
    /// An open-drain pin: driven low, or released and read.
    type OpenDrain: embedded_hal::digital::InputPin + embedded_hal::digital::OutputPin;

    /// Takes `pin` as an input with `pull`.
    fn input(&mut self, pin: PinId, pull: Pull) -> Result<Self::Input, ConfigError>;

    /// Takes `pin` as a push-pull output that starts at `initial`.
    fn output(&mut self, pin: PinId, initial: Level) -> Result<Self::Output, ConfigError>;

    /// Takes `pin` as an open-drain pin, released, with `pull`.
    fn open_drain(&mut self, pin: PinId, pull: Pull) -> Result<Self::OpenDrain, ConfigError>;
}

/// A chip with an I2C controller.
pub trait ProvidesI2c: Chip {
    /// The controller.
    type I2c: embedded_hal::i2c::I2c;

    /// Takes the bus and the two open-drain pins of `pins`.
    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<Self::I2c, ConfigError>;
}

/// A chip with an SPI controller.
pub trait ProvidesSpi: Chip {
    /// The bus; a chip select and a delay make a device of it.
    type Spi: embedded_hal::spi::SpiBus;

    /// Takes the bus and the pins of `pins`.
    fn spi(&mut self, pins: SpiPins, config: &SpiConfig) -> Result<Self::Spi, ConfigError>;
}

/// A chip with a serial port.
pub trait ProvidesUart: Chip {
    /// The port. The kind of its error for a fault of the line (a wrong stop bit or parity, a byte lost to a full buffer) is
    /// `Other`, and the error names the fault in its `Debug` and `Display`.
    type Uart: embedded_io::Read + embedded_io::Write + embedded_io::ReadReady + embedded_io::WriteReady;

    /// Takes the port and the pins of `pins`.
    fn uart(&mut self, pins: UartPins, config: &UartConfig) -> Result<Self::Uart, ConfigError>;
}

/// A chip with a CAN controller.
pub trait ProvidesCan: Chip {
    /// The controller.
    type Can: embedded_can::blocking::Can + embedded_can::nb::Can;

    /// Takes the controller and the pins of `pins`.
    fn can(&mut self, pins: CanPins, config: &CanConfig) -> Result<Self::Can, ConfigError>;
}

/// A chip with PWM channels.
pub trait ProvidesPwm: Chip {
    /// One channel.
    type Pwm: embedded_hal::pwm::SetDutyCycle;

    /// Takes `pin` as a channel of `timer`, at duty 0. The channels of one timer share its frequency and its phase.
    fn pwm(&mut self, timer: TimerId, pin: PinId, config: &PwmConfig) -> Result<Self::Pwm, ConfigError>;
}

/// A chip with a PWM for power stages: complementary pairs with a dead time.
pub trait ProvidesPowerPwm: Chip {
    /// The modulator.
    type PowerPwm: PowerPwm;

    /// Takes `timer` and the pair of pins `pins` as its leg 0, its outputs at their idle levels until they are enabled.
    fn power_pwm(&mut self, timer: TimerId, pins: LegPins, config: &PowerPwmConfig) -> Result<Self::PowerPwm, ConfigError>;
}

/// A chip whose power PWM has a break input.
pub trait ProvidesBreakInput: ProvidesPowerPwm<PowerPwm: BreakInput> {
    /// Watches a pin that puts every leg of `pwm` to its idle levels with no help of the firmware.
    fn break_input(&mut self, pwm: &mut Self::PowerPwm, config: &BreakConfig) -> Result<(), ConfigError>;
}

/// A chip whose ADC converts on demand.
pub trait ProvidesAdc: Chip {
    /// One input.
    type Adc: OneShot;

    /// Takes the channel of `pin`.
    fn adc(&mut self, pin: AdcPin, config: &AdcConfig) -> Result<Self::Adc, ConfigError>;
}

/// A chip whose ADC converts several channels in one request.
pub trait ProvidesAdcSequence: Chip {
    /// The channels, in the order given.
    type Sequence: AdcSequence;

    /// Takes the channels of `pins`.
    fn adc_sequence(&mut self, pins: &[AdcPin], config: &AdcConfig) -> Result<Self::Sequence, ConfigError>;
}

/// A chip whose ADC starts a conversion at a hardware event.
pub trait ProvidesTriggeredAdc: Chip {
    /// One input.
    type Triggered: TriggeredAdc;

    /// Takes the channel of `pin`; each event of `source` starts a conversion.
    fn triggered_adc(&mut self, pin: AdcPin, source: TriggerSource, config: &AdcConfig) -> Result<Self::Triggered, ConfigError>;
}

/// A chip whose ADC converts at a fixed rate into a buffer.
pub trait ProvidesAdcStream: Chip {
    /// The stream.
    type Stream: SampleStream;

    /// Takes the channels of `pins`, each converted `rate` times a second.
    fn adc_stream(&mut self, pins: &[AdcPin], rate: Hertz, config: &AdcConfig) -> Result<Self::Stream, ConfigError>;
}

/// A chip with a DAC.
pub trait ProvidesDac: Chip {
    /// One output.
    type Dac: AnalogOutput;

    /// Takes the channel of `pin`, at code 0.
    fn dac(&mut self, pin: DacPin, config: &DacConfig) -> Result<Self::Dac, ConfigError>;
}

/// A chip with periodic timers.
pub trait ProvidesTimer: Chip {
    /// The timer.
    type Timer: PeriodicTimer;

    /// Takes `timer` and starts it with `period`.
    fn timer(&mut self, timer: TimerId, period: Duration) -> Result<Self::Timer, ConfigError>;
}

/// A chip whose timers latch their count at an edge of a pin.
pub trait ProvidesCapture: Chip {
    /// The channel.
    type Capture: EdgeCapture;

    /// Takes `timer` and `pin`.
    fn capture(&mut self, timer: TimerId, pin: PinId, config: &CaptureConfig) -> Result<Self::Capture, ConfigError>;
}

/// A chip whose timers count a quadrature encoder.
pub trait ProvidesEncoder: Chip {
    /// The counter.
    type Encoder: QuadratureEncoder;

    /// Takes `timer` and the two inputs of `pins`.
    fn encoder(&mut self, timer: TimerId, pins: EncoderPins, config: &EncoderConfig) -> Result<Self::Encoder, ConfigError>;
}

/// A chip with a watchdog.
pub trait ProvidesWatchdog: Chip {
    /// The watchdog.
    type Watchdog: Watchdog;

    /// Starts the watchdog; it resets the firmware when it is not fed within `timeout`.
    fn watchdog(&mut self, timeout: Duration) -> Result<Self::Watchdog, ConfigError>;
}

/// A chip that keeps the calendar time.
pub trait ProvidesCalendar: Chip {
    /// The calendar.
    type Calendar: Calendar;

    /// Takes the calendar.
    fn calendar(&mut self) -> Result<Self::Calendar, ConfigError>;
}

/// A chip with a source of random bytes.
pub trait ProvidesRandom: Chip {
    /// The source.
    type Random: RandomSource;

    /// Takes the source.
    fn random(&mut self) -> Result<Self::Random, ConfigError>;
}

/// A chip whose interrupts call a function of the firmware.
pub trait ProvidesInterrupts: Chip {
    /// The table of handlers.
    type Interrupts: InterruptTable;

    /// The table.
    fn interrupts(&mut self) -> &mut Self::Interrupts;
}
