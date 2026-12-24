//! The fixture library `mcu_shared_bus`: devices that share a bus, through the kit's own device or `embedded-hal-bus`.
//!
//! Pad 7 high: two devices on the SPI bus, one otherwise. Pad 8 high: the wrappers of `embedded-hal-bus` in place of the
//! kit's handles (`ExclusiveDevice` for one device, `RefCellDevice` for two, and `i2c::RefCellDevice`).
//! SPI on pads 0 (clock), 1 (MOSI) and 2 (MISO), selects 3 and 4; I2C on pads 5 (data) and 6 (clock).

use std::cell::RefCell;
use std::fmt::Write;
use std::rc::Rc;

use embedded_hal_bus::i2c::RefCellDevice as SharedI2c;
use embedded_hal_bus::spi::{ExclusiveDevice, RefCellDevice};
use piperine_embedded::bus::{I2cConfig, I2cPins, SpiConfig, SpiPins};
use piperine_embedded::chip::{Chip, ProvidesGpio, ProvidesI2c, ProvidesSpi};
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::InputPin;
use piperine_embedded::hal::i2c::I2c;
use piperine_embedded::hal::spi::{Operation, SpiDevice};
use piperine_mcu::drivers::gpio::SimulatedOutput;
use piperine_mcu::drivers::spi_device::SimulatedSpiDevice;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The chip of the library: 32 pads, one ADC input and one DAC output.
const CHIP: ChipDescription = ChipDescription::generic(32, 1, 1);

/// The firmware of the library.
struct SharedBus;

impl SharedBus {
    /// One transaction with the first device: a command, two bytes read, a pause and another command.
    fn first<D: SpiDevice>(device: &mut D) -> bool {
        let mut read = [0u8; 2];
        device.transaction(&mut [Operation::Write(&[0x9F]), Operation::Read(&mut read), Operation::DelayNs(2_000), Operation::Write(&[0x06])]).is_ok()
    }

    /// One command to the second device.
    fn second<D: SpiDevice>(device: &mut D) -> bool {
        device.write(&[0x42]).is_ok()
    }

    /// A read of a register of a target that is not there.
    fn ask<I: I2c>(i2c: &mut I) -> bool {
        let mut read = [0u8; 2];
        i2c.write_read(0x44u8, &[0xFD], &mut read).is_ok()
    }

    /// The select of a device on pad `pin`, high.
    fn select(chip: &mut Simulated, pin: u8) -> SimulatedOutput {
        chip.output(PinId(pin), Level::High).expect("the pad is an output")
    }
}

impl SimulatedFirmware for SharedBus {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut many = chip.input(PinId(7), Pull::None).expect("pad 7 is an input");
        let mut wrapped = chip.input(PinId(8), Pull::None).expect("pad 8 is an input");
        chip.delay_us(1);
        let many = many.is_high().expect("the strap is tied");
        let wrapped = wrapped.is_high().expect("the strap is tied");
        let spi = SpiPins { bus: CHIP.spi_bus(0), sck: PinId(0), mosi: Some(PinId(1)), miso: Some(PinId(2)) };
        let spi = chip.spi(spi, &SpiConfig::default()).expect("the bus is free");
        let i2c = I2cPins { bus: CHIP.i2c_bus(0), sda: PinId(5), scl: PinId(6) };
        let i2c = chip.i2c(i2c, &I2cConfig::default()).expect("the bus is free");
        let found = match (many, wrapped) {
            (false, false) => {
                let select = SharedBus::select(&mut chip, 3);
                let mut device = SimulatedSpiDevice::new(Rc::new(RefCell::new(spi)), select, chip.delay());
                let mut i2c = i2c;
                [SharedBus::first(&mut device), true, SharedBus::ask(&mut i2c)]
            }
            (false, true) => {
                let select = SharedBus::select(&mut chip, 3);
                let mut device = ExclusiveDevice::new(spi, select, chip.delay()).expect("the select goes high");
                let wire = RefCell::new(i2c);
                [SharedBus::first(&mut device), true, SharedBus::ask(&mut SharedI2c::new(&wire))]
            }
            (true, false) => {
                let bus = Rc::new(RefCell::new(spi));
                let (select, other) = (SharedBus::select(&mut chip, 3), SharedBus::select(&mut chip, 4));
                let mut device = SimulatedSpiDevice::new(Rc::clone(&bus), select, chip.delay());
                let mut neighbour = SimulatedSpiDevice::new(bus, other, chip.delay());
                let mut i2c = i2c;
                [SharedBus::first(&mut device), SharedBus::second(&mut neighbour), SharedBus::ask(&mut i2c)]
            }
            (true, true) => {
                let bus = RefCell::new(spi);
                let (select, other) = (SharedBus::select(&mut chip, 3), SharedBus::select(&mut chip, 4));
                let mut device = RefCellDevice::new(&bus, select, chip.delay()).expect("the select goes high");
                let mut neighbour = RefCellDevice::new(&bus, other, chip.delay()).expect("the select goes high");
                let wire = RefCell::new(i2c);
                [SharedBus::first(&mut device), SharedBus::second(&mut neighbour), SharedBus::ask(&mut SharedI2c::new(&wire))]
            }
        };
        writeln!(chip.console(), "{found:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<SharedBus>()
}
