//! The fixture library `mcu_quiet`: a firmware that waits in polls of 100 ns while the chip listens. Two straps, read
//! once, choose what listens, and a third, pad 7, makes pad 5 change at every 50th poll instead of every 10 000th:
//!
//! | pad 0 | pad 1 | |
//! |---|---|---|
//! | high | low | a serial port of 115 200 baud: pad 3 sends, pad 4 receives |
//! | high | high | the same, and an edge interrupt on pad 2, which nothing drives: a watch with no latency |
//! | low | low | nothing |
//!
//! Each byte received changes pad 6 and is printed with the instant the firmware took it.

use std::fmt::Write;

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::{InputPin, OutputPin, StatefulOutputPin};
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::io::{Read, ReadReady};
use piperine_embedded::{Chip, Edge, Level, ProvidesGpio, ProvidesInterrupts, ProvidesUart, Pull};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The chip: the generic one with 24 pads, one ADC input and no DAC.
const CHIP: ChipDescription = ChipDescription::generic(24, 1, 0);

/// The firmware.
struct QuietWait;

impl QuietWait {
    /// Nothing: the interrupt is there to be watched for.
    fn ignore(_source: InterruptSource) {}
}

impl SimulatedFirmware for QuietWait {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut listen = chip.input(CHIP.input_pin(0), Pull::None).expect("pad 0 is an input");
        let mut watch = chip.input(CHIP.input_pin(1), Pull::None).expect("pad 1 is an input");
        let mut often = chip.input(CHIP.input_pin(7), Pull::None).expect("pad 7 is an input");
        chip.delay().delay_us(1);
        let beat_polls = if often.is_high().unwrap_or(false) { 50 } else { 10_000 };
        let mut port = listen.is_high().unwrap_or(false).then(|| {
            let pins = UartPins { port: CHIP.uart_port(0), tx: CHIP.output_pin(3), rx: CHIP.input_pin(4) };
            chip.uart(pins, &UartConfig::default().with_baud(115_200)).expect("the serial port")
        });
        if watch.is_high().unwrap_or(false) {
            let source = InterruptSource::Pin(PinId(2), Edge::Rising);
            chip.interrupts().on(source, QuietWait::ignore);
            chip.interrupts().enable(source);
        }
        let mut beat = chip.output(CHIP.output_pin(5), Level::Low).expect("pad 5 is an output");
        let mut taken = chip.output(CHIP.output_pin(6), Level::Low).expect("pad 6 is an output");
        let mut console = chip.console();
        let mut delay = chip.delay();
        let mut polls = 0_u32;
        loop {
            delay.delay_ns(100);
            polls += 1;
            if polls % beat_polls == 0 {
                beat.toggle().expect("a write");
            }
            if let Some(port) = &mut port
                && port.read_ready().unwrap_or(false)
            {
                let mut byte = [0_u8];
                port.read_exact(&mut byte).expect("a byte");
                taken.toggle().expect("a write");
                writeln!(console, "took {} at {} us", byte[0], chip.uptime_us()).expect("a line");
            }
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<QuietWait>()
}
