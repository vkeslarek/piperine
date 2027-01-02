//! The fixture library `mcu_conformance`: the conformance suite on the simulated chip with the ESP32's description, and
//! the small firmwares the tests of the described chips run beside it. Two straps of the board, read once, choose:
//!
//! | GPIO39 | GPIO36 | firmware |
//! |---|---|---|
//! | low | low | the suite, on the jumpers of `Esp32Jig::WIRED` |
//! | high | low | a blink of GPIO0, 1 ms high and 1 ms low |
//! | high | high | the same, holding 1 MiB of heap, more than the chip's RAM |
//! | low | high | asks for what the chip lacks and prints each refusal |

use std::fmt::Write;

use piperine_embedded::adc::AdcConfig;
use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::conformance::Suite;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::{InputPin, OutputPin};
use piperine_embedded::{Chip, Hertz, Level, ProvidesAdc, ProvidesAdcStream, ProvidesGpio, ProvidesI2c, Pull};
use piperine_embedded_esp32::description::{ESP32_WROOM_32E, Esp32Jig};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::firmware_heap::FirmwareHeap;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The heap of the firmware, measured.
#[global_allocator]
static HEAP: FirmwareHeap = FirmwareHeap::new();

/// Constant data of 1 MiB, which the estimate of the flash must show.
static TABLE: [u8; 1 << 20] = [1; 1 << 20];

/// The chip, for the constants below.
const CHIP: ChipDescription = ESP32_WROOM_32E;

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
        // The fourth bus of the generic chip: the ESP32 has two.
        let pins = I2cPins { bus: ChipDescription::GENERIC.i2c_bus(3), sda: CHIP.open_drain_pin(21), scl: CHIP.open_drain_pin(22) };
        match chip.i2c(pins, &I2cConfig::default()) {
            Ok(_) => writeln!(console, "given: an I2C bus"),
            Err(error) => writeln!(console, "{error}"),
        }
        .expect("a line");
        match chip.adc(CHIP.adc_pin(34), &AdcConfig::default().with_resolution_bits(16)) {
            Ok(_) => writeln!(console, "given: 16 bits"),
            Err(error) => writeln!(console, "{error}"),
        }
        .expect("a line");
        match chip.adc_stream(&[CHIP.adc_pin(35)], Hertz::mega(3), &AdcConfig::default()) {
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
    const DESCRIPTION: &'static ChipDescription = &ESP32_WROOM_32E;

    fn run(mut chip: Simulated) -> ! {
        let mut first = chip.input(CHIP.input_pin(39), Pull::None).expect("GPIO39 is an input");
        let mut second = chip.input(CHIP.input_pin(36), Pull::None).expect("GPIO36 is an input");
        chip.delay().delay_us(100);
        // A strap with no decided level reads as low.
        match (first.is_high().unwrap_or(false), second.is_high().unwrap_or(false)) {
            (false, false) => Suite::run(chip, &Esp32Jig::WIRED),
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
