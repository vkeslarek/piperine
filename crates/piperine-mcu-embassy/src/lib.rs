//! Embassy on the simulated chip: the application of a real board, its tasks unchanged, in simulated time.
//!
//! Module map: `executor` (`Executor`, Embassy's raw executor over the firmware's one wait, and the pender it calls);
//! `time_driver` (the two symbols of `embassy-time-driver`, over the firmware's clock).
//!
//! Data path: a task of Embassy wakes → the pender marks `Executor` for a poll → while no task is ready the thread is in
//! the wait of the `FirmwareClock`, which the time driver gives the next alarm.

#![deny(missing_docs)]

pub mod executor;
pub mod time_driver;

pub use executor::Executor;
