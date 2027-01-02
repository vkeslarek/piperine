//! The simulator's target: the trip on the generic chip.

use piperine_embedded::ChipDescription;
use piperine_embedded::power_pwm::LegPins;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use trip_firmware::{Trip, Wiring};

/// The trip bound to its chip.
pub struct TripOnChip;

impl TripOnChip {
    /// The chip of this board.
    const CHIP: ChipDescription = ChipDescription::GENERIC;
    /// The wiring of this board: the leg on pins 18 and 19, the comparator on pin 4.
    const WIRING: Wiring = Wiring {
        timer: Self::CHIP.power_timer(0),
        gate: LegPins { high: Self::CHIP.output_pin(18), low: Self::CHIP.output_pin(19) },
        overcurrent: Self::CHIP.input_pin(4),
    };
}

impl SimulatedFirmware for TripOnChip {
    const DESCRIPTION: &'static ChipDescription = &Self::CHIP;

    fn run(mut chip: Simulated) -> ! {
        let port = chip.console();
        Trip::run(chip, &Self::WIRING, port)
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<TripOnChip>()
}
