//! The printer of a fused unit (design.md §8.3): a domain of the fusion plan as one device
//! of the library, its members' code run in a static order over one flat state.
//!
//! - `kernel`: the members' code, once per body: one kernel per definition, per event head and per reaction, reading
//!   and writing the flat state through a row of offsets (`SlotAccess`) instead of a frame;
//! - `layout`: where each value is in the flat state, and the places of one member's reads and writes;
//! - `place_index`: the places of a unit's nets, params, members, record sites and triggers, by key;
//! - `schedule`: the domain's schedule as static tables of rows;
//! - `tracked_ranges`: the ranges of the flat state the tracked form compares, and the range a place falls in;
//! - `unit`: the unit's module and its `DeviceImplementation`;
//! - `units`: every unit of a design, printed once, a domain whose unit is refused left to the event engine.

pub mod kernel;
pub mod layout;
pub mod place_index;
pub mod schedule;
pub mod tracked_ranges;
pub mod unit;
pub mod units;

pub use kernel::{KernelColumns, KernelPrinter};
pub use layout::{BlockRegion, EdgeRegion, MemberPlaces, WorkLayout};
pub use place_index::{NetPlace, PlaceIndex};
pub use schedule::{RunKind, ScheduleTable, SchedulePrinter};
pub use tracked_ranges::TrackedRanges;
pub use unit::{FusedModule, FusedUnitPrinter};
pub use units::FusedUnits;
