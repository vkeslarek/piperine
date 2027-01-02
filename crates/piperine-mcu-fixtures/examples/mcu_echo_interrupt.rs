//! The fixture library `mcu_echo_interrupt`: the serial echo by interrupts. With pad 8 high at the start it panics in the
//! handler of a rise of pad 10, and with pad 9 high that handler never returns.

use std::cell::RefCell;

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::{ProvidesGpio, ProvidesInterrupts, ProvidesUart};
use piperine_embedded::configuration::{Edge, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::InputPin;
use piperine_embedded::hal_nb::serial;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::nb;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use piperine_mcu_fixtures::firmwares::FixtureChip;

/// The firmware of the library.
struct InterruptEcho;

impl InterruptEcho {
    /// The handler that panics.
    fn panics(_source: InterruptSource) {
        panic!("the handler of the fixture panics");
    }

    /// The handler that never returns and never calls the chip. The machine sleeps in it: the thread outlives the run.
    fn spins(_source: InterruptSource) {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    /// Serves the rises of pad 10 with `handler`, asleep between them.
    fn serve(mut chip: Simulated, handler: fn(InterruptSource)) -> ! {
        let _trigger = chip.input(PinId(10), Pull::None).expect("pad 10 is an input");
        let source = InterruptSource::Pin(PinId(10), Edge::Rising);
        chip.interrupts().on(source, handler);
        chip.interrupts().enable(source);
        loop {
            chip.delay_ms(1);
        }
    }

    /// Echoes each byte of the serial port from the handler of its reception; the main code sleeps.
    fn echo(mut chip: Simulated) -> ! {
        let pins = UartPins { port: FixtureChip::DESCRIPTION.uart_port(0), tx: PinId(4), rx: PinId(5) };
        let uart = chip.uart(pins, &UartConfig::default().with_baud(1_000_000)).expect("the port is free");
        let received = uart.handle().ask(|port| port.source());
        let halves = RefCell::new(uart.split());
        chip.interrupts().on_closure(received, move |_| {
            let (receiver, sender) = &mut *halves.borrow_mut();
            loop {
                match serial::Read::read(receiver) {
                    Ok(byte) => serial::Write::write(sender, byte).expect("the sender has room"),
                    Err(nb::Error::WouldBlock) => return,
                    Err(nb::Error::Other(fault)) => panic!("a byte with no fault: {fault:?}"),
                }
            }
        });
        chip.interrupts().enable(received);
        loop {
            chip.delay_ms(1);
        }
    }
}

impl SimulatedFirmware for InterruptEcho {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn run(mut chip: Simulated) -> ! {
        let [panics, spins] = [8, 9].map(|pin| {
            let mut select = chip.input(PinId(pin), Pull::None).expect("a pad of the case is an input");
            select.is_high().expect("a pad of the case has a level")
        });
        match (panics, spins) {
            (true, _) => InterruptEcho::serve(chip, InterruptEcho::panics),
            (_, true) => InterruptEcho::serve(chip, InterruptEcho::spins),
            _ => InterruptEcho::echo(chip),
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<InterruptEcho>()
}
