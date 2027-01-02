#![allow(unused_mut, unused_imports)]
use piperine_embedded::*;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

struct Placed;
impl SimulatedFirmware for Placed {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;
    fn run(mut chip: Simulated) -> ! {
        let console = chip.console();
        meter_firmware::Meter::run(chip, ChipDescription::GENERIC.adc_pin(2), console)
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Placed>()
}
