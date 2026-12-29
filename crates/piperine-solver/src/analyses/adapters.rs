//! The adapters that let `Protocol` drive the real sub-solvers
//! (`solver-abi-integration`, design "The two adapters"). Each converts and
//! forwards: `DigitalSolverAdapter` (`digital`) is the discrete side over
//! `piperine_digital_solver::engine::Digital`, `EquilibriumSide` (`equilibrium`) the
//! analog side of an operating point over the DC driver and the device
//! assembly, `TransientSide` (`transient`) the analog side of a transient, and
//! `HostHooks` (`hooks`) what the host lends to a run. None holds a rule of its own.

mod digital;
mod equilibrium;
mod hooks;
mod transient;

pub(crate) use digital::{DigitalSolverAdapter, Settled};
pub(crate) use equilibrium::EquilibriumSide;
pub(crate) use hooks::{AtStartSink, HostHooks, SinkCell};
pub(crate) use transient::TransientSide;
