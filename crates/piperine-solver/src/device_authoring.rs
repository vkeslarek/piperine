//! The device-author surface: everything needed to implement a [`device::Device`]
//! and bind it into a circuit. Hosts use [`crate::prelude`]; device implementors
//! use this module.

// The device contract (the device ABI specification, `docs/abi/`): what a device author writes against.
pub use piperine_abi::{device, layout, raw, shape, thunk};
pub use crate::circuit::builder::CircuitBuilder;
pub use crate::circuit::fused::{FusedDefinitionNets, FusedDevice, FusedParam, FusedMemberNet, FusedStatePin, SliceField, SliceLayout};
pub use piperine_digital_solver::change_measure::{ChangeMeasure, MeasuredPart, PartMeasure};
pub use piperine_digital_solver::fused::{FusedMemberPlace, FusedRecordSite};
pub use crate::circuit::instance::CircuitInstance;
// Bind: what a netlist of device instances is made of.
pub use crate::circuit::bind::{BindBound, Hold, NameMap, NetName, ParamValue, BindPort, BoundNet};
// What a host names about a device
pub use crate::circuit::introspect::{ProbeSelection, IntrospectValue, ValueKind};
// Naming
pub use piperine_analog_solver::math::linear::{AsIndex, Stamp};
pub use piperine_analog_solver::math::initial_value::InitialValue;
pub use piperine_analog_solver::netlist::{
    AnalogReference, AnalogVariable, BranchIdentifier, AnalogNetlist, NodeIdentifier, GND,
};
// Solution history + per-analysis options
pub use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
pub use crate::prelude::DcAnalysisResult;
pub use crate::analyses::noise::{Noise, NoiseKind};
pub use crate::analyses::transient::TransientAnalysisOptions;
// Integration (kernels read phase/coeffs)
pub use piperine_analog_solver::math::integration::{TrBdf2, TrBdf2Phase};
// Run config + results
pub use crate::analyses::{ContextAnalysisKind, AnalysisContext};
pub use piperine_analog_solver::tolerances::{Policy, Tolerances};
pub use crate::circuit::result::{NoiseContribution, Result, SolverStats};
pub use piperine_analog_solver::error::{AnalogError, SolverDomain};
