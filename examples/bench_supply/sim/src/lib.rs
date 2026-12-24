//! The simulator's target: the bench supply on a simulated ESP32-WROOM-32E.

use bench_supply_firmware::Supply;
use bench_supply_firmware::boards::Wiring;
use piperine_embedded::ChipDescription;
use piperine_embedded_esp32::description::ESP32_WROOM_32E;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The supply bound to its chip.
pub struct BenchSupply;

impl SimulatedFirmware for BenchSupply {
    const DESCRIPTION: &'static ChipDescription = &ESP32_WROOM_32E;

    fn run(chip: Simulated) -> ! {
        Supply::run(chip, &Wiring::BENCH_SUPPLY)
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<BenchSupply>()
}
