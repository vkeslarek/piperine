//! The fixture library `mcu_buck`: the control of a synchronous buck: a power PWM with a dead time and a break input, its ADC triggered at the centre.

use piperine_embedded::description::ChipDescription;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct BuckControl;

impl SimulatedFirmware for BuckControl {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(_chip: Simulated) -> ! {
        panic!("not built yet (mcu-toolkit T33): the firmware of the library mcu_buck")
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<BuckControl>()
}
