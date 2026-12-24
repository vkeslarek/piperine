//! The public surface a host needs to build a circuit, run an analysis, and
//! read results — gathered in one place so callers write `use
//! piperine_solver::prelude::*;` instead of reaching into module paths that are
//! free to move. Everything not re-exported here is an internal detail.
//!
//! Typical flow:
//! ```ignore
//! use piperine_solver::prelude::*;
//! let mut b = CircuitBuilder::new("top");
//! b.device(module, "x1", &[], &[Port::Node(b.ground())]);
//! let mut circuit = b.build()?;
//! let op = circuit.dc(Context::default())?.solve()?;
//! ```

// ── Building blocks ────────────────────────────────────────────────────────
pub use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, BranchIdentifier, AnalogNetlist, NodeIdentifier};
pub use crate::circuit::bind::{ParamValue, BindPort};
pub use crate::circuit::builder::CircuitBuilder;
pub use crate::circuit::instance::{CircuitInstance, ParamWrite, WriteRefusal};
pub use crate::circuit::introspect::{ProbeSelection, IntrospectValue, ValueKind};
pub use crate::circuit::net::{CircuitNet, CircuitNetKind};
pub use crate::circuit::starts::StartItem;

// ── Run configuration ──────────────────────────────────────────────────────
pub use crate::analyses::ac::AcSweepAnalysisOptions;
pub use crate::analyses::noise::{FlowOutput, NoiseAnalysisOptions, NoiseKind};
pub use crate::analyses::tf::TransferFunctionAnalysisOptions;
pub use crate::analyses::transfer_input::TransferInput;
pub use crate::analyses::pss::{PssAnalysisOptions, PssResult, PssStats};
pub use crate::analyses::dc::DcSolver;
pub use crate::analyses::gradient::{ForwardSensitivity, TangentCounts, GradientParam, GradientRequest, ImmediateSite, ObservedReal, ParamTangent, RoundedPlace, RoundedRead};
pub use crate::analyses::pz::{PoleZeroOptions, PoleZeroSolver};
pub use crate::analyses::finite_difference_sensitivity::{SensitivityAnalysisOptions, SensitivityResult, VariableOutput};
pub use crate::analyses::adjoint::{AdjointOptions, AdjointParam, AdjointResult, AdjointSolver};
pub use crate::analyses::sensitivity::{
    ParamDerivative, ParamRequest, ParamStampCollector, SensitivityEngine,
};
pub use crate::analyses::sp::{SpOptions, SpPort, SpSolver};
pub use crate::analyses::transient::{ExactStop, Keep, Reentry, StopTick, TransientAnalysisOptions};
pub use crate::analyses::transient::{ActAt, HostHands, HostWait, LiveAction, LiveInstant, LiveOptions, LiveReason, LiveStop, LiveTransient, Until};
pub use crate::analyses::last_instant::{InstantAnalysis, InstantResult};
pub use crate::analyses::AnalysisContext;
pub use crate::circuit::ground::GroundName;
pub use piperine_analog_solver::tolerances::{Policy, Tolerances};
pub use crate::analyses::Solver;
pub use crate::protocol::{CancelFlags, CrossingSide, GradientView, HostPlace, MissingGradient, NetId, RecordGradient, SetOutcome, SideObservation, Sink, StepObserver, StepView};
pub use piperine_analog_solver::crossing::CrossDirection;
pub use piperine_analog_solver::device::VariableValue;
pub use piperine_digital_solver::landing::TimePointRule;

// ── Convergence policy (opt-in customization) ──────────────────────────────
pub use piperine_analog_solver::configuration::{GminSchedule, Schedules, SourceSchedule, StepperGains, TraceFlags};
pub use piperine_analog_solver::convergence::{
    ConvergencePlan, DampContext, HomotopyDriver, HomotopyStrategy, NewtonStrategy, NoDamping, NodeDamping, PiController, StepLimits,
    StepperStrategy,
};

// ── Results ────────────────────────────────────────────────────────────────
pub use crate::circuit::result::{
    AcAnalysisResult, AcAnalysisStep, DcAnalysisResult, FlowTerm, NoiseAnalysisResult, NoiseContribution,
    PoleZeroResult, SpResult, TransferFunctionAnalysisResult, TransferType, TransientAnalysisResult, TransientStep, DigitalNets,
};

// ── Errors ─────────────────────────────────────────────────────────────────
pub use piperine_analog_solver::error::AnalogError;
pub use crate::circuit::result::Result;
pub use crate::circuit::result::SolverStats;
