//! The pins and the configuration of the serial buses: I2C, SPI, UART and CAN. Their driver traits are those of the
//! `embedded-hal` family.

use embedded_hal::spi::{MODE_0, Mode};

use crate::configuration::Hertz;
use crate::description::{BusId, PinId, PortId};

/// An I2C bus and its two open-drain pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct I2cPins {
    /// The bus.
    pub bus: BusId,
    /// The data line.
    pub sda: PinId,
    /// The clock line.
    pub scl: PinId,
}

/// The configuration of an I2C controller: 100 kHz unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct I2cConfig {
    /// The frequency of the clock line.
    pub frequency: Hertz,
    /// How long, in microseconds, the clock line may be held low before the transaction fails.
    pub timeout_us: u32,
}

impl Default for I2cConfig {
    fn default() -> I2cConfig {
        I2cConfig { frequency: Hertz::kilo(100), timeout_us: 25_000 }
    }
}

impl I2cConfig {
    /// This configuration at `frequency`.
    pub const fn with_frequency(mut self, frequency: Hertz) -> I2cConfig {
        self.frequency = frequency;
        self
    }

    /// This configuration with a timeout of `microseconds` for a clock held low.
    pub const fn with_timeout_us(mut self, microseconds: u32) -> I2cConfig {
        self.timeout_us = microseconds;
        self
    }
}

/// An SPI bus and its pins. The chip select is not one of them: it belongs to a device of the bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpiPins {
    /// The bus.
    pub bus: BusId,
    /// The clock.
    pub sck: PinId,
    /// The data from the controller; `None` for a bus that only reads.
    pub mosi: Option<PinId>,
    /// The data to the controller; `None` for a bus that only writes.
    pub miso: Option<PinId>,
}

/// Which bit of a word goes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BitOrder {
    /// The most significant.
    #[default]
    MostSignificantFirst,
    /// The least significant.
    LeastSignificantFirst,
}

/// The configuration of an SPI controller: 1 MHz, mode 0, the most significant bit first unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SpiConfig {
    /// The frequency of the clock.
    pub frequency: Hertz,
    /// The clock's polarity and phase.
    pub mode: Mode,
    /// Which bit goes first.
    pub bit_order: BitOrder,
}

impl Default for SpiConfig {
    fn default() -> SpiConfig {
        SpiConfig { frequency: Hertz::mega(1), mode: MODE_0, bit_order: BitOrder::MostSignificantFirst }
    }
}

impl SpiConfig {
    /// This configuration at `frequency`.
    pub const fn with_frequency(mut self, frequency: Hertz) -> SpiConfig {
        self.frequency = frequency;
        self
    }

    /// This configuration in `mode`.
    pub const fn with_mode(mut self, mode: Mode) -> SpiConfig {
        self.mode = mode;
        self
    }

    /// This configuration with `bit_order`.
    pub const fn with_bit_order(mut self, bit_order: BitOrder) -> SpiConfig {
        self.bit_order = bit_order;
        self
    }
}

/// A serial port and its two pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UartPins {
    /// The port.
    pub port: PortId,
    /// The line this chip sends on.
    pub tx: PinId,
    /// The line this chip receives on.
    pub rx: PinId,
}

/// The parity bit of a serial frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Parity {
    /// None.
    #[default]
    None,
    /// The ones of the data and the parity bit are even.
    Even,
    /// The ones of the data and the parity bit are odd.
    Odd,
}

/// The stop bits of a serial frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopBits {
    /// One.
    #[default]
    One,
    /// Two.
    Two,
}

/// The configuration of a serial port: 115200 baud, eight data bits, no parity, one stop bit and a receive buffer of 128
/// bytes unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UartConfig {
    /// The bits per second.
    pub baud: u32,
    /// The data bits of a frame, 5 to 8.
    pub data_bits: u8,
    /// The parity bit.
    pub parity: Parity,
    /// The stop bits.
    pub stop_bits: StopBits,
    /// The bytes received that wait for the firmware; one more is an overrun.
    pub receive_buffer: usize,
}

impl Default for UartConfig {
    fn default() -> UartConfig {
        UartConfig { baud: 115_200, data_bits: 8, parity: Parity::None, stop_bits: StopBits::One, receive_buffer: 128 }
    }
}

impl UartConfig {
    /// This configuration at `baud` bits per second.
    pub const fn with_baud(mut self, baud: u32) -> UartConfig {
        self.baud = baud;
        self
    }

    /// This configuration with `data_bits` data bits.
    pub const fn with_data_bits(mut self, data_bits: u8) -> UartConfig {
        self.data_bits = data_bits;
        self
    }

    /// This configuration with `parity`.
    pub const fn with_parity(mut self, parity: Parity) -> UartConfig {
        self.parity = parity;
        self
    }

    /// This configuration with `stop_bits`.
    pub const fn with_stop_bits(mut self, stop_bits: StopBits) -> UartConfig {
        self.stop_bits = stop_bits;
        self
    }

    /// This configuration with a receive buffer of `bytes`.
    pub const fn with_receive_buffer(mut self, bytes: usize) -> UartConfig {
        self.receive_buffer = bytes;
        self
    }
}

/// A CAN controller and its two pins, which go to a transceiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanPins {
    /// The controller.
    pub port: PortId,
    /// The line to the transceiver.
    pub tx: PinId,
    /// The line from the transceiver.
    pub rx: PinId,
}

/// The configuration of a CAN controller: 500 kbit/s, each bit sampled at 80 % unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CanConfig {
    /// The bits per second.
    pub bit_rate: u32,
    /// Where in a bit it is sampled, in percent.
    pub sample_point_percent: u8,
}

impl Default for CanConfig {
    fn default() -> CanConfig {
        CanConfig { bit_rate: 500_000, sample_point_percent: 80 }
    }
}

impl CanConfig {
    /// This configuration at `bit_rate` bits per second.
    pub const fn with_bit_rate(mut self, bit_rate: u32) -> CanConfig {
        self.bit_rate = bit_rate;
        self
    }

    /// This configuration with each bit sampled at `percent` of it.
    pub const fn with_sample_point_percent(mut self, percent: u8) -> CanConfig {
        self.sample_point_percent = percent;
        self
    }
}
