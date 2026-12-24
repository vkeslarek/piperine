//! The device ABI checked from outside: what a library that exports device types is held to, one line per check.
//!
//! - `shape_checks`: the library, its shapes and `create`.
//! - `operands`: the bytes the checks give the entries.
//! - `evaluate_checks`: the rules common to every entry, and `evaluate`.
//! - `reaction_checks`: `react`, `destroy` and threads.
//!
//! Data path: `RawDeviceType` → `LibraryConformance` → `ConformanceLine`.

#![deny(missing_docs)]

pub mod evaluate_checks;
pub mod operands;
pub mod reaction_checks;
pub mod shape_checks;
