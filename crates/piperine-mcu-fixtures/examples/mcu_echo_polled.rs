//! The fixture library `mcu_echo_polled`: the serial echo by polled calls.

use piperine_embedded::description::ChipDescription;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct PolledEcho;

impl SimulatedFirmware for PolledEcho {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(_chip: Simulated) -> ! {
        panic!("not built yet (mcu-toolkit T53): the firmware of the library mcu_echo_polled")
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<PolledEcho>()
}
