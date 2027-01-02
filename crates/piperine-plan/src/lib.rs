//! What the transpiler of an `Ir` reads (feature `ir-rust`, MD-63): the plan of a body (its ABI
//! shape and what each function of that shape computes) and the circuit of a design, built over
//! whatever supplies the module of each body. The transpiler (`piperine-transpile`) prints one
//! plan, so pins, read order, partial order and affine flags have one source. `error` holds the error of planning a body `Ir::check` refuses.
//!
//! - `plan`, `pin`, `resolved`, `array`: the plan of one body and the layouts of its pins, of a resolved net and of an array
//!   of carriers; `digital`, `composite`, `widths`: the digital half of a plan and the layouts of aggregates and number widths;
//! - `prepared`: the values of a body that params alone give, computed once per change of them: a side table beside the `Ir`;
//! - `derive`, `expression_shape`, `child_index`: the params a design derives from other params, which of them compute
//!   the same, and a child of a body by name; `netlist`, `bind_index`: the circuit of a design and the tables its bind reads; `fusion`: which
//!   instances run as one fused unit, a side table beside the `Ir`; `placement`: a fused domain as the netlist places it;
//! - `circuit_faults`: the faults of a circuit no value can cure (`E0503`), judged from the `Ir` alone;
//! - `net_change`: how the change of a net is measured, for a type its layout does not tell;
//! - `gradient`: which params have a gradient, and the reads a build is differentiated against.
//!
//! Data path: `Ir` → `BodyPlan` (the shape and what each function computes) → `PlanNetlist` → `CircuitInstance`.

#![deny(missing_docs)]

mod array;
mod bind_index;
mod child_index;
mod circuit_faults;
mod composite;
mod derive;
mod expression_shape;
mod digital;
mod error;
mod fusion;
mod gradient;
mod net_change;
mod netlist;
mod pin;
mod placement;
mod plan;
mod prepared;
mod resolved;
mod widths;

pub use array::ArrayPin;
pub use child_index::ChildIndex;
pub use circuit_faults::{CircuitFault, CircuitFaultKind, CircuitFaults, DerivativeReading, HostTie, TieKind};
pub use composite::{CompositeLayout, CompositeLeaf};
pub use derive::{DeriveBinding, DerivePlan, DeriveParamReads, DeriveSource, SiblingRead};
pub use error::PlanError;
pub use fusion::{
    FrameUnit, MergedFrame, MergedFrames,
    BoundaryInput, BoundaryOutput, BoundarySource, DomainGrouping, DomainMode, DomainReport, FunctionNets, FusedBoundary, FusedCommitSite, FusedDomain, FusedDomainPlan, FusedNet, FusedOrder, FusedSchedule, FusedSite, FusedSites, FusedSlot, FusedState, FusedUnitPins, FusedUnitPlan, FusionCandidates, FusionExclusion, GlobalPin,
    DesignNets, FusionInputs, FusionMode, FusionModeRequest, FusionPlan, FusionReport, InputStability, LiteralDelay, ModeRule, InstanceNets, InstanceStanding, MemberReaction, NetUsage, ReadAspects, ScheduleRun, SlotWriter, StateByte, UnitPinBinding, ValuePin,
};
pub use gradient::{BodyGradientReads, CastPlace, GradientObstacle, GradientReach, GradientReads, ImmediateCommit, RoundedCast};
pub use digital::{CarrierLayout, ReactionMode, ReactionPlan, RecordLayout, StatementPlan, TimerCause, TraceColumn, TraceLog};
pub use net_change::NetChange;
pub use netlist::{FusionChoice, Modules, PlanNetlist};
pub use pin::PinLayout;
pub use prepared::{PreparedCode, PreparedItem, PreparedStep, PreparedTest, PreparedValues};
pub use plan::{BodyPlan, DelayedPins, FunctionPlan, HistoryFunction, HistoryNames, InterfaceDirection, InterfacePort, PlanMode, PlanPins, ReadPartial, ResolvedPins, PlanSource, PlanTarget, PlanTerm};
pub use resolved::DriveLayout;
pub use widths::NumberLayout;
