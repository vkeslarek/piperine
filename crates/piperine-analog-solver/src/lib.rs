//! The analog numeric engine: the error taxonomy (`error`), the circuit-agnostic linear algebra (`math`) and the device
//! assembly (`device`) that turns the terms and partials of ABI devices into stamps, and the secant step of crossing
//! location (`crossing`). It names no digital concept and depends on no crate of the workspace but `piperine-abi`.
//!
//! - `netlist`: the naming of nodes and branch currents as unknowns of the system (`AnalogNetlist`);
//! - `configuration`, `tolerances`: the typed knobs of a run, and the tolerances of every analysis;
//! - `convergence`: the escalation of an operating point and the timestep controller of a transient;
//! - `stamp_validation`: the refusal of a non-finite stamp, naming its branch.
//! - `terms`: the term histories kept beside the assembly, the real of a `LAST_ACCEPTED` term (ABI §6.1.2).
//!
//! Data path: `AnalogNetlist` → `Assembly` (the stamps of the devices) → `NewtonRaphsonSolver` (the solve), whose failures
//! are an `AnalogError`.

#![deny(missing_docs)]

pub mod configuration;
pub mod convergence;
pub mod crossing;
pub mod device;
pub mod error;
pub mod math;
pub mod netlist;
pub mod stamp_validation;
mod terms;
pub mod tolerances;
