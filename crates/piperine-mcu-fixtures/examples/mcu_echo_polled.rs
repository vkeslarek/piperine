//! The fixture library `mcu_echo_polled`: the serial echo by polled calls. With pad 8 high at the start it echoes nothing: it
//! starts the watchdog and feeds it no more after 1 ms.

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::{ProvidesGpio, ProvidesUart};
use piperine_embedded::configuration::Pull;
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::digital::InputPin;
use piperine_embedded::hal_nb::serial;
use piperine_embedded::nb;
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

    /// Starves the watchdog.
    fn starve(_chip: Simulated) -> ! {
        panic!("not built yet (mcu-toolkit T55): a firmware that does not feed the watchdog")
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
