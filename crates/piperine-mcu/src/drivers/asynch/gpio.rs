//! The edges and levels of an input, awaited.

use piperine_embedded::asynch::ProvidesAsyncGpio;
use piperine_embedded::chip::ProvidesGpio;
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::PinId;
use piperine_embedded::hal::digital::ErrorKind;
use piperine_embedded::hal_async::digital::Wait;

use crate::drivers::gpio::{SimulatedInput, SimulatedOutput};
use crate::simulated::Simulated;

impl Wait for SimulatedInput {
    /// Ends when the pad reads high, at once if it does.
    async fn wait_for_high(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited level")
    }

    /// Ends when the pad reads low, at once if it does.
    async fn wait_for_low(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited level")
    }

    /// Ends at the next rising edge.
    async fn wait_for_rising_edge(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited edge")
    }

    /// Ends at the next falling edge.
    async fn wait_for_falling_edge(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited edge")
    }

    /// Ends at the next edge.
    async fn wait_for_any_edge(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited edge")
    }
}

impl ProvidesAsyncGpio for Simulated {
    type Input = SimulatedInput;
    type Output = SimulatedOutput;

    /// The input of `ProvidesGpio`, which can be awaited too.
    fn input(&mut self, pin: PinId, pull: Pull) -> Result<SimulatedInput, ConfigError> {
        ProvidesGpio::input(self, pin, pull)
    }

    /// The output of `ProvidesGpio`.
    fn output(&mut self, pin: PinId, initial: Level) -> Result<SimulatedOutput, ConfigError> {
        ProvidesGpio::output(self, pin, initial)
    }
}
