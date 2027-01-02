//! The digital pins: an input, a push-pull output, an open-drain pin, and the pin that changes its mode.
//!
//! A read of a level is a meeting with the solver; a write is an output of the firmware time and meets nobody. What an
//! output last wrote is read from the handle, not from the pad.

use std::rc::Rc;

use piperine_embedded::chip::{Chip, ProvidesGpio};
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{ChipDescription, PinFunction, PinId};
use piperine_embedded::hal::digital::{ErrorKind, ErrorType, InputPin, OutputPin, StatefulOutputPin};

use crate::clock::FirmwareClock;
use crate::drivers::DriverHandle;
use crate::peripheral::{DriveCode, PadIndex, PadLevel, PadMask};
use crate::peripherals::edge_detector::EdgeDetector;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// The pad a digital pin holds: every read and write of the pin goes through it.
struct DigitalPad {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The pad.
    pad: PadIndex,
}

impl DigitalPad {
    /// Claims `pin` for `user`, which needs `function` of it.
    fn claimed(chip: &mut Simulated, pin: PinId, function: PinFunction, user: &'static str) -> Result<DigitalPad, ConfigError> {
        chip.claim(Claim::Pin(pin, function), user)?;
        Ok(DigitalPad { clock: Rc::clone(chip.clock()), pad: PadIndex::of(pin) })
    }

    /// The code that drives `level`.
    fn code(level: Level) -> DriveCode {
        match level {
            Level::Low => DriveCode::Low,
            Level::High => DriveCode::High,
        }
    }

    /// Drives the pad with `code` and gives it `pull`, both at the firmware time, then takes the cost of a `kind`.
    fn write(&self, code: DriveCode, pull: Option<Pull>, kind: CallKind) {
        self.clock.on_bus(|bus| {
            let now = bus.now();
            bus.drive(self.pad, code, now);
            if let Some(pull) = pull {
                bus.pull(self.pad, pull, now);
            }
        });
        self.clock.call(kind);
    }

    /// Whether the pad reads high in the microstep of this instant, which the solver is met for; `ErrorKind::Other` when
    /// it never decided. A read costs a `PinRead` after it.
    fn read(&self) -> Result<bool, ErrorKind> {
        let at = self.clock.now();
        let mut asked = false;
        self.clock.block_until(Some(at), PadMask::NONE, &mut |_| std::mem::replace(&mut asked, true));
        let level = self.clock.on_bus(|bus| bus.level(self.pad));
        self.clock.call(CallKind::PinRead);
        match level {
            PadLevel::Low => Ok(false),
            PadLevel::High => Ok(true),
            PadLevel::Unknown => Err(ErrorKind::Other),
        }
    }
}

/// A digital input.
pub struct SimulatedInput {
    /// The pad.
    pad: DigitalPad,
    /// The detector of its edges, stopped until started.
    detector: DriverHandle<EdgeDetector>,
}

/// A push-pull output.
pub struct SimulatedOutput {
    /// The pad.
    pad: DigitalPad,
    /// The level last written.
    level: Level,
}

/// An open-drain pin: driven low, or released and read.
pub struct SimulatedOpenDrain {
    /// The pad.
    pad: DigitalPad,
    /// The level last written; high is released.
    level: Level,
}

/// What a `FlexPin` does with its pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlexMode {
    /// Released, read.
    Input,
    /// Drives the level written.
    Output,
    /// Drives low, releases at high.
    OpenDrain,
}

/// A pin that changes its mode: an input, a push-pull output or an open-drain pin.
pub struct FlexPin {
    /// The pad.
    pad: DigitalPad,
    /// The part, which says the modes the pin can take.
    description: &'static ChipDescription,
    /// The pin.
    pin: PinId,
    /// What the pad does.
    mode: FlexMode,
    /// The level last written, which an input keeps for later.
    level: Level,
}

impl SimulatedInput {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<EdgeDetector> {
        &self.detector
    }
}

