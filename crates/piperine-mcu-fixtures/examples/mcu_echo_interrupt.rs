//! The fixture library `mcu_echo_interrupt`: the serial echo by interrupts. With pad 8 high at the start it panics in the
//! handler of a rise of pad 10, and with pad 9 high that handler never returns.

use piperine_embedded::chip::{ProvidesGpio, ProvidesInterrupts};
use piperine_embedded::configuration::{Edge, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::InputPin;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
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

    /// The handler that never returns and calls nothing.
    fn spins(_source: InterruptSource) {
        loop {
            std::hint::spin_loop();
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

    /// Echoes each byte of the serial port.
    fn echo(_chip: Simulated) -> ! {
        panic!("not built yet (mcu-toolkit T53): the echo by interrupts")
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
