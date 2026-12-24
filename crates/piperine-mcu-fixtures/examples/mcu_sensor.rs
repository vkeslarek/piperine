//! The fixture library `mcu_sensor`: a chip that is a sensor (the target side of I2C and of SPI), or the chip that reads
//! it.
//!
//! Pad 7 high: the sensor. SPI on pads 0 (clock), 1 (MOSI), 2 (MISO) and 3 (select); I2C on pads 5 (data) and 6 (clock).
//! The sensor is at I2C address 0x44 with two bytes, `5A C3`, at register 0; over SPI it answers a selection with `00`
//! while the command goes out, then the two bytes.

use std::fmt::Write;
use std::rc::Rc;
use std::cell::RefCell;

use piperine_embedded::bus::{I2cConfig, I2cPins, SpiConfig, SpiPins};
use piperine_embedded::chip::{Chip, ProvidesGpio, ProvidesI2c, ProvidesSpi};
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::InputPin;
use piperine_embedded::hal::i2c::I2c;
use piperine_embedded::hal::spi::{Operation, SpiDevice};
use piperine_mcu::drivers::spi_device::SimulatedSpiDevice;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::PadMask;
use piperine_mcu::peripherals::i2c_target_port::{I2cTargetPort, TargetRequest};
use piperine_mcu::peripherals::spi_target_port::SpiTargetPort;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The chip of the library: 32 pads, one ADC input and one DAC output.
const CHIP: ChipDescription = ChipDescription::generic(32, 1, 1);

/// The sensor's registers.
const REGISTERS: [u8; 2] = [0x5A, 0xC3];

/// The firmware of the library.
struct SensorFirmware;

impl SensorFirmware {
    /// The pins of the SPI bus.
    fn spi_pins() -> SpiPins {
        SpiPins { bus: CHIP.spi_bus(0), sck: PinId(0), mosi: Some(PinId(1)), miso: Some(PinId(2)) }
    }

    /// The pins of the I2C bus.
    fn i2c_pins() -> I2cPins {
        I2cPins { bus: CHIP.i2c_bus(0), sda: PinId(5), scl: PinId(6) }
    }

    /// What a selection of the sensor gives: nothing while the command goes out, then the registers.
    fn frame() -> Vec<u8> {
        vec![0x00, REGISTERS[0], REGISTERS[1]]
    }

    /// Answers both buses for ever.
    fn serve(mut chip: Simulated) -> ! {
        let i2c = chip.i2c_target(SensorFirmware::i2c_pins(), 0x44).expect("the bus is free");
        let spi = chip.spi_target(SensorFirmware::spi_pins(), PinId(3), &SpiConfig::default()).expect("the bus is free");
        spi.change(|target| target.reply(SensorFirmware::frame()));
        let clock = Rc::clone(chip.clock());
        let mut register = 0;
        loop {
            clock.block_until(None, PadMask::NONE, &mut |_| i2c.ask(|target| I2cTargetPort::is_done(target)) || spi.ask(|target| SpiTargetPort::is_done(target)));
            while let Some(request) = i2c.ask(I2cTargetPort::take) {
                match request {
                    TargetRequest::Written(bytes) => register = bytes.first().map_or(register, |byte| usize::from(*byte)),
                    TargetRequest::Read => {
                        let bytes = REGISTERS.get(register..).filter(|bytes| !bytes.is_empty()).expect("the register read exists").to_vec();
                        i2c.change(|target| target.reply(bytes));
                    }
                }
            }
            while spi.ask(SpiTargetPort::take).is_some() {
                spi.change(|target| target.reply(SensorFirmware::frame()));
            }
        }
    }

    /// Reads the two bytes over I2C, then over SPI, prints both and idles.
    fn read(mut chip: Simulated) -> ! {
        let mut i2c = chip.i2c(SensorFirmware::i2c_pins(), &I2cConfig::default()).expect("the bus is free");
        let bus = chip.spi(SensorFirmware::spi_pins(), &SpiConfig::default()).expect("the bus is free");
        let select = chip.output(PinId(3), Level::High).expect("the pad is an output");
        let mut device = SimulatedSpiDevice::new(Rc::new(RefCell::new(bus)), select, chip.delay());
        chip.delay_us(50);
        let mut over_i2c = [0u8; 2];
        let asked = i2c.write_read(0x44u8, &[0x00], &mut over_i2c);
        writeln!(chip.console(), "i2c {asked:?} {over_i2c:02x?}").expect("a line cannot fail");
        let mut over_spi = [0u8; 2];
        let read = device.transaction(&mut [Operation::Write(&[0x0F]), Operation::Read(&mut over_spi)]);
        writeln!(chip.console(), "spi {read:?} {over_spi:02x?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

impl SimulatedFirmware for SensorFirmware {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut role = chip.input(PinId(7), Pull::None).expect("pad 7 is an input");
        chip.delay_us(1);
        if role.is_high().expect("the strap is tied") {
            SensorFirmware::serve(chip)
        } else {
            SensorFirmware::read(chip)
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<SensorFirmware>()
}
