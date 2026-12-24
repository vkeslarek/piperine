//! The fixture library `mcu_echo_async`: the serial echo by futures, beside a task that blinks. With pad 8 high at the start
//! a task panics after 1 ms, and with pad 9 high a task awaits a rise of pad 10 and prints a line.

use std::fmt::Write;

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::{Chip, ProvidesGpio, ProvidesUart};
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::digital::{InputPin, StatefulOutputPin};
use piperine_embedded::hal_async::delay::DelayNs;
use piperine_embedded::hal_async::digital::Wait;
use piperine_embedded::io_async;
use piperine_mcu::executor::TaskSet;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use piperine_mcu_fixtures::firmwares::FixtureChip;

/// The firmware of the library.
struct AwaitedEcho;

impl AwaitedEcho {
    /// Panics in a task, after 1 ms.
    fn panic_in_a_task(mut chip: Simulated) -> ! {
        let mut delay = chip.delay();
        let task = async move {
            DelayNs::delay_ms(&mut delay, 1).await;
            panic!("the task of the fixture panics");
        };
        chip.run_tasks(TaskSet::new().with(task))
    }

    /// Prints a line at each rise of pad 10.
    fn await_edges(mut chip: Simulated) -> ! {
        let mut trigger = ProvidesGpio::input(&mut chip, PinId(10), Pull::None).expect("pad 10 is an input");
        let mut console = chip.console();
        let task = async move {
            loop {
                trigger.wait_for_rising_edge().await.expect("pad 10 has a level");
                writeln!(console, "rise").expect("a line cannot fail");
            }
        };
        chip.run_tasks(TaskSet::new().with(task))
    }

    /// Echoes each byte of the serial port, while another task moves pad 0 each 100 µs.
    fn echo(mut chip: Simulated) -> ! {
        let pins = UartPins { port: FixtureChip::DESCRIPTION.uart_port(0), tx: PinId(4), rx: PinId(5) };
        let mut uart = ProvidesUart::uart(&mut chip, pins, &UartConfig::default().with_baud(1_000_000)).expect("the port is free");
        let mut led = ProvidesGpio::output(&mut chip, PinId(0), Level::Low).expect("pad 0 is an output");
        let mut delay = chip.delay();
        let echo = async move {
            let mut buffer = [0; 8];
            loop {
                let count = io_async::Read::read(&mut uart, &mut buffer).await.expect("a byte with no fault");
                io_async::Write::write(&mut uart, &buffer[..count]).await.expect("a write cannot fail");
            }
        };
        let blink = async move {
            loop {
                DelayNs::delay_us(&mut delay, 100).await;
                led.toggle().expect("a write cannot fail");
            }
        };
        chip.run_tasks(TaskSet::new().with(echo).with(blink))
    }
}

impl SimulatedFirmware for AwaitedEcho {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn run(mut chip: Simulated) -> ! {
        let [panics, awaits] = [8, 9].map(|pin| {
            let mut select = ProvidesGpio::input(&mut chip, PinId(pin), Pull::None).expect("a pad of the case is an input");
            select.is_high().expect("a pad of the case has a level")
        });
        match (panics, awaits) {
            (true, _) => AwaitedEcho::panic_in_a_task(chip),
            (_, true) => AwaitedEcho::await_edges(chip),
            _ => AwaitedEcho::echo(chip),
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<AwaitedEcho>()
}
