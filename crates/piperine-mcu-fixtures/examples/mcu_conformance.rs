//! The fixture library `mcu_conformance`: the conformance suite on the simulated chip with a description of its own, the
//! generic chip with 40 pads, two I2C buses and claimed memory limits, and the small firmwares the tests of the described
//! chips run beside it. Two straps of the board, read once, choose:
//!
//! | GPIO39 | GPIO36 | firmware |
//! |---|---|---|
//! | low | low | the suite, on the jumpers of `BoardJig::WIRED` |
//! | high | low | a blink of GPIO0, 1 ms high and 1 ms low |
//! | high | high | the same, holding 1 MiB of heap, more than the chip's RAM |
//! | low | high | asks for what the chip lacks and prints each refusal |

use std::fmt::Write;

use piperine_embedded::adc::AdcConfig;
use piperine_embedded::bus::{I2cConfig, I2cPins, UartPins};
use piperine_embedded::conformance::{I2cJumpers, Jig, PwmJumpers, Suite};
use piperine_embedded::description::{ChipDescription, ChipLimits};
use piperine_embedded::power_pwm::LegPins;
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::{InputPin, OutputPin};
use piperine_embedded::{Chip, Hertz, Level, ProvidesAdc, ProvidesAdcStream, ProvidesGpio, ProvidesI2c, Pull};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::firmware_heap::FirmwareHeap;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The heap of the firmware, measured.
#[global_allocator]
static HEAP: FirmwareHeap = FirmwareHeap::new();

/// Constant data of 1 MiB, which the estimate of the flash must show.
static TABLE: [u8; 1 << 20] = [1; 1 << 20];

/// The chip: the generic one with 40 pads, 8 ADC inputs and two DAC outputs, two I2C buses, 4 MiB of flash and 520 KiB of
/// RAM, as a chip described outside the toolkit would state them.
const CHIP: ChipDescription = {
    let mut chip = ChipDescription::generic(40, 8, 2);
    chip.name = "TestChip";
    chip.peripherals.i2c = 2;
    chip.limits = ChipLimits { flash_bytes: Some(4 * 1024 * 1024), ram_bytes: Some(520 * 1024), stack_bytes: None };
    chip
};

/// The jumpers of the conformance suite on the board of the tests.
struct BoardJig;

impl BoardJig {
    /// The serial port 0 to the host (GPIO1 sends, GPIO3 receives); GPIO18 to GPIO35; pulls on GPIO27 (up) and GPIO26
    /// (down) with nothing wired; GPIO25 open-drain with nothing wired; GPIO23 to GPIO4 (the ADC); the PWM on GPIO16 and
    /// GPIO17, read on GPIO32 and GPIO33; the serial port 2 looped (GPIO13 to GPIO14); I2C 0 on GPIO21 and GPIO22 with
    /// pull-ups, a device at 0x44 and none at 0x13.
    const WIRED: Jig = Jig::with_console(UartPins { port: CHIP.uart_port(0), tx: CHIP.output_pin(1), rx: CHIP.input_pin(3) })
        .with_gpio_loop(CHIP.output_pin(18), CHIP.input_pin(35))
        .with_pulls(CHIP.input_pin(27), CHIP.input_pin(26))
        .with_open_drain(CHIP.open_drain_pin(25))
        .with_adc_loop(CHIP.output_pin(23), CHIP.adc_pin(4))
        .with_pwm(PwmJumpers {
            timer: CHIP.power_timer(0),
            legs: LegPins { high: CHIP.output_pin(16), low: CHIP.output_pin(17) },
            sense_high: CHIP.input_pin(32),
            sense_low: CHIP.input_pin(33),
        })
        .with_uart_loop(UartPins { port: CHIP.uart_port(2), tx: CHIP.output_pin(13), rx: CHIP.input_pin(14) })
        .with_i2c(I2cJumpers {
            pins: I2cPins { bus: CHIP.i2c_bus(0), sda: CHIP.open_drain_pin(21), scl: CHIP.open_drain_pin(22) },
            target: 0x44,
            absent: 0x13,
        });
}

/// The firmware of the library.
struct ConformanceRun;

impl ConformanceRun {
    /// The blink, holding `held` bytes of heap and reading the constant table.
    fn blink(mut chip: Simulated, held: usize) -> ! {
        let buffer = std::hint::black_box(vec![1_u8; held]);
        let entry = std::hint::black_box(&TABLE)[std::hint::black_box(0)];
        let mut output = chip.output(CHIP.output_pin(0), Level::Low).expect("GPIO0 is an output");
        let mut delay = chip.delay();
        loop {
            if entry == 1 && buffer.len() == held {
                output.set_high().expect("a write");
            }
            delay.delay_ms(1);
            output.set_low().expect("a write");
            delay.delay_ms(1);
        }
    }

    /// Asks for an I2C bus, a resolution and a sample rate the chip lacks, prints what each was refused with, and idles.
    fn ask(mut chip: Simulated) -> ! {
        let mut console = chip.console();
        // The fourth bus of the full generic chip: this one has two.
        let pins = I2cPins { bus: ChipDescription::GENERIC.i2c_bus(3), sda: CHIP.open_drain_pin(21), scl: CHIP.open_drain_pin(22) };
        match chip.i2c(pins, &I2cConfig::default()) {
            Ok(_) => writeln!(console, "given: an I2C bus"),
            Err(error) => writeln!(console, "{error}"),
        }
        .expect("a line");
        match chip.adc(CHIP.adc_pin(4), &AdcConfig::default().with_resolution_bits(16)) {
            Ok(_) => writeln!(console, "given: 16 bits"),
            Err(error) => writeln!(console, "{error}"),
        }
        .expect("a line");
        match chip.adc_stream(&[CHIP.adc_pin(5)], Hertz::mega(3), &AdcConfig::default()) {
            Ok(_) => writeln!(console, "given: 3 MHz"),
            Err(error) => writeln!(console, "{error}"),
        }
        .expect("a line");
        let mut delay = chip.delay();
        loop {
            delay.delay_ms(1_000);
        }
    }
}

impl SimulatedFirmware for ConformanceRun {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut first = chip.input(CHIP.input_pin(39), Pull::None).expect("GPIO39 is an input");
        let mut second = chip.input(CHIP.input_pin(36), Pull::None).expect("GPIO36 is an input");
        chip.delay().delay_us(100);
        // A strap with no decided level reads as low.
        match (first.is_high().unwrap_or(false), second.is_high().unwrap_or(false)) {
            (false, false) => Suite::run(chip, &BoardJig::WIRED),
            (true, false) => ConformanceRun::blink(chip, 0),
            (true, true) => ConformanceRun::blink(chip, 1 << 20),
            (false, true) => ConformanceRun::ask(chip),
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<ConformanceRun>()
}
