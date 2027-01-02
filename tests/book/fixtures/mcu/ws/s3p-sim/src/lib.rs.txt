//! The simulator's target: the regulator on the generic chip.

use piperine_embedded::ChipDescription;
use piperine_embedded::description::CostTable;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use s3p_firmware::{Regulator, Wiring};

/// The regulator bound to its chip.
pub struct RegulatorOnChip;

impl RegulatorOnChip {
    /// The chip of this board: the generic one, with calls of 100 ns.
    const CHIP: ChipDescription = ChipDescription { costs: CostTable::uniform(100), ..ChipDescription::GENERIC };
    /// The wiring of this board: the gate on pin 20, the divider of the output on pin 2.
    const WIRING: Wiring = Wiring {
        gate: Self::CHIP.output_pin(20),
        modulator: Self::CHIP.timer(0),
        vout: Self::CHIP.adc_pin(2),
        tick: Self::CHIP.timer(1),
    };
}

impl SimulatedFirmware for RegulatorOnChip {
    const DESCRIPTION: &'static ChipDescription = &Self::CHIP;

    fn run(mut chip: Simulated) -> ! {
        let log = chip.console();
        Regulator::run(chip, &Self::WIRING, log)
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<RegulatorOnChip>()
}
