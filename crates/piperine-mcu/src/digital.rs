//! The digital pins of the generic MCU over `embedded-hal` 1.0: an output, an input, and a flexible pin that
//! switches between them.
//!
//! Each handle is owned (it holds the firmware's clock, not a borrow of `Mcu`), so it moves into an
//! `embedded-hal` driver. A pad's direction is its drive code alone:
//!
//! | Handle state | drive | pull |
//! | --- | --- | --- |
//! | `OutputPin` low / high | 0 / 1 | none |
//! | `InputPin` floating, up, down | 2 | 0 / 1 / 2 |
//! | `FlexPin` released, or open drain at high | 2 | as set |
//! | `FlexPin` output low / high | 0 / 1 | as set |
//! | `FlexPin` open drain at low | 0 | as set |
//!
//! Every method that writes or reads the pad is a HAL call: it acts at the firmware's time and costs
//! `call_cost`. `is_set_high` and `is_set_low` read the handle's own state and cost nothing.

use std::fmt;
use std::rc::Rc;

use embedded_hal::digital::{self, ErrorKind, ErrorType};

use crate::clock::FirmwareClock;
use crate::link::Effect;

/// The drive code of a pad driven low.
const DRIVE_LOW: u8 = 0;
/// The drive code of a pad driven high.
const DRIVE_HIGH: u8 = 1;
/// The drive code of a released pad.
const DRIVE_RELEASED: u8 = 2;
/// The level code of a pad that reads low.
const LEVEL_LOW: u8 = 0;
/// The level code of a pad that reads high.
const LEVEL_HIGH: u8 = 1;
/// The level code of a pad whose level is unknown (X or Z).
const LEVEL_UNKNOWN: u8 = 2;

/// The pull of an input pad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pull {
    /// No pull: the pad floats when nothing drives it.
    #[default]
    Floating,
    /// A resistor to `vdd`.
    Up,
    /// A resistor to `vss`.
    Down,
}

impl Pull {
    /// The pull code of the core's port: 0 none, 1 up, 2 down.
    pub fn code(self) -> u8 {
        match self {
            Pull::Floating => 0,
            Pull::Up => 1,
            Pull::Down => 2,
        }
    }
}

/// Why a digital read gave no level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinError {
    /// The pad's resolved level is X or Z: neither low nor high.
    Unknown {
        /// The pad read.
        pin: usize,
    },
}

impl fmt::Display for PinError {
    /// Names the pad.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PinError::Unknown { pin } => write!(formatter, "the level of GPIO {pin} is unknown (X or Z)"),
        }
    }
}

impl digital::Error for PinError {
    /// `ErrorKind::Other`: `embedded-hal` names no kind for an unknown level.
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}

/// One pad and the clock of its firmware, shared by every digital handle.
struct Pad {
    /// The pad's index.
    pin: usize,
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
}

impl Pad {
    /// Writes the drive code `mode` at the call's instant.
    fn drive(&self, mode: u8) {
        let pin = self.pin;
        self.clock.write(|at| [Effect::Drive { pin, mode, at }]);
    }

    /// Releases the pad and sets its pull, in one call.
    fn release_with(&self, pull: Pull) {
        let pin = self.pin;
        self.clock.write(|at| [Effect::Drive { pin, mode: DRIVE_RELEASED, at }, Effect::Pull { pin, pull: pull.code(), at }]);
    }

    /// Reads the pad: high, low, or `PinError::Unknown`.
    fn is_high(&self) -> Result<bool, PinError> {
        match self.clock.read_level(self.pin) {
            LEVEL_LOW => Ok(false),
            LEVEL_HIGH => Ok(true),
            LEVEL_UNKNOWN => Err(PinError::Unknown { pin: self.pin }),
            code => panic!("GPIO {} reads the level code {code}; the codes are 0, 1 and 2", self.pin),
        }
    }
}

/// A pad driven by the firmware: push-pull, low when taken.
pub struct OutputPin {
    /// The pad.
    pad: Pad,
    /// The level last set.
    high: bool,
}

impl OutputPin {
    /// Takes pad `pin` as an output and drives it low (one call).
    pub(crate) fn taken(pin: usize, clock: Rc<FirmwareClock>) -> OutputPin {
        let output = OutputPin { pad: Pad { pin, clock }, high: false };
        output.pad.drive(DRIVE_LOW);
        output
    }
}

impl ErrorType for OutputPin {
    /// A read or a write of a pad.
    type Error = PinError;
}

impl digital::OutputPin for OutputPin {
    /// Drives the pad low.
    fn set_low(&mut self) -> Result<(), PinError> {
        self.high = false;
        self.pad.drive(DRIVE_LOW);
        Ok(())
    }

    /// Drives the pad high.
    fn set_high(&mut self) -> Result<(), PinError> {
        self.high = true;
        self.pad.drive(DRIVE_HIGH);
        Ok(())
    }
}

