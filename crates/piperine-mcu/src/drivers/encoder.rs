//! The quadrature encoder.

use piperine_embedded::chip::{Chip, ProvidesEncoder};
use piperine_embedded::configuration::Duration;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{PeripheralKind, PinFunction, TimerId};
use piperine_embedded::encoder::{EncoderConfig, EncoderPins, QuadratureEncoder};

use crate::drivers::DriverHandle;
use crate::peripheral::PadIndex;
use crate::peripherals::quadrature_decoder::QuadratureDecoder;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// A timer that counts an encoder.
pub struct SimulatedEncoder {
    /// The decoder.
    handle: DriverHandle<QuadratureDecoder>,
}

impl SimulatedEncoder {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<QuadratureDecoder> {
        &self.handle
    }

    /// Asks the decoder at the present instant; the call costs a register access.
    fn read<R>(&self, act: impl FnOnce(&mut QuadratureDecoder) -> R) -> R {
        let result = self.handle.ask(act);
        self.handle.clock().call(CallKind::Register);
        result
    }
}

impl QuadratureEncoder for SimulatedEncoder {
    /// The count, four to a cycle.
    fn count(&self) -> i32 {
        self.read(|decoder| decoder.count())
    }

    /// Sets the count to 0.
    fn reset(&mut self) {
        self.read(|decoder| decoder.reset());
    }

    /// The changes of both inputs at once.
    fn illegal_jumps(&self) -> u32 {
        self.read(|decoder| decoder.illegal_jumps())
    }
}

impl ProvidesEncoder for Simulated {
    type Encoder = SimulatedEncoder;

    /// Takes `timer` and the two inputs of `pins`. The firmware first waits for the solver to reach the instant of the call,
    /// so that the levels the count starts from are the present ones.
    fn encoder(&mut self, timer: TimerId, pins: EncoderPins, config: &EncoderConfig) -> Result<SimulatedEncoder, ConfigError> {
        let kind = PeripheralKind::Timer;
        if timer.kind() != kind {
            return Err(ConfigError::NoSuchInstance { kind, index: timer.index() });
        }
        let description = self.description();
        description.check_instance(kind, timer.index())?;
        for pin in [pins.a, pins.b] {
            description.check(pin, PinFunction::Input)?;
        }
        self.claim(Claim::Timer(timer), "an encoder")?;
        self.claim(Claim::Pin(pins.a, PinFunction::Input), "the input a of an encoder")?;
        self.claim(Claim::Pin(pins.b, PinFunction::Input), "the input b of an encoder")?;
        self.clock().catch_up();
        let filter = self.clock().ticks(Duration::nanoseconds(u64::from(config.filter_ns)));
        let decoder = QuadratureDecoder::new(timer, PadIndex::of(pins.a), PadIndex::of(pins.b), filter);
        let handle = DriverHandle::new(self.clock(), self.clock().attach(decoder));
        handle.clock().touch();
        handle.clock().call(CallKind::Register);
        Ok(SimulatedEncoder { handle })
    }
}
