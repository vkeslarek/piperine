//! The periodic timer.

use piperine_embedded::chip::ProvidesTimer;
use piperine_embedded::configuration::Duration;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::TimerId;
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::timer::PeriodicTimer;

use crate::simulated::Simulated;

/// A timer that ends a period again and again.
pub struct SimulatedTimer;

impl PeriodicTimer for SimulatedTimer {
    /// Waits for the end of the present period.
    fn wait(&mut self) {
        panic!("not built yet (mcu-toolkit T34): the wait of a timer")
    }

    /// Whether a period has ended since the last call.
    fn elapsed(&mut self) -> bool {
        panic!("not built yet (mcu-toolkit T34): the end of a period")
    }

    /// The interrupt of the end of a period.
    fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T34): the interrupt of a timer")
    }
}

impl ProvidesTimer for Simulated {
    type Timer = SimulatedTimer;

    /// Takes `timer` and starts it with `period`.
    fn timer(&mut self, _timer: TimerId, _period: Duration) -> Result<SimulatedTimer, ConfigError> {
        panic!("not built yet (mcu-toolkit T34): a periodic timer")
    }
}
