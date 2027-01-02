//! The simulator's target: two tasks on the generic chip, an echo on a serial port and a blink.

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::hal::digital::StatefulOutputPin;
use piperine_embedded::hal_async::delay::DelayNs;
use piperine_embedded::{Chip, ChipDescription, Level, PinId, ProvidesGpio, ProvidesUart, io_async};
use piperine_mcu::executor::TaskSet;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The two tasks bound to their chip.
pub struct Tasks;

impl SimulatedFirmware for Tasks {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let pins = UartPins { port: Self::DESCRIPTION.uart_port(0), tx: PinId(4), rx: PinId(5) };
        let mut uart = chip.uart(pins, &UartConfig::default().with_baud(115_200)).expect("the port is free");
        let mut led = chip.output(PinId(0), Level::Low).expect("an output");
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

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Tasks>()
}
