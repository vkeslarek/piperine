//! The critical section of the crate `critical-section` on the simulated chip: the two symbols it calls, written by hand,
//! which mask the interrupts of the firmware the calling thread runs.
//!
//! On a thread that runs no firmware, such as a unit test of a driver, a section is a plain lock.

use critical_section::RawRestoreState;

/// Enters a critical section.
#[unsafe(no_mangle)]
extern "Rust" fn _critical_section_1_0_acquire() -> RawRestoreState {
    panic!("not built yet (mcu-toolkit T50): the start of a critical section")
}

/// Leaves a critical section.
#[unsafe(no_mangle)]
extern "Rust" fn _critical_section_1_0_release(_state: RawRestoreState) {
    panic!("not built yet (mcu-toolkit T50): the end of a critical section")
}
