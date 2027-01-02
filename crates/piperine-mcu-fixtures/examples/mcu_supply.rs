//! The fixture library `mcu_supply`: the firmware of the example `bench_supply` with its board's wiring, for a test that
//! builds only the part of that board it reads: the chip has the 24 pads, 5 ADC inputs and 2 DAC outputs of that part.

use bench_supply_firmware::Supply;
use bench_supply_firmware::boards::Wiring;
use piperine_embedded::description::ChipDescription;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The chip: the generic one with the pads the wiring reaches, the output voltage on ADC input 4.
const CHIP: ChipDescription = ChipDescription::generic(24, 5, 2);

/// The supply bound to the simulated chip.
struct BenchSupply;

impl SimulatedFirmware for BenchSupply {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(chip: Simulated) -> ! {
        Supply::run(chip, &Wiring::BENCH_SUPPLY)
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<BenchSupply>()
}
