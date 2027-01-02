//! The simulator's target: a firmware that feeds its watchdog once and then forgets.

use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::watchdog::Watchdog;
use piperine_embedded::{Chip, ChipDescription, Duration, Level, PinId, ProvidesGpio, ProvidesWatchdog};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware bound to its chip.
pub struct Forgetful;

impl SimulatedFirmware for Forgetful {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let _led = chip.output(PinId(0), Level::High).expect("an output");
        let mut delay = chip.delay();
        let mut watchdog = chip.watchdog(Duration::milliseconds(50)).expect("the chip has a watchdog");
        delay.delay_ms(10);
        watchdog.feed();
        loop {
            delay.delay_ms(1);
        }
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Forgetful>()
}
