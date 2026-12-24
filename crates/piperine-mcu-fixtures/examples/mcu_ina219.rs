//! The fixture library `mcu_ina219`: the crate `ina219`, unmodified, over I2C.

use std::fmt::Write as _;
use ina219::SyncIna219;
use ina219::address::Address;
use ina219::calibration::UnCalibrated;
use piperine_embedded::Hertz;
use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::{ProvidesI2c};
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct PowerMonitorReader;

impl SimulatedFirmware for PowerMonitorReader {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let chip_description = Self::DESCRIPTION;
        let pins = I2cPins { bus: chip_description.i2c_bus(0), sda: chip_description.output_pin(0), scl: chip_description.output_pin(1) };
        let i2c = chip.i2c(pins, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("an I2C controller");
        let mut console = chip.console();
        let address = Address::from_byte(0x40).expect("0x40 is an address of the part");
        let mut monitor = SyncIna219::new_unchecked(i2c, address, UnCalibrated);
        match (monitor.bus_voltage(), monitor.shunt_voltage()) {
            (Ok(bus), Ok(shunt)) => writeln!(console, "bus={} shunt={}", bus.voltage_mv(), shunt.shunt_voltage_uv()),
            (bus, shunt) => writeln!(console, "error {bus:?} {shunt:?}"),
        }
        .expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<PowerMonitorReader>()
}
