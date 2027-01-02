#![allow(unused_mut, unused_imports)]
use piperine_embedded::*;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

struct Placed;
impl SimulatedFirmware for Placed {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;
    fn run(mut chip: Simulated) -> ! {
        follow_firmware::Follow::run(chip, PinId(1), PinId(0))
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Placed>()
}
