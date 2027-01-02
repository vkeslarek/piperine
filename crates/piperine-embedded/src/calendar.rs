//! The calendar (a real-time clock), which `embedded-hal` 1.0 leaves out.

use crate::interrupt::InterruptSource;

/// A clock of whole seconds since an epoch the firmware chooses.
pub trait Calendar {
    /// The seconds now.
    fn seconds(&self) -> u64;

    /// Sets the seconds.
    fn set_seconds(&mut self, seconds: u64);

    /// Sets the one alarm and gives its interrupt, raised when the clock reaches `at_seconds`.
    fn alarm(&mut self, at_seconds: u64) -> InterruptSource;
}
