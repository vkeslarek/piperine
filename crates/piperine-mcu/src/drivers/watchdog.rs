//! The watchdog as a firmware feeds it.

use piperine_embedded::chip::ProvidesWatchdog;
use piperine_embedded::configuration::Duration;
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::watchdog::Watchdog;

use crate::drivers::DriverHandle;
use crate::peripherals::watchdog::WatchdogTimer;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// The watchdog, running from the moment it was taken. Nothing stops it: dropped, it runs on and nobody feeds it.
pub struct SimulatedWatchdog {
    /// The timeout.
    handle: DriverHandle<WatchdogTimer>,
}

impl Watchdog for SimulatedWatchdog {
    /// Starts the timeout again.
    fn feed(&mut self) {
        let clock = self.handle.clock();
        let now = clock.now();
        self.handle.change(|timer| timer.feed(now));
        clock.call(CallKind::Register);
    }
}

impl ProvidesWatchdog for Simulated {
    type Watchdog = SimulatedWatchdog;

    /// Starts the watchdog. A timeout of zero is refused.
    fn watchdog(&mut self, timeout: Duration) -> Result<SimulatedWatchdog, ConfigError> {
        if timeout.nanoseconds == 0 {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::Period, asked: 0, limit: 1 });
        }
        self.claim(Claim::Watchdog, "the watchdog")?;
        let clock = self.clock();
        let timer = clock.attach(WatchdogTimer::new(clock.now(), clock.ticks(timeout)));
        Ok(SimulatedWatchdog { handle: DriverHandle::new(clock, timer) })
    }
}
