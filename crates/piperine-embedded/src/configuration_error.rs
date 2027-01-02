//! `ConfigError`: why a capability refused a peripheral. The simulator and a chip refuse the same things by the same
//! values, since both read the same `ChipDescription`.

use core::fmt;

use crate::adc::Reference;
use crate::description::{PeripheralKind, PinFunction, PinId};

/// Why a peripheral was not made. Each variant names the value refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigError {
    /// The chip has no such pin.
    NoSuchPin {
        /// The pin.
        pin: PinId,
    },
    /// The pin cannot carry the function.
    PinCannot {
        /// The pin.
        pin: PinId,
        /// The function asked of it.
        function: PinFunction,
    },
    /// A pull was asked of a pin with no pull resistor.
    NoPull {
        /// The pin.
        pin: PinId,
    },
    /// The chip has no such instance.
    NoSuchInstance {
        /// The kind of peripheral.
        kind: PeripheralKind,
        /// The instance asked for.
        index: u8,
    },
    /// The instance is in use.
    AlreadyTaken {
        /// The kind of peripheral.
        kind: PeripheralKind,
        /// The instance asked for.
        index: u8,
    },
    /// A value the chip, or the simulator's resolution, cannot give.
    OutOfRange {
        /// The quantity.
        what: ConfigQuantity,
        /// The value asked for, in the quantity's unit.
        asked: u64,
        /// The nearest value accepted.
        limit: u64,
    },
    /// The converter's reference is wired otherwise.
    ReferenceCannot {
        /// The reference asked for.
        asked: Reference,
        /// The reference the package wires.
        wired: Reference,
    },
    /// The backend's own refusal.
    Native(NativeErrorCode),
}

/// The code of a refusal of the backend's own HAL, for its author's eyes: the support crate says what each one means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeErrorCode(pub u32);

/// The quantity a configuration asked too much or too little of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigQuantity {
    /// A frequency, in hertz.
    Frequency,
    /// A baud rate or a bit rate, in bits per second.
    BitRate,
    /// A period, in nanoseconds.
    Period,
    /// A dead time, in nanoseconds.
    DeadTime,
    /// A converter's resolution, in bits.
    ResolutionBits,
    /// An ADC's sample time, in nanoseconds.
    SampleTime,
    /// An ADC's rate, in conversions per second.
    SampleRate,
    /// The length of a word, in bits.
    DataBits,
    /// The point of a bit where it is sampled, in percent.
    SamplePoint,
    /// The channels of one request.
    ChannelCount,
    /// The depth of a buffer, in elements.
    BufferLength,
    /// A clock divider.
    Prescale,
}

impl ConfigQuantity {
    /// What a message calls it, with its unit.
    pub const fn name(self) -> &'static str {
        match self {
            ConfigQuantity::Frequency => "frequency (Hz)",
            ConfigQuantity::BitRate => "bit rate (bit/s)",
            ConfigQuantity::Period => "period (ns)",
            ConfigQuantity::DeadTime => "dead time (ns)",
            ConfigQuantity::ResolutionBits => "resolution (bits)",
            ConfigQuantity::SampleTime => "sample time (ns)",
            ConfigQuantity::SampleRate => "sample rate (conversions/s)",
            ConfigQuantity::DataBits => "word length (bits)",
            ConfigQuantity::SamplePoint => "sample point (%)",
            ConfigQuantity::ChannelCount => "number of channels",
            ConfigQuantity::BufferLength => "buffer length",
            ConfigQuantity::Prescale => "prescale",
        }
    }
}

impl fmt::Display for ConfigError {
    /// Names what was refused and the limit it met.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::NoSuchPin { pin } => write!(formatter, "the chip has no pin {}", pin.0),
            ConfigError::PinCannot { pin, function } => write!(formatter, "pin {} cannot be {}", pin.0, function.name()),
            ConfigError::NoPull { pin } => write!(formatter, "pin {} has no pull resistor", pin.0),
            ConfigError::NoSuchInstance { kind, index } => write!(formatter, "the chip has no {} {index}", kind.name()),
            ConfigError::AlreadyTaken { kind, index } => write!(formatter, "{} {index} is already taken", kind.name()),
            ConfigError::OutOfRange { what, asked, limit } => write!(formatter, "{} {asked} is out of range, the limit is {limit}", what.name()),
            ConfigError::ReferenceCannot { asked, wired } => write!(formatter, "the converter's reference is {wired:?}, not {asked:?}"),
            ConfigError::Native(code) => write!(formatter, "the chip's HAL refused with code {}", code.0),
        }
    }
}

impl core::error::Error for ConfigError {}
