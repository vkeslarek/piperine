//! The simulator's target: the bench supply on the generic chip.

use bench_supply_firmware::Supply;
use bench_supply_firmware::boards::Wiring;
use piperine_embedded::ChipDescription;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The supply bound to its chip.
pub struct BenchSupply;

impl SimulatedFirmware for BenchSupply {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(chip: Simulated) -> ! {
        Supply::run(chip, &Wiring::BENCH_SUPPLY)
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<BenchSupply>()
}
