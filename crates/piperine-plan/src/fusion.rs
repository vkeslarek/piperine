//! The fusion plan of a design (`digital-performance` DP-P5, design.md §8.1): which placed instances run as
//! one fused unit instead of one device each, grouped into domains. It reads the `Ir` and the body plans and
//! writes neither: the POM and the IR keep what the author wrote, and every fused, flattened or ordered
//! structure lives in the side table this module builds.
//!
//! - `exclusion`: which instances may be fused, and why each one left out is left out.

mod exclusion;

pub use exclusion::{FusionCandidates, FusionExclusion, InstanceStanding};
