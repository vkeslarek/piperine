//! Input capture.

use piperine_embedded::capture::{CaptureConfig, EdgeCapture};
use piperine_embedded::chip::{Chip, ProvidesCapture};
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{PeripheralKind, PinFunction, PinId, TimerId};

use crate::drivers::DriverHandle;
use crate::peripheral::PadIndex;
use crate::peripherals::input_capture::InputCapture;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// A channel that latches the count of its timer at the edges of a pin.
pub struct SimulatedCapture {
    /// The channel.
    handle: DriverHandle<InputCapture>,
}

impl SimulatedCapture {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<InputCapture> {
        &self.handle
    }

    /// Asks the channel at the present instant; the call costs a poll.
    fn poll<R>(&self, act: impl FnOnce(&mut InputCapture) -> R) -> R {
        let result = self.handle.ask(act);
        self.handle.clock().call(CallKind::Poll);
        result
    }
}

impl EdgeCapture for SimulatedCapture {
    /// The count of the last edge not taken yet.
    fn edge(&mut self) -> Option<u32> {
        self.poll(|channel| channel.take())
    }

    /// The counts between the last two rising edges.
    fn period_counts(&mut self) -> Option<u32> {
        self.poll(|channel| channel.period_counts())
    }

    /// The counts the pin was high in the last whole period.
    fn high_counts(&mut self) -> Option<u32> {
        self.poll(|channel| channel.high_counts())
    }
}

impl ProvidesCapture for Simulated {
    type Capture = SimulatedCapture;

    /// Takes `timer` and `pin`. The firmware first waits for the solver to reach the instant of the call, so that the level
    /// the channel starts from is the present one.
    fn capture(&mut self, timer: TimerId, pin: PinId, config: &CaptureConfig) -> Result<SimulatedCapture, ConfigError> {
        let kind = PeripheralKind::Timer;
        if timer.kind() != kind {
            return Err(ConfigError::NoSuchInstance { kind, index: timer.index() });
        }
        let description = self.description();
        description.check_instance(kind, timer.index())?;
        description.check(pin, PinFunction::Input)?;
        if config.prescale == 0 {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::Prescale, asked: 0, limit: 1 });
        }
        self.claim(Claim::Timer(timer), "input capture")?;
        self.claim(Claim::Pin(pin, PinFunction::Input), "input capture")?;
        self.clock().catch_up();
        let resolution = self.clock().timing().resolution;
        let peripheral = self.clock().attach(InputCapture::new(timer, PadIndex::of(pin), config, description.clocks.timer, resolution));
        let handle = DriverHandle::new(self.clock(), peripheral);
        handle.clock().touch();
        handle.clock().call(CallKind::Register);
        Ok(SimulatedCapture { handle })
    }
}
