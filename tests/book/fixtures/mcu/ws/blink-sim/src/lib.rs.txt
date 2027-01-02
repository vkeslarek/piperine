//! The simulator's target: the blink on the generic chip.

use blink_firmware::Blink;
use piperine_embedded::{ChipDescription, PinId};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The blink bound to its chip.
pub struct BlinkOnGeneric;

impl SimulatedFirmware for BlinkOnGeneric {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(chip: Simulated) -> ! {
        Blink::run(chip, PinId(0))
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<BlinkOnGeneric>()
}
