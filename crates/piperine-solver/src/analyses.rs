//! The analyses layer (design §1/§2 — Scheme B): one module per analysis,
//! each holding both its request/state types (what element and host
//! exchange) and its driver (how it runs). The run configuration every
//! driver speaks — `Context` (immutable `Tolerances`) and `Policy`
//! (per-analysis convergence tunables, MD-04) — lives in `context.rs`, the
//! `Solver` host entry that hands out the analyses in `solver.rs`, the
//! tunable literals in `configuration.rs`, and the Newton/homotopy/stepper
//! machinery in `convergence.rs`. A driver may call down into `analog`,
//! `digital`, `math`, and read config — never sideways into another
//! analysis, never up into the host.

pub mod ac;
pub(crate) mod adapters;
pub mod adjoint;
pub mod context;
pub mod dc;
pub mod gradient;
pub mod noise;
pub mod pss;
pub mod pz;
pub mod finite_difference_sensitivity;
pub(crate) mod held_nodes;
pub mod last_instant;
mod parameter_reach;
mod pencil;
pub mod sensitivity;
mod small_signal;
pub mod solver;
pub mod sp;
#[cfg(test)]
mod test_devices;
pub mod tf;
pub mod transfer_input;
pub mod transient;

pub use context::{ContextAnalysisKind, AnalysisContext};
pub use solver::Solver;
