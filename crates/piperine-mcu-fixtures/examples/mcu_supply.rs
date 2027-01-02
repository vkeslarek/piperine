//! The fixture library `mcu_supply`: the firmware of the example `bench_supply`, wired to a chip of 8 pads, for a test
//! that builds only the part of the board it reads.

use bench_supply_firmware::Supply;
use bench_supply_firmware::boards::Wiring;
use piperine_embedded::bus::{I2cPins, UartPins};
use piperine_embedded::description::ChipDescription;
use piperine_embedded::power_pwm::LegPins;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The chip: the generic one with the 8 pads of `WIRING`, one ADC input and no DAC.
const CHIP: ChipDescription = ChipDescription::generic(8, 1, 0);

/// The wiring of the supply on the pads of this chip.
const WIRING: Wiring = Wiring {
    timer: CHIP.power_timer(0),
    gate: LegPins { high: CHIP.output_pin(1), low: CHIP.output_pin(2) },
    vout: CHIP.adc_pin(0),
    enable: CHIP.output_pin(3),
    i2c: I2cPins { bus: CHIP.i2c_bus(0), sda: CHIP.open_drain_pin(4), scl: CHIP.open_drain_pin(5) },
    uart: UartPins { port: CHIP.uart_port(2), tx: CHIP.output_pin(6), rx: CHIP.input_pin(7) },
};

/// The supply bound to the simulated chip.
struct BenchSupply;

impl SimulatedFirmware for BenchSupply {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(chip: Simulated) -> ! {
        Supply::run(chip, &WIRING)
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<BenchSupply>()
}
