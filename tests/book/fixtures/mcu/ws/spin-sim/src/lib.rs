//! The simulator's target: a firmware that hangs without a call to the chip.

use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::{Chip, ChipDescription};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware bound to its chip.
pub struct Hanging;

impl SimulatedFirmware for Hanging {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let mut delay = chip.delay();
        delay.delay_ms(1);
        let mut waited = 0_u64;
        loop {
            waited = core::hint::black_box(waited + 1);
        }
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Hanging>()
}