impl digital::StatefulOutputPin for OutputPin {
    /// Whether the level last set is high; costs nothing.
    fn is_set_high(&mut self) -> Result<bool, PinError> {
        Ok(self.high)
    }

    /// Whether the level last set is low; costs nothing.
    fn is_set_low(&mut self) -> Result<bool, PinError> {
        Ok(!self.high)
    }
}

/// A released pad the firmware reads, with its pull.
pub struct InputPin {
    /// The pad.
    pad: Pad,
}

impl InputPin {
    /// Takes pad `pin` as an input: released, with `pull` (one call).
    pub(crate) fn taken(pin: usize, pull: Pull, clock: Rc<FirmwareClock>) -> InputPin {
        let input = InputPin { pad: Pad { pin, clock } };
        input.pad.release_with(pull);
        input
    }
}

impl ErrorType for InputPin {
    /// A read of a pad whose level is unknown.
    type Error = PinError;
}

impl digital::InputPin for InputPin {
    /// Whether the pad reads high; `PinError::Unknown` for X or Z.
    fn is_high(&mut self) -> Result<bool, PinError> {
        self.pad.is_high()
    }

    /// Whether the pad reads low; `PinError::Unknown` for X or Z.
    fn is_low(&mut self) -> Result<bool, PinError> {
        self.pad.is_high().map(|high| !high)
    }
}

/// What a `FlexPin` does with its pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlexMode {
    /// Released: an input, with its pull.
    Released,
    /// Push-pull: drives the level set.
    Output,
    /// Open drain: drives low, releases at high.
    OpenDrain,
}

/// A pad that switches between output, open drain, input and released; released with no pull when taken.
pub struct FlexPin {
    /// The pad.
    pad: Pad,
    /// What the pad does.
    mode: FlexMode,
    /// The level last set, driven while the pad is an output.
    high: bool,
}

impl FlexPin {
    /// Takes pad `pin` released with no pull, its reset state (one call, which writes nothing).
    pub(crate) fn taken(pin: usize, clock: Rc<FirmwareClock>) -> FlexPin {
        clock.call();
        FlexPin { pad: Pad { pin, clock }, mode: FlexMode::Released, high: false }
    }

    /// Makes the pad a push-pull output driving the level last set (low if none was).
    pub fn set_as_output(&mut self) {
        self.mode = FlexMode::Output;
        self.pad.drive(if self.high { DRIVE_HIGH } else { DRIVE_LOW });
    }

    /// Makes the pad an input: released, with `pull`.
    pub fn set_as_input(&mut self, pull: Pull) {
        self.mode = FlexMode::Released;
        self.pad.release_with(pull);
    }

    /// Makes the pad an open-drain output: driven low at low, released at high.
    pub fn set_as_open_drain(&mut self) {
        self.mode = FlexMode::OpenDrain;
        self.pad.drive(self.open_drain_code());
    }

    /// Releases the pad; its pull stays as set.
    pub fn release(&mut self) {
        self.mode = FlexMode::Released;
        self.pad.drive(DRIVE_RELEASED);
    }

    /// The drive code of the open-drain mode for the level last set.
    fn open_drain_code(&self) -> u8 {
        if self.high { DRIVE_RELEASED } else { DRIVE_LOW }
    }

    /// Sets the level: driven at once in output or open-drain mode, kept for later while released (still a call).
    fn set_level(&mut self, high: bool) {
        self.high = high;
        match self.mode {
            FlexMode::Output => self.pad.drive(if high { DRIVE_HIGH } else { DRIVE_LOW }),
            FlexMode::OpenDrain => self.pad.drive(self.open_drain_code()),
            FlexMode::Released => {
                self.pad.clock.call();
            }
        }
    }
}

impl ErrorType for FlexPin {
    /// A read of a pad whose level is unknown.
    type Error = PinError;
}

impl digital::OutputPin for FlexPin {
    /// Sets the level low.
    fn set_low(&mut self) -> Result<(), PinError> {
        self.set_level(false);
        Ok(())
    }

    /// Sets the level high.
    fn set_high(&mut self) -> Result<(), PinError> {
        self.set_level(true);
        Ok(())
    }
}

impl digital::StatefulOutputPin for FlexPin {
    /// Whether the level last set is high; costs nothing.
    fn is_set_high(&mut self) -> Result<bool, PinError> {
        Ok(self.high)
    }

    /// Whether the level last set is low; costs nothing.
    fn is_set_low(&mut self) -> Result<bool, PinError> {
        Ok(!self.high)
    }
}

impl digital::InputPin for FlexPin {
    /// Whether the pad reads high, in any mode; `PinError::Unknown` for X or Z.
    fn is_high(&mut self) -> Result<bool, PinError> {
        self.pad.is_high()
    }

    /// Whether the pad reads low, in any mode; `PinError::Unknown` for X or Z.
    fn is_low(&mut self) -> Result<bool, PinError> {
        self.pad.is_high().map(|high| !high)
    }
}
