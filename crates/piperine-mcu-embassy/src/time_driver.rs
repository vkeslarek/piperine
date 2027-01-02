//! The time driver of Embassy, over the clock of the firmware this thread runs: its tick is a microsecond of simulated
//! time.

use std::rc::Rc;
use std::task::Waker;

use piperine_mcu::clock::FirmwareClock;
use piperine_mcu::tick::{CallKind, TimeUnit};

// The driver counts microseconds, Embassy's default. An application that turns on another `tick-hz-…` feature does not build,
// rather than run at another speed.
const _: () = assert!(embassy_time_driver::TICK_HZ == 1_000_000, "the simulated chip serves embassy-time at its default rate, 1 MHz");

/// The driver of the firmware on this thread.
struct FirmwareTimeDriver;

impl FirmwareTimeDriver {
    /// The clock of the firmware on this thread. On any other thread the time of Embassy is a panic: there is no answer.
    fn clock() -> Rc<FirmwareClock> {
        match FirmwareClock::current() {
            Some(clock) => clock,
            None => panic!("embassy-time was used on a thread that runs no firmware"),
        }
    }
}

/// The simulated microseconds since the firmware started, rounded down. The question is a call of the kind register, so a loop
/// that asks for the time and nothing else still advances it.
#[unsafe(no_mangle)]
extern "Rust" fn _embassy_time_now() -> u64 {
    let clock = FirmwareTimeDriver::clock();
    let at = clock.call(CallKind::Register);
    clock.timing().resolution.whole_units(at, TimeUnit::Microsecond)
}

/// Wakes `waker` at the microsecond `at`. One past the last tick of the resolution never comes, in a run either.
#[unsafe(no_mangle)]
extern "Rust" fn _embassy_time_schedule_wake(at: u64, waker: &Waker) {
    let clock = FirmwareTimeDriver::clock();
    if let Some(instant) = clock.timing().resolution.units_up(at, TimeUnit::Microsecond) {
        clock.wake_at(instant, waker.clone());
    }
}
