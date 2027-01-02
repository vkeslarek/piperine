//! The fixture library `mcu_pmsx003`: the crate `pmsx003`, unmodified, over `embedded-io` 0.6.

use std::fmt::Write as _;
use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::{ProvidesUart};
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use pmsx003::PmsX003Sensor;

/// The firmware of the library.
struct ParticleReader;

impl SimulatedFirmware for ParticleReader {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let chip_description = Self::DESCRIPTION;
        let pins = UartPins { port: chip_description.uart_port(0), tx: chip_description.output_pin(0), rx: chip_description.input_pin(1) };
        let uart = chip.uart(pins, &UartConfig::default().with_baud(9600)).expect("a serial port");
        let mut console = chip.console();
        let mut sensor = PmsX003Sensor::new(uart);
        match sensor.read() {
            Ok(frame) => writeln!(console, "pm1_0={} pm2_5={} pm10={}", frame.pm1_0, frame.pm2_5, frame.pm10),
            Err(_) => writeln!(console, "error"),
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
    Simulated::export::<ParticleReader>()
}
