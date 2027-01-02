//! The simulator's target: a firmware that counts its starts and never feeds its watchdog.

use core::fmt::Write;
use core::sync::atomic::{AtomicU32, Ordering};

use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::{Chip, ChipDescription, Duration, ProvidesWatchdog};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// How many times the firmware started.
static STARTS: AtomicU32 = AtomicU32::new(0);

/// The firmware bound to its chip.
pub struct Counting;

impl SimulatedFirmware for Counting {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let starts = STARTS.fetch_add(1, Ordering::Relaxed) + 1;
        let mut console = chip.console();
        let _ = writeln!(console, "start {starts}");
        let _watchdog = chip.watchdog(Duration::milliseconds(20)).expect("the chip has a watchdog");
        let mut delay = chip.delay();
        loop {
            delay.delay_ms(1);
        }
    }
}

/// The library's one entry.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Counting>()
}
