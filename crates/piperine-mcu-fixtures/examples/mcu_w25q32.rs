//! The fixture library `mcu_w25q32`: the crate `w25q32jv`, unmodified, over SPI.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;
use piperine_embedded::Level;
use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::chip::{ProvidesGpio, ProvidesSpi};
use piperine_embedded::chip::Chip as _;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_mcu::drivers::spi_device::SimulatedSpiDevice;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use w25q32jv::W25q32jv;

/// The firmware of the library.
struct FlashReader;

impl SimulatedFirmware for FlashReader {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let chip_description = Self::DESCRIPTION;
        let pins = SpiPins {
            bus: chip_description.spi_bus(0),
            sck: chip_description.output_pin(2),
            mosi: Some(chip_description.output_pin(3)),
            miso: Some(chip_description.input_pin(4)),
        };
        let bus = chip.spi(pins, &SpiConfig::default()).expect("an SPI bus");
        let select = chip.output(chip_description.output_pin(5), Level::High).expect("the select");
        let hold = chip.output(chip_description.output_pin(6), Level::High).expect("the hold");
        let protect = chip.output(chip_description.output_pin(7), Level::High).expect("the write protect");
        let device = SimulatedSpiDevice::new(Rc::new(RefCell::new(bus)), select, chip.delay());
        let mut flash = W25q32jv::new(device, hold, protect).expect("the flash");
        let mut console = chip.console();
        let mut data = [0; 4];
        match (flash.device_id(), flash.read(0x10, &mut data)) {
            (Ok(identity), Ok(())) => writeln!(console, "id={identity:?} data={data:?}"),
            (identity, read) => writeln!(console, "error {identity:?} {read:?}"),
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
    Simulated::export::<FlashReader>()
}
