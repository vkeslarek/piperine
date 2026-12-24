//! The watchdog.

use crate::peripheral::{Attention, Peripheral, PeripheralBus};
use crate::reset::ResetCause;
use crate::tick::Tick;

/// A timeout that restarts the firmware (`PeripheralBus::reset`) unless it is fed.
///
/// It runs out at the instant `timeout` after the last feed, before the firmware acts at that instant: the last tick to feed
/// it on is the one before.
pub struct WatchdogTimer {
    /// The ticks between a feed and the restart.
    timeout: Tick,
    /// The instant of the restart.
    end: Tick,
}

impl WatchdogTimer {
    /// The watchdog, started at `start`.
    pub fn new(start: Tick, timeout: Tick) -> WatchdogTimer {
        WatchdogTimer { timeout, end: start.after(timeout) }
    }

    /// Starts the timeout again at `now`.
    pub fn feed(&mut self, now: Tick) {
        self.end = now.after(self.timeout);
    }
}

impl Peripheral for WatchdogTimer {
    /// Restarts the firmware at the timeout.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if bus.now() < self.end {
            return Attention::at(self.end);
        }
        bus.reset(ResetCause::Watchdog);
        Attention::IDLE
    }
}
