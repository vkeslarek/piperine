//! The capabilities whose driver has an async form: they mirror those of `chip`, as `embedded-hal-async` mirrors
//! `embedded-hal`, since the blocking and the async driver of one peripheral are often different types.
//!
//! A firmware names one of the two for a peripheral, never both: the methods have the same names. A delay needs none of
//! these: an async firmware asks for `Chip<Delay: hal_async::delay::DelayNs>`.

use crate::adc::{AdcConfig, AsyncOneShot};
use crate::bus::{I2cConfig, I2cPins, SpiConfig, SpiPins, UartConfig, UartPins};
use crate::chip::Chip;
use crate::configuration::{Level, Pull};
use crate::configuration_error::ConfigError;
use crate::description::{AdcPin, PinId};

/// A chip whose inputs can be awaited.
pub trait ProvidesAsyncGpio: Chip {
    /// An input whose levels and edges are awaited.
    type Input: embedded_hal::digital::InputPin + embedded_hal_async::digital::Wait;
    /// A push-pull output; a write never waits.
    type Output: embedded_hal::digital::StatefulOutputPin;

    /// Takes `pin` as an input with `pull`.
    fn input(&mut self, pin: PinId, pull: Pull) -> Result<Self::Input, ConfigError>;

    /// Takes `pin` as a push-pull output that starts at `initial`.
    fn output(&mut self, pin: PinId, initial: Level) -> Result<Self::Output, ConfigError>;
}

/// A chip whose I2C controller is awaited.
pub trait ProvidesAsyncI2c: Chip {
    /// The controller.
    type I2c: embedded_hal_async::i2c::I2c;

    /// Takes the bus and the two open-drain pins of `pins`.
    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<Self::I2c, ConfigError>;
}

/// A chip whose SPI controller is awaited.
pub trait ProvidesAsyncSpi: Chip {
    /// The bus.
    type Spi: embedded_hal_async::spi::SpiBus;

    /// Takes the bus and the pins of `pins`.
    fn spi(&mut self, pins: SpiPins, config: &SpiConfig) -> Result<Self::Spi, ConfigError>;
}

/// A chip whose serial port is awaited.
pub trait ProvidesAsyncUart: Chip {
    /// The port.
    type Uart: embedded_io_async::Read + embedded_io_async::Write;

    /// Takes the port and the pins of `pins`.
    fn uart(&mut self, pins: UartPins, config: &UartConfig) -> Result<Self::Uart, ConfigError>;
}

/// A chip whose ADC is awaited.
pub trait ProvidesAsyncAdc: Chip {
    /// One input.
    type Adc: AsyncOneShot;

    /// Takes the channel of `pin`.
    fn adc(&mut self, pin: AdcPin, config: &AdcConfig) -> Result<Self::Adc, ConfigError>;
}
