//! The fixture library `mcu_idle`: the same beat of one pad, with something more that the levels of the pads 40 and 41 choose
//! at the start, so that two runs differ by that alone.
//!
//! With both low, nothing more. With 40 high, a UART, an I2C and an SPI bus taken and never used. With 41 high, a short
//! delay over and over, one meeting with the simulator each. With both high, a PWM.

use piperine_embedded::bus::{I2cConfig, I2cPins, SpiConfig, SpiPins, UartConfig, UartPins};
use piperine_embedded::chip::{Chip, ProvidesGpio, ProvidesI2c, ProvidesPwm, ProvidesSpi, ProvidesUart};
use piperine_embedded::configuration::{Hertz, Level, PwmConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::StatefulOutputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::{PadIndex, PadLevel};
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The chip.
const CHIP: ChipDescription = ChipDescription::GENERIC;

/// The reason of an `expect` on something the generic chip has.
const REFUSED: &str = "the generic chip has every peripheral";

/// A pad toggled each 10 ms, and what the straps add to it.
struct IdleBuses;

impl IdleBuses {
    /// The beat's half period, in microseconds.
    const HALF: u32 = 10_000;

    /// The short delay, in microseconds.
    const SHORT: u32 = 10;

    /// The beat, with the delay `step` microseconds long.
    fn beat(mut chip: Simulated, step: u32) -> ! {
        let mut pad = chip.output(CHIP.output_pin(8), Level::High).expect(REFUSED);
        loop {
            for _ in 0..IdleBuses::HALF / step {
                chip.delay_us(step);
            }
            pad.toggle().expect("a toggle cannot fail");
        }
    }
}

impl SimulatedFirmware for IdleBuses {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        match chip.clock().on_bus(|bus| [40, 41].map(|pin| bus.level(PadIndex::of(PinId(pin))) == PadLevel::High)) {
            [false, false] => IdleBuses::beat(chip, IdleBuses::HALF),
            [false, true] => IdleBuses::beat(chip, IdleBuses::SHORT),
            [true, false] => {
                let uart = UartPins { port: CHIP.uart_port(0), tx: CHIP.output_pin(20), rx: CHIP.input_pin(21) };
                let _uart = chip.uart(uart, &UartConfig::default()).expect(REFUSED);
                let i2c = I2cPins { bus: CHIP.i2c_bus(0), sda: CHIP.open_drain_pin(27), scl: CHIP.open_drain_pin(28) };
                let _i2c = chip.i2c(i2c, &I2cConfig::default()).expect(REFUSED);
                let spi = SpiPins { bus: CHIP.spi_bus(0), sck: CHIP.output_pin(24), mosi: Some(CHIP.output_pin(25)), miso: Some(CHIP.input_pin(26)) };
                let _spi = chip.spi(spi, &SpiConfig::default()).expect(REFUSED);
                IdleBuses::beat(chip, IdleBuses::HALF)
            }
            [true, true] => {
                let mut pwm = chip.pwm(CHIP.timer(0), CHIP.output_pin(30), &PwmConfig::default().with_frequency(Hertz::kilo(50))).expect(REFUSED);
                pwm.set_duty_cycle_percent(50).expect("50 is a duty");
                IdleBuses::beat(chip, IdleBuses::HALF)
            }
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<IdleBuses>()
}
