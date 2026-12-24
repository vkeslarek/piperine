//! The fixture library `mcu_ds18b20`: the crates `one-wire-bus` and `ds18b20`, unmodified, on one open-drain pin.

use std::fmt::Write as _;
use ds18b20::{Ds18b20, Resolution};
use one_wire_bus::{Address, OneWire};
use piperine_embedded::Pull;
use piperine_embedded::chip::{ProvidesGpio};
use piperine_embedded::chip::Chip as _;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct ThermometerReader;

impl SimulatedFirmware for ThermometerReader {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let pin = chip.open_drain(Self::DESCRIPTION.output_pin(0), Pull::None).expect("an open-drain pin");
        let mut delay = chip.delay();
        let mut wire = OneWire::new(pin).expect("the line is released");
        let mut console = chip.console();
        // the family of the DS18B20 is the low byte of its address
        let sensor = Ds18b20::new::<core::convert::Infallible>(Address(0x28)).expect("an address of the family");
        ds18b20::start_simultaneous_temp_measurement(&mut wire, &mut delay).expect("the part answers the reset");
        Resolution::Bits12.delay_for_measurement_time(&mut delay);
        match sensor.read_data(&mut wire, &mut delay) {
            Ok(data) => writeln!(console, "t={} alarms={},{}", data.temperature, data.alarm_temp_high, data.alarm_temp_low),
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
    Simulated::export::<ThermometerReader>()
}
