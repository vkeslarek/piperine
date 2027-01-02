//! The simulator's target: the thermometer on the generic chip.

use piperine_embedded::ChipDescription;
use piperine_embedded::bus::I2cPins;
use piperine_embedded::description::ChipLimits;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use thermometer_firmware::Thermometer;

/// The thermometer bound to its chip.
pub struct ThermometerOnChip;

impl ThermometerOnChip {
    /// The chip of this board.
    const CHIP: ChipDescription = ChipDescription {
        limits: ChipLimits { flash_bytes: Some(64 * 1024), ram_bytes: Some(8 * 1024), stack_bytes: Some(2 * 1024) },
        ..ChipDescription::GENERIC
    };
    /// The bus of the sensor: data on pin 21, clock on pin 22.
    const BUS: I2cPins = I2cPins { bus: Self::CHIP.i2c_bus(0), sda: Self::CHIP.open_drain_pin(21), scl: Self::CHIP.open_drain_pin(22) };
}

impl SimulatedFirmware for ThermometerOnChip {
    const DESCRIPTION: &'static ChipDescription = &Self::CHIP;

    fn run(mut chip: Simulated) -> ! {
        let console = chip.console();
        Thermometer::run(chip, Self::BUS, console)
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<ThermometerOnChip>()
}
