//! The watchdog.

use crate::peripheral::{Attention, Peripheral, PeripheralBus};
use crate::tick::Tick;

/// A timeout that restarts the firmware (`PeripheralBus::reset`) unless it is fed.
pub struct WatchdogTimer;

impl WatchdogTimer {
    /// The watchdog, started at `start`.
    pub fn new(_start: Tick, _timeout: Tick) -> WatchdogTimer {
        panic!("not built yet (mcu-toolkit T55): the watchdog")
    }

    /// Starts the timeout again at `now`.
    pub fn feed(&mut self, _now: Tick) {
        panic!("not built yet (mcu-toolkit T55): the feeding of the watchdog")
    }
}

impl Peripheral for WatchdogTimer {
    /// Restarts the firmware at the timeout.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T55): the timeout of the watchdog")
    }
}
