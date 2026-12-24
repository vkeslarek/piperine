//! The watchdog as a firmware feeds it.

use piperine_embedded::chip::ProvidesWatchdog;
use piperine_embedded::configuration::Duration;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::watchdog::Watchdog;

use crate::simulated::Simulated;

/// The watchdog, running from the moment it was taken.
pub struct SimulatedWatchdog;

impl Watchdog for SimulatedWatchdog {
    /// Starts the timeout again.
    fn feed(&mut self) {
        panic!("not built yet (mcu-toolkit T55): the feeding of the watchdog")
    }
}

impl ProvidesWatchdog for Simulated {
    type Watchdog = SimulatedWatchdog;

    /// Starts the watchdog.
    fn watchdog(&mut self, _timeout: Duration) -> Result<SimulatedWatchdog, ConfigError> {
        panic!("not built yet (mcu-toolkit T55): the watchdog")
    }
}
