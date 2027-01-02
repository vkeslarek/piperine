//! The edges and levels of an input, awaited. While one is, the pad is watched and the firmware does not run ahead.

use piperine_embedded::asynch::ProvidesAsyncGpio;
use piperine_embedded::chip::ProvidesGpio;
use piperine_embedded::configuration::{Edge, Level, Pull};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::PinId;
use piperine_embedded::hal::digital::{ErrorKind, InputPin};
use piperine_embedded::hal_async::digital::Wait;

use crate::drivers::asynch::UnfinishedWork;
use crate::drivers::gpio::{SimulatedInput, SimulatedOutput};
use crate::peripherals::edge_detector::EdgeDetector;
use crate::simulated::Simulated;

/// An input a task waits on.
struct AwaitedInput<'a>(&'a mut SimulatedInput);

impl AwaitedInput<'_> {
    /// Waits, as a task, until the pad reads `level`. The detector watches both edges from before the level is read, so
    /// that an edge during the read is seen; each one asks for the level again.
    async fn reads(self, level: Level) -> Result<(), ErrorKind> {
        let handle = self.0.handle().clone();
        handle.clock().catch_up();
        handle.change(|detector| detector.start(Edge::Any));
        let _watch = UnfinishedWork::on(&handle, EdgeDetector::stop);
        loop {
            handle.ask(|detector| while detector.take().is_some() {});
            if self.0.is_high()? == (level == Level::High) {
                return Ok(());
            }
            if !handle.end_of_work(handle.ask(|detector| detector.source()), EdgeDetector::is_done).await {
                return Err(ErrorKind::Other);
            }
        }
    }

    /// Waits, as a task, for the next `edge`. The firmware may be ahead of the circuit, which first catches up: an edge
    /// before the first poll is not the one awaited.
    async fn crosses(self, edge: Edge) -> Result<(), ErrorKind> {
        let handle = self.0.handle();
        handle.clock().catch_up();
        handle.change(|detector| detector.start(edge));
        let _watch = UnfinishedWork::on(handle, EdgeDetector::stop);
        if handle.end_of_work(handle.ask(|detector| detector.source()), EdgeDetector::is_done).await { Ok(()) } else { Err(ErrorKind::Other) }
    }
}

impl Wait for SimulatedInput {
    /// Ends when the pad reads high, at once if it does; `ErrorKind::Other` when it never decided.
    async fn wait_for_high(&mut self) -> Result<(), ErrorKind> {
        AwaitedInput(self).reads(Level::High).await
    }

    /// Ends when the pad reads low, at once if it does; `ErrorKind::Other` when it never decided.
    async fn wait_for_low(&mut self) -> Result<(), ErrorKind> {
        AwaitedInput(self).reads(Level::Low).await
    }

    /// Ends at the next rising edge.
    async fn wait_for_rising_edge(&mut self) -> Result<(), ErrorKind> {
        AwaitedInput(self).crosses(Edge::Rising).await
    }

    /// Ends at the next falling edge.
    async fn wait_for_falling_edge(&mut self) -> Result<(), ErrorKind> {
        AwaitedInput(self).crosses(Edge::Falling).await
    }

    /// Ends at the next edge.
    async fn wait_for_any_edge(&mut self) -> Result<(), ErrorKind> {
        AwaitedInput(self).crosses(Edge::Any).await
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
