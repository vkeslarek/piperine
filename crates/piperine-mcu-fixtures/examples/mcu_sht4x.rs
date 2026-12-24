//! The fixture library `mcu_sht4x`: the crate `sht4x`, unmodified, over I2C.

use std::fmt::Write as _;
use piperine_embedded::Hertz;
use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::{ProvidesI2c};
use piperine_embedded::chip::Chip as _;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::i2c::Error as _;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use sht4x::{Precision, Sht4x};

/// The firmware of the library.
struct Sht4xReader;

impl SimulatedFirmware for Sht4xReader {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let chip_description = Self::DESCRIPTION;
        let fast = I2cConfig::default().with_frequency(Hertz::kilo(400));
        // one sensor whose controller waits for a slow clock, and one whose controller gives a held clock 10 us
        let buses = [(0, 0, 1, fast), (1, 8, 9, fast.with_timeout_us(10))];
        let mut sensors = buses.map(|(bus, sda, scl, config)| {
            let pins = I2cPins { bus: chip_description.i2c_bus(bus), sda: chip_description.output_pin(sda), scl: chip_description.output_pin(scl) };
            Sht4x::new(chip.i2c(pins, &config).expect("an I2C controller"))
        });
        let mut delay = chip.delay();
        let mut console = chip.console();
        for sensor in &mut sensors {
            match sensor.measure(Precision::High, &mut delay) {
                Ok(measured) => writeln!(console, "t={} h={}", measured.temperature_milli_celsius(), measured.humidity_milli_percent()),
                Err(sht4x::Error::I2c(fault)) => writeln!(console, "bus fault {:?}", fault.kind()),
                Err(error) => writeln!(console, "error {error:?}"),
            }
            .expect("a line cannot fail");
        }
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Sht4xReader>()
}