impl FlexPin {
    /// Takes `pin` of `chip` as an input with no pull at first.
    pub(crate) fn of(chip: &mut Simulated, pin: PinId) -> Result<FlexPin, ConfigError> {
        let pad = DigitalPad::claimed(chip, pin, PinFunction::Input, "a pin that changes its mode")?;
        pad.write(DriveCode::Released, Some(Pull::None), CallKind::Register);
        Ok(FlexPin { pad, description: chip.description(), pin, mode: FlexMode::Input, level: Level::Low })
    }

    /// Releases the pin, with `pull`.
    pub fn set_as_input(&mut self, pull: Pull) {
        self.require(PinFunction::Input);
        self.require_pull(pull);
        self.mode = FlexMode::Input;
        self.pad.write(DriveCode::Released, Some(pull), CallKind::Register);
    }

    /// Drives the pin, at `level`.
    pub fn set_as_output(&mut self, level: Level) {
        self.require(PinFunction::Output);
        self.mode = FlexMode::Output;
        self.level = level;
        self.pad.write(DigitalPad::code(level), None, CallKind::Register);
    }

    /// Makes the pin open-drain, released, with `pull`.
    pub fn set_as_open_drain(&mut self, pull: Pull) {
        self.require(PinFunction::OpenDrain);
        self.mode = FlexMode::OpenDrain;
        self.level = Level::High;
        self.pad.write(DriveCode::Released, Some(pull), CallKind::Register);
    }

    /// A pull the pin has no resistor for is a panic of the firmware naming the pin.
    fn require_pull(&self, pull: Pull) {
        if let Err(refused) = self.description.check_pull(self.pin, pull) {
            panic!("{refused}");
        }
    }

    /// A mode the pin cannot take is a panic of the firmware naming the pin and the function.
    fn require(&self, function: PinFunction) {
        if let Err(refused) = self.description.check(self.pin, function) {
            panic!("{refused}");
        }
    }

    /// Writes `level`: driven at once as an output or open-drain pin, kept while the pin is an input, at the same cost.
    fn set_level(&mut self, level: Level) {
        self.level = level;
        match self.mode {
            FlexMode::Output => self.pad.write(DigitalPad::code(level), None, CallKind::PinWrite),
            FlexMode::OpenDrain => self.pad.write(FlexPin::open_drain_code(level), None, CallKind::PinWrite),
            FlexMode::Input => {
                self.pad.clock.call(CallKind::PinWrite);
            }
        }
    }

    /// The code of `level` in the open-drain mode: low drives, high releases.
    fn open_drain_code(level: Level) -> DriveCode {
        match level {
            Level::Low => DriveCode::Low,
            Level::High => DriveCode::Released,
        }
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
        self.pad.read()
    }

    /// Whether the pad reads low; `ErrorKind::Other` when it never decided.
    fn is_low(&mut self) -> Result<bool, ErrorKind> {
        self.pad.read().map(|high| !high)
    }
}

impl InputPin for SimulatedOpenDrain {
    /// Whether the pad reads high; `ErrorKind::Other` when it never decided.
    fn is_high(&mut self) -> Result<bool, ErrorKind> {
        self.pad.read()
    }

    /// Whether the pad reads low; `ErrorKind::Other` when it never decided.
    fn is_low(&mut self) -> Result<bool, ErrorKind> {
        self.pad.read().map(|high| !high)
    }
}

impl InputPin for FlexPin {
    /// Whether the pad reads high; `ErrorKind::Other` when it never decided.
    fn is_high(&mut self) -> Result<bool, ErrorKind> {
        self.pad.read()
    }

    /// Whether the pad reads low; `ErrorKind::Other` when it never decided.
    fn is_low(&mut self) -> Result<bool, ErrorKind> {
        self.pad.read().map(|high| !high)
    }
}

impl OutputPin for SimulatedOutput {
    /// Drives the pad low.
    fn set_low(&mut self) -> Result<(), ErrorKind> {
        self.level = Level::Low;
        self.pad.write(DriveCode::Low, None, CallKind::PinWrite);
        Ok(())
    }

