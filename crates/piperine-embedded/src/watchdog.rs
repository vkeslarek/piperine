//! The watchdog, which `embedded-hal` 1.0 leaves out.

/// A watchdog that runs: it resets the firmware when it is not fed in time, and nothing stops it.
pub trait Watchdog {
    /// Starts the timeout again.
    fn feed(&mut self);
}
