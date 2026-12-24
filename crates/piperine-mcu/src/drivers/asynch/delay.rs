//! The delay, awaited.

use piperine_embedded::hal_async::delay::DelayNs;

use crate::simulated::{Simulated, SimulatedDelay};

impl DelayNs for SimulatedDelay {
    /// Ends `ns` nanoseconds after its first poll.
    async fn delay_ns(&mut self, _ns: u32) {
        panic!("not built yet (mcu-toolkit T52): an awaited delay")
    }

    /// Ends `us` microseconds after its first poll, rounded up once.
    async fn delay_us(&mut self, _us: u32) {
        panic!("not built yet (mcu-toolkit T52): an awaited delay")
    }

    /// Ends `ms` milliseconds after its first poll, rounded up once.
    async fn delay_ms(&mut self, _ms: u32) {
        panic!("not built yet (mcu-toolkit T52): an awaited delay")
    }
}

impl DelayNs for Simulated {
    /// As the delay handle's.
    async fn delay_ns(&mut self, ns: u32) {
        DelayNs::delay_ns(&mut SimulatedDelay { clock: self.clock().clone() }, ns).await;
    }

    /// As the delay handle's.
    async fn delay_us(&mut self, us: u32) {
        DelayNs::delay_us(&mut SimulatedDelay { clock: self.clock().clone() }, us).await;
    }

    /// As the delay handle's.
    async fn delay_ms(&mut self, ms: u32) {
        DelayNs::delay_ms(&mut SimulatedDelay { clock: self.clock().clone() }, ms).await;
    }
}
