//! The digital pins: an input, a push-pull output, an open-drain pin, and the pin that changes its mode.
//!
//! A read of a level is a meeting with the solver; a write is an output of the firmware time and meets nobody. What an
//! output last wrote is read from the handle, not from the pad.

use piperine_embedded::chip::ProvidesGpio;
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::PinId;
use piperine_embedded::hal::digital::{ErrorKind, ErrorType, InputPin, OutputPin, StatefulOutputPin};

use crate::drivers::DriverHandle;
use crate::peripherals::edge_detector::EdgeDetector;
use crate::simulated::Simulated;

/// A digital input.
pub struct SimulatedInput;

/// A push-pull output.
pub struct SimulatedOutput;

/// An open-drain pin: driven low, or released and read.
pub struct SimulatedOpenDrain;

/// A pin that changes its mode: an input, a push-pull output or an open-drain pin.
pub struct FlexPin;

impl SimulatedInput {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<EdgeDetector> {
        panic!("not built yet (mcu-toolkit T22): the edge detector of a pin")
    }
}

impl FlexPin {
    /// Releases the pin, with `pull`.
    pub fn set_as_input(&mut self, _pull: Pull) {
        panic!("not built yet (mcu-toolkit T22): the mode of a pin")
    }

    /// Drives the pin, at `level`.
    pub fn set_as_output(&mut self, _level: Level) {
        panic!("not built yet (mcu-toolkit T22): the mode of a pin")
    }

    /// Makes the pin open-drain, released, with `pull`.
    pub fn set_as_open_drain(&mut self, _pull: Pull) {
        panic!("not built yet (mcu-toolkit T22): the mode of a pin")
    }
}

impl ErrorType for SimulatedInput {
    type Error = ErrorKind;
}

impl ErrorType for SimulatedOutput {
    type Error = ErrorKind;
}

impl ErrorType for SimulatedOpenDrain {
    type Error = ErrorKind;
}

impl ErrorType for FlexPin {
    type Error = ErrorKind;
}

impl InputPin for SimulatedInput {
    /// Whether the pad reads high; `ErrorKind::Other` when it never decided.
    fn is_high(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the level of a pin")
    }

    /// Whether the pad reads low; `ErrorKind::Other` when it never decided.
    fn is_low(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the level of a pin")
    }
}

impl InputPin for SimulatedOpenDrain {
    /// Whether the pad reads high; `ErrorKind::Other` when it never decided.
    fn is_high(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the level of a pin")
    }

    /// Whether the pad reads low; `ErrorKind::Other` when it never decided.
    fn is_low(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the level of a pin")
    }
}

impl InputPin for FlexPin {
    /// Whether the pad reads high; `ErrorKind::Other` when it never decided.
    fn is_high(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the level of a pin")
    }

    /// Whether the pad reads low; `ErrorKind::Other` when it never decided.
    fn is_low(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the level of a pin")
    }
}

impl OutputPin for SimulatedOutput {
    /// Drives the pad low.
    fn set_low(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the output of a pin")
    }

    /// Drives the pad high.
    fn set_high(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the output of a pin")
    }
}

impl OutputPin for SimulatedOpenDrain {
    /// Drives the pad low.
    fn set_low(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the output of a pin")
    }

    /// Releases the pad.
    fn set_high(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the output of a pin")
    }
}

impl OutputPin for FlexPin {
    /// Drives the pad low.
    fn set_low(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the output of a pin")
    }

    /// Drives the pad high, or releases it in the open-drain mode.
    fn set_high(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): the output of a pin")
    }
}

impl StatefulOutputPin for SimulatedOutput {
    /// Whether the last write was high.
    fn is_set_high(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): what a pin last wrote")
    }

    /// Whether the last write was low.
    fn is_set_low(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): what a pin last wrote")
    }
}

impl StatefulOutputPin for SimulatedOpenDrain {
    /// Whether the last write was high.
    fn is_set_high(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): what a pin last wrote")
    }

    /// Whether the last write was low.
    fn is_set_low(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): what a pin last wrote")
    }
}

impl StatefulOutputPin for FlexPin {
    /// Whether the last write was high.
    fn is_set_high(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): what a pin last wrote")
    }

    /// Whether the last write was low.
    fn is_set_low(&mut self) -> Result<bool, ErrorKind> {
        panic!("not built yet (mcu-toolkit T22): what a pin last wrote")
    }
}

impl ProvidesGpio for Simulated {
    type Input = SimulatedInput;
    type Output = SimulatedOutput;
    type OpenDrain = SimulatedOpenDrain;

    /// Takes `pin` as an input with `pull`.
    fn input(&mut self, _pin: PinId, _pull: Pull) -> Result<SimulatedInput, ConfigError> {
        panic!("not built yet (mcu-toolkit T22): a digital input")
    }

    /// Takes `pin` as a push-pull output that starts at `initial`.
    fn output(&mut self, _pin: PinId, _initial: Level) -> Result<SimulatedOutput, ConfigError> {
        panic!("not built yet (mcu-toolkit T22): a digital output")
    }

    /// Takes `pin` as an open-drain pin, released, with `pull`.
    fn open_drain(&mut self, _pin: PinId, _pull: Pull) -> Result<SimulatedOpenDrain, ConfigError> {
        panic!("not built yet (mcu-toolkit T22): an open-drain pin")
    }
}

impl Simulated {
    /// Takes `pin` as a pin that changes its mode, an input with no pull at first.
    pub fn flex(&mut self, _pin: PinId) -> Result<FlexPin, ConfigError> {
        panic!("not built yet (mcu-toolkit T22): a pin that changes its mode")
    }
}
