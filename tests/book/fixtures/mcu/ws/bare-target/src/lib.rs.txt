//! A target for a chip that has a delay and nothing else.

use piperine_embedded::{Chip, ChipDescription, hal};
use regulator_firmware::{Regulator, Wiring};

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

impl Bare {
    /// The wiring of this board.
    const WIRING: Wiring = Wiring {
        gate: ChipDescription::GENERIC.output_pin(20),
        modulator: ChipDescription::GENERIC.timer(0),
        vout: ChipDescription::GENERIC.adc_pin(2),
        tick: ChipDescription::GENERIC.timer(1),
    };

    /// The regulator on this chip.
    pub fn main() -> ! {
        Regulator::run(Bare, &Self::WIRING)
    }
}
