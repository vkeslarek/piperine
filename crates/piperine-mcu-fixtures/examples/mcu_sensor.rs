//! The fixture library `mcu_sensor`: a chip that is a sensor: the target side of I2C and of SPI.

use piperine_embedded::description::ChipDescription;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct SensorFirmware;

impl SimulatedFirmware for SensorFirmware {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(_chip: Simulated) -> ! {
        panic!("not built yet (mcu-toolkit T39): the firmware of the library mcu_sensor")
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<SensorFirmware>()
}
