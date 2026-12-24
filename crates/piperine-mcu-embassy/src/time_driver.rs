//! The time driver of Embassy, over the clock of the firmware this thread runs: its tick is a microsecond of simulated
//! time.

use std::task::Waker;

// The crate that calls the two symbols, and the clock they read.
use embassy_time_driver as _;
use piperine_mcu as _;

/// The simulated microseconds since the firmware started.
#[unsafe(no_mangle)]
fn _embassy_time_now() -> u64 {
    panic!("not built yet (mcu-toolkit T54): the time of Embassy")
}

/// Wakes `waker` at the microsecond `at`.
#[unsafe(no_mangle)]
fn _embassy_time_schedule_wake(_at: u64, _waker: &Waker) {
    panic!("not built yet (mcu-toolkit T54): an alarm of Embassy")
}
