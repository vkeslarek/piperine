//! Circuit analyses and the protocol coordinating analog and digital solvers.
//!
//! The solver binds devices to a circuit and exposes analysis results to hosts.
//! `device_authoring` exposes device binding, `prelude` gathers the host-facing types, and
//! `protocol` coordinates the analog and digital sides. The `circuit` (builder, instance, nets) and the
//! `analyses` (DC, transient, AC, noise, sensitivity, adjoint, pole-zero, PSS) are private and reached through `prelude`.
//!
//! Data path: `CircuitBuilder` → `CircuitInstance` → `Protocol` → `TransientSolver`.
#![deny(missing_docs)]

pub(crate) mod analyses;
pub(crate) mod circuit;
pub mod device_authoring;
pub mod prelude;
pub mod protocol;

pub use prelude::*;
