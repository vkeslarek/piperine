//! The fixture library `mcu_legacy`: a driver of `embedded-hal` 0.2 alone, through `embedded-hal-compat`.

use std::fmt::Write as _;
use embedded_hal_compat::ReverseCompat as _;
use piperine_embedded::Hertz;
use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::{ProvidesI2c};
use piperine_embedded::chip::Chip as _;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use sht4x_01::{Precision, Sht4x};

/// The firmware of the library.
struct LegacyReader;

impl SimulatedFirmware for LegacyReader {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let chip_description = Self::DESCRIPTION;
        let pins = I2cPins { bus: chip_description.i2c_bus(0), sda: chip_description.output_pin(0), scl: chip_description.output_pin(1) };
        let i2c = chip.i2c(pins, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("an I2C controller");
        let mut console = chip.console();
        // `sht4x` 0.1.0 knows `embedded-hal` 0.2 alone: its bus and its delay are the 0.2 views of the chip's
        let mut delay = chip.delay().reverse();
        let mut sensor = Sht4x::new(i2c.reverse());
        match sensor.measure(Precision::High, &mut delay) {
            Ok(measured) => writeln!(console, "t={} h={}", measured.temperature_milli_celsius(), measured.humidity_milli_percent()),
            Err(error) => writeln!(console, "error {error:?}"),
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
    Simulated::export::<LegacyReader>()
}
