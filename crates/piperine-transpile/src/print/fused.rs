//! The printer of a fused unit (design.md §8.3): a domain of the fusion plan as one device
//! of the library, its members' code run in a static order over one flat state.
//!
//! - `kernel`: the members' code, once per body: one kernel per definition, per event head and per reaction, reading
//!   and writing the flat state through a row of offsets (`SlotAccess`) instead of a frame.

pub mod kernel;

pub use kernel::{KernelColumns, KernelPrinter};
