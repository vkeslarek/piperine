//! The fixture library `mcu_starts`: the smallest firmware that counts its starts in a `static` value and prints the count.
//!
//! With pad 40 high it also leaves a thread of its own, which writes that value 0.2 s of real time later. With pad 41 high it
//! asks `std` for the thread it is on, which takes one of the process's thread-local keys.

use std::fmt::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::{PadIndex, PadLevel};
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The starts of the firmware in this copy of the library.
static STARTS: AtomicU32 = AtomicU32::new(0);

/// The firmware of the library.
struct Starts;

impl SimulatedFirmware for Starts {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::GENERIC;

    fn run(mut chip: Simulated) -> ! {
        let [thread, current] = chip.clock().on_bus(|bus| [40, 41].map(|pin| bus.level(PadIndex::of(PinId(pin))) == PadLevel::High));
        writeln!(chip.console(), "start {}", STARTS.fetch_add(1, Ordering::SeqCst) + 1).expect("a line cannot fail");
        if thread {
            let late = || {
                std::thread::sleep(Duration::from_millis(200));
                STARTS.fetch_add(1, Ordering::SeqCst);
            };
            std::thread::Builder::new().name("late".to_string()).spawn(late).expect("a thread");
        }
        if current {
            std::hint::black_box(std::thread::current().id());
        }
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The library's entry (ABI §11.1).
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<Starts>()
}
