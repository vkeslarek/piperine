//! The fixture library `mcu_pins`: the cases of the pins, chosen by the levels of the pads at the start.

use piperine_embedded::description::ChipDescription;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct PinCases;

impl SimulatedFirmware for PinCases {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(_chip: Simulated) -> ! {
        panic!("not built yet (mcu-toolkit T24): the firmware of the library mcu_pins")
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<PinCases>()
}
