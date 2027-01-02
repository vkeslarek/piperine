//! The periodic timer.

use piperine_embedded::chip::{Chip, ProvidesTimer};
use piperine_embedded::configuration::Duration;
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{PeripheralKind, TimerId};
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::timer::PeriodicTimer;

use crate::drivers::DriverHandle;
use crate::peripherals::countdown::Countdown;
use crate::peripherals::pwm_timer::count_clock::CountClock;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

/// A timer that ends a period again and again.
pub struct SimulatedTimer {
    /// The timer.
    handle: DriverHandle<Countdown>,
}

impl SimulatedTimer {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<Countdown> {
        &self.handle
    }
}

impl PeriodicTimer for SimulatedTimer {
    /// Waits for the end of the present period. An end that came before the call is not it, and is forgotten.
    fn wait(&mut self) {
        self.handle.ask(|timer| timer.take());
        self.handle.wait(|timer| timer.is_done());
        self.handle.ask(|timer| timer.take());
    }

    /// Whether a period has ended since the last call.
    fn elapsed(&mut self) -> bool {
        let has_ended = self.handle.ask(|timer| timer.take());
        self.handle.clock().call(CallKind::Poll);
        has_ended
    }

    /// The interrupt of the end of a period.
    fn source(&self) -> InterruptSource {
        self.handle.ask(|timer| timer.source())
    }
}

impl ProvidesTimer for Simulated {
    type Timer = SimulatedTimer;

    /// Takes `timer` and starts it with `period`, which must last a tick of the resolution at least.
    fn timer(&mut self, timer: TimerId, period: Duration) -> Result<SimulatedTimer, ConfigError> {
        let kind = PeripheralKind::Timer;
        if timer.kind() != kind {
            return Err(ConfigError::NoSuchInstance { kind, index: timer.index() });
        }
        self.description().check_instance(kind, timer.index())?;
        let resolution = self.clock().timing().resolution;
        let limit = CountClock::at(1_000_000_000, 1, resolution).counts_over(1) as u64;
        if period.nanoseconds < limit {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::Period, asked: period.nanoseconds, limit });
        }
        self.claim(Claim::Timer(timer), "a periodic timer")?;
        let peripheral = self.clock().attach(Countdown::every(timer, self.clock().now(), period, resolution));
        let handle = DriverHandle::new(self.clock(), peripheral);
        handle.clock().touch();
        handle.clock().call(CallKind::Register);
        Ok(SimulatedTimer { handle })
    }
}
