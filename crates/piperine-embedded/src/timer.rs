//! A periodic timer, which `embedded-hal` 1.0 leaves out.

use crate::interrupt::InterruptSource;

/// A timer that ends a period again and again.
pub trait PeriodicTimer {
    /// Waits for the end of the present period.
    fn wait(&mut self);

    /// Whether a period has ended since the last call that said so, without waiting.
    fn elapsed(&mut self) -> bool;

    /// The interrupt of the end of a period.
    fn source(&self) -> InterruptSource;
}
