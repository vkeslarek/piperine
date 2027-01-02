//! What a firmware depends on to run on more than one chip: the `embedded-hal` family, re-exported, and the traits and
//! configuration types that family leaves out.
//!
//! A firmware is a function generic over a `Chip` and the capabilities it uses (`ProvidesGpio`, `ProvidesI2c`, …). The
//! simulator is one `Chip`; a support crate gives a real one. The crate is `no_std`, a leaf (no crate of the tree), and
//! holds no code that runs on a chip: traits, plain data, and the conformance suite.
//!
//! Module map: `chip` (the trait `Chip` and one capability trait per peripheral); `asynch` (the same for a driver whose
//! async form is another type); `configuration` (units and the types every configuration shares); `configuration_error`
//! (why a peripheral was refused); `bus` (I2C, SPI, UART, CAN: pins and configuration); `adc`, `dac`, `power_pwm`,
//! `timer`, `capture`, `encoder`, `watchdog`, `calendar`, `random`, `interrupt` (the driver traits `embedded-hal` does not have, each
//! with its configuration); `description` (a chip as constant data); `conformance` (the suite a chip proves itself with).
//! Re-exported crates: `hal`, `hal_async`, `hal_nb`, `io`, `io_async`, `io_06`, `io_async_06`, `can`, `nb`.
//!
//! Data path: a `ChipDescription` → the wiring of a board as constants (`PinId`, `AdcPin`, `TimerId`, …) → with a
//! configuration (`PowerPwmConfig`, …), a method of a capability (`ProvidesPowerPwm`), which gives a driver or a
//! `ConfigError` → the firmware, which uses the driver through its trait (`PowerPwm`, or one of `embedded-hal`).

#![no_std]
#![deny(missing_docs)]

pub mod adc;
pub mod asynch;
pub mod bus;
pub mod calendar;
pub mod capture;
pub mod chip;
pub mod configuration;
pub mod configuration_error;
pub mod conformance;
pub mod dac;
pub mod description;
pub mod encoder;
pub mod interrupt;
pub mod power_pwm;
pub mod random;
pub mod timer;
pub mod watchdog;

/// `embedded-can`: a CAN controller and its frames.
pub use embedded_can as can;
/// `embedded-hal` 1.0: pins, delays, I2C, SPI and PWM.
pub use embedded_hal as hal;
/// `embedded-hal-async`: the async forms of `hal`.
pub use embedded_hal_async as hal_async;
/// `embedded-hal-nb`: the polled forms of a serial line and of SPI.
pub use embedded_hal_nb as hal_nb;
/// `embedded-io` 0.7: byte streams.
pub use embedded_io as io;
/// `embedded-io` 0.6, which drivers still ask for.
pub use embedded_io_06 as io_06;
/// `embedded-io-async` 0.7.
pub use embedded_io_async as io_async;
/// `embedded-io-async` 0.6, which drivers still ask for.
pub use embedded_io_async_06 as io_async_06;
/// `nb`, the result of a polled call.
pub use nb;

pub use chip::{
    Chip, ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesBreakInput, ProvidesCalendar, ProvidesCan, ProvidesCapture, ProvidesDac,
    ProvidesEncoder, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesPwm, ProvidesRandom, ProvidesSpi, ProvidesTimer,
    ProvidesTriggeredAdc, ProvidesUart, ProvidesWatchdog,
};
pub use configuration::{Duration, Edge, Hertz, Level, Pull, PwmConfig};
pub use configuration_error::{ConfigError, ConfigQuantity, NativeErrorCode};
pub use description::{AdcPin, BusId, ChipDescription, DacPin, PeripheralKind, PinFunction, PinId, PortId, TimerId};
pub use interrupt::InterruptSource;
