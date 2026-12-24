//! The fixture library `mcu_pins`: a firmware of an 18-pad chip that takes pin 18, which the chip lacks. It is the one case
//! of the pins that needs a firmware of its own, so no pad chooses it.

use piperine_embedded::chip::ProvidesGpio;
use piperine_embedded::configuration::Level;
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct PinCases;

impl SimulatedFirmware for PinCases {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::generic(18, 4, 2);

    fn run(mut chip: Simulated) -> ! {
        if let Err(refused) = chip.output(PinId(18), Level::Low) {
            panic!("{refused}");
        }
        panic!("pin 18 of a chip of 18 pads was given");
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<PinCases>()
}
