//! Circuit analyses and the protocol coordinating analog and digital solvers.
//!
//! The solver binds devices to a circuit and exposes analysis results to hosts.
//! `abi` exposes device binding, `prelude` gathers the host-facing types, and
//! `protocol` coordinates the analog and discrete sides.
#![deny(missing_docs)]

pub(crate) mod analyses;
pub(crate) mod circuit;
pub mod abi;
pub mod prelude;
pub mod protocol;

pub use prelude::*;
