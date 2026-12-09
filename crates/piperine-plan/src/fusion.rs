//! The fusion plan of a design (`digital-performance` DP-P5, design.md §8.1): which placed instances run as
//! one fused unit instead of one device each, grouped into domains. It reads the `Ir` and the body plans and
//! writes neither: the POM and the IR keep what the author wrote, and every fused, flattened or ordered
//! structure lives in the side table this module builds.
//!
//! - `exclusion`: which instances may be fused, and why each one left out is left out;
//! - `nets`: what each instance reads, defines, commits and watches; `grouping`: the candidates grouped into domains;
//! - `state`: the edge of a domain and the flat layout of its own nets; `order`: the static order of its definitions,
//!   its schedule as runs of one kernel, and the sites of its records.

mod exclusion;
mod grouping;
mod nets;
mod order;
mod state;

pub use exclusion::{FusionCandidates, FusionExclusion, InstanceStanding};
pub use grouping::{DomainGrouping, FusedDomain};
pub use order::{FusedOrder, FusedSchedule, FusedSite, FusedSites, ScheduleRun};
pub use nets::{FunctionNets, FusedNet, FusionInputs, InstanceNets, NetUsage};
pub use state::{BoundaryInput, BoundaryOutput, BoundarySource, FusedBoundary, FusedSlot, FusedState, MemberReaction, ReadAspects, SlotWriter, StateByte};
