//! The simulator's target for the second chip: the regulator on a Wren W24.

use piperine_embedded::description::{AdcLimits, ChipLimits, ClockRates, CostTable};
use piperine_embedded::{ChipDescription, Hertz};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use regulator_firmware::{Regulator, Wiring};

/// The regulator bound to the Wren.
pub struct RegulatorOnWren;

impl RegulatorOnWren {
    /// The chip of this board: 24 pins, six ADC inputs of 10 bits, no DAC, timers at 48 MHz, and a small memory.
    const CHIP: ChipDescription = ChipDescription {
        name: "Wren W24",
        package: "W24",
        clocks: ClockRates { timer: Hertz::mega(48), ..ChipDescription::GENERIC.clocks },
        adc: AdcLimits { bits: 10, ..ChipDescription::GENERIC.adc },
        limits: ChipLimits { flash_bytes: Some(32 * 1024), ram_bytes: Some(4 * 1024), stack_bytes: Some(1024) },
        costs: CostTable::uniform(100),
        ..ChipDescription::generic(24, 6, 0)
    };
    /// The wiring of this board: the gate on pin 9, the divider of the output on pin 5.
    const WIRING: Wiring = Wiring {
        gate: Self::CHIP.output_pin(9),
        modulator: Self::CHIP.timer(0),
        vout: Self::CHIP.adc_pin(5),
        tick: Self::CHIP.timer(1),
    };
}

impl SimulatedFirmware for RegulatorOnWren {
    const DESCRIPTION: &'static ChipDescription = &Self::CHIP;

    fn run(chip: Simulated) -> ! {
        Regulator::run(chip, &Self::WIRING)
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<RegulatorOnWren>()
}
