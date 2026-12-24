//! A chip with a random source and no watchdog. This file and its twin differ in the capability the firmware at its end
//! asks of the chip.

use piperine_embedded::random::RandomSource;
use piperine_embedded::watchdog::Watchdog;
use piperine_embedded::{Chip, ChipDescription, ConfigError, Duration, ProvidesRandom, ProvidesWatchdog, hal};

/// The chip.
pub struct Bare;

/// Its delay.
pub struct BareDelay;

impl hal::delay::DelayNs for BareDelay {
    fn delay_ns(&mut self, _ns: u32) {}
}

impl Chip for Bare {
    type Native = ();
    type Delay = BareDelay;

    fn description(&self) -> &'static ChipDescription {
        &ChipDescription::GENERIC
    }

    fn delay(&mut self) -> BareDelay {
        BareDelay
    }

    fn uptime_us(&self) -> u64 {
        0
    }

    fn native(&mut self) -> &mut () {
        Box::leak(Box::new(()))
    }
}

/// Its random source.
pub struct BareRandom;

impl RandomSource for BareRandom {
    fn fill(&mut self, _bytes: &mut [u8]) {}
}

impl ProvidesRandom for Bare {
    type Random = BareRandom;

    fn random(&mut self) -> Result<BareRandom, ConfigError> {
        Ok(BareRandom)
    }
}

impl Bare {
    /// A firmware that uses the random source.
    pub fn wants_random<C: ProvidesRandom>(mut chip: C) {
        let _ = chip.random();
    }

    /// A firmware that uses the watchdog.
    pub fn wants_watchdog<C: ProvidesWatchdog>(mut chip: C) {
        if let Ok(mut watchdog) = chip.watchdog(Duration::milliseconds(1)) {
            watchdog.feed();
        }
    }

    /// The firmware of this build.
    pub fn build() {
        Bare::wants_watchdog(Bare);
    }
}