    /// Drives the pad high.
    fn set_high(&mut self) -> Result<(), ErrorKind> {
        self.level = Level::High;
        self.pad.write(DriveCode::High, None, CallKind::PinWrite);
        Ok(())
    }
}

impl OutputPin for SimulatedOpenDrain {
    /// Drives the pad low.
    fn set_low(&mut self) -> Result<(), ErrorKind> {
        self.level = Level::Low;
        self.pad.write(DriveCode::Low, None, CallKind::PinWrite);
        Ok(())
    }

    /// Releases the pad.
    fn set_high(&mut self) -> Result<(), ErrorKind> {
        self.level = Level::High;
        self.pad.write(DriveCode::Released, None, CallKind::PinWrite);
        Ok(())
    }
}

impl OutputPin for FlexPin {
    /// Drives the pad low.
    fn set_low(&mut self) -> Result<(), ErrorKind> {
        self.set_level(Level::Low);
        Ok(())
    }

    /// Drives the pad high, or releases it in the open-drain mode.
    fn set_high(&mut self) -> Result<(), ErrorKind> {
        self.set_level(Level::High);
        Ok(())
    }
}

impl StatefulOutputPin for SimulatedOutput {
    /// Whether the last write was high.
    fn is_set_high(&mut self) -> Result<bool, ErrorKind> {
        Ok(self.level == Level::High)
    }

    /// Whether the last write was low.
    fn is_set_low(&mut self) -> Result<bool, ErrorKind> {
        Ok(self.level == Level::Low)
    }
}

impl StatefulOutputPin for SimulatedOpenDrain {
    /// Whether the last write was high.
    fn is_set_high(&mut self) -> Result<bool, ErrorKind> {
        Ok(self.level == Level::High)
    }

    /// Whether the last write was low.
    fn is_set_low(&mut self) -> Result<bool, ErrorKind> {
        Ok(self.level == Level::Low)
    }
}

impl StatefulOutputPin for FlexPin {
    /// Whether the last write was high.
    fn is_set_high(&mut self) -> Result<bool, ErrorKind> {
        Ok(self.level == Level::High)
    }

    /// Whether the last write was low.
    fn is_set_low(&mut self) -> Result<bool, ErrorKind> {
        Ok(self.level == Level::Low)
    }
}

impl ProvidesGpio for Simulated {
    type Input = SimulatedInput;
    type Output = SimulatedOutput;
    type OpenDrain = SimulatedOpenDrain;

    /// Takes `pin` as an input with `pull`.
    fn input(&mut self, pin: PinId, pull: Pull) -> Result<SimulatedInput, ConfigError> {
        self.description().check_pull(pin, pull)?;
        let pad = DigitalPad::claimed(self, pin, PinFunction::Input, "a digital input")?;
        let detector = DriverHandle::new(self.clock(), self.clock().attach(EdgeDetector::new(pin)));
        pad.write(DriveCode::Released, Some(pull), CallKind::Register);
        Ok(SimulatedInput { pad, detector })
    }

    /// Takes `pin` as a push-pull output that starts at `initial`.
    fn output(&mut self, pin: PinId, initial: Level) -> Result<SimulatedOutput, ConfigError> {
        let pad = DigitalPad::claimed(self, pin, PinFunction::Output, "a digital output")?;
        pad.write(DigitalPad::code(initial), Some(Pull::None), CallKind::Register);
        Ok(SimulatedOutput { pad, level: initial })
    }

    /// Takes `pin` as an open-drain pin, released, with `pull`.
    fn open_drain(&mut self, pin: PinId, pull: Pull) -> Result<SimulatedOpenDrain, ConfigError> {
        self.description().check_pull(pin, pull)?;
        let pad = DigitalPad::claimed(self, pin, PinFunction::OpenDrain, "an open-drain pin")?;
        pad.write(DriveCode::Released, Some(pull), CallKind::Register);
        Ok(SimulatedOpenDrain { pad, level: Level::High })
    }
}
