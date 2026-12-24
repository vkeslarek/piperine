//! The fixture library `mcu_echo_polled`: the serial echo by polled calls. With pad 8 high at the start it echoes nothing: it
//! starts the watchdog and feeds it no more after 1 ms.

use std::fmt::Write;

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::{ProvidesGpio, ProvidesUart, ProvidesWatchdog};
use piperine_embedded::configuration::{Duration, Level, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::{InputPin, OutputPin};
use piperine_embedded::hal_nb::serial;
use piperine_embedded::nb;
use piperine_embedded::watchdog::Watchdog;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;
use piperine_mcu_fixtures::firmwares::FixtureChip;

/// The firmware of the library.
struct PolledEcho;

impl PolledEcho {
    /// Echoes each byte of the serial port, polling it for the next one.
    fn echo(mut chip: Simulated) -> ! {
        let pins = UartPins { port: FixtureChip::DESCRIPTION.uart_port(0), tx: PinId(4), rx: PinId(5) };
        let mut uart = chip.uart(pins, &UartConfig::default().with_baud(1_000_000)).expect("the port is free");
        loop {
            match serial::Read::read(&mut uart) {
                Ok(byte) => serial::Write::write(&mut uart, byte).expect("the port has room"),
                Err(nb::Error::WouldBlock) => {}
                Err(nb::Error::Other(fault)) => panic!("a byte with no fault: {fault:?}"),
            }
        }
    }

    /// Starts a watchdog of 1 ms, feeds it after 0.9 ms, and never again.
    fn starve(mut chip: Simulated) -> ! {
        let mut console = chip.console();
        let mut led = chip.output(PinId(0), Level::High).expect("pad 0 is an output");
        led.set_high().expect("a write cannot fail");
        let mut watchdog = chip.watchdog(Duration::milliseconds(1)).expect("the chip has a watchdog");
        writeln!(console, "started").expect("a line cannot fail");
        chip.delay_us(900);
        watchdog.feed();
        writeln!(console, "fed").expect("a line cannot fail");
        loop {
            chip.delay_ms(10);
        }
    }
}

impl SimulatedFirmware for PolledEcho {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn run(mut chip: Simulated) -> ! {
        let mut select = chip.input(PinId(8), Pull::None).expect("the pad of the case is an input");
        if select.is_high().expect("the pad of the case has a level") { PolledEcho::starve(chip) } else { PolledEcho::echo(chip) }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<PolledEcho>()
}
