//! The Piperine IR: an elaborated design as an object model.
//!
//! Arenas owned by one [`Ir`], addressed by typed `u32` ids. A leaf crate: nothing in-tree is imported. The two record streams
//! a host reads by meaning are named once, by `reserved`'s [`ReservedStream`].
//!
//! - `model`, `ids`, `real`: the arenas of [`Ir`], their data and index types, and `IrReal`, an `f64` kept by its bit pattern;
//! - `build`: [`IrBuilder`], the only writer of an `Ir`; `check`: the invariants `Ir::check` verifies, refused as [`Broken`];
//! - `reading`: the `Copy` handles that read an `Ir`; `print`: the deterministic one-way printer;
//! - `contributions`, `dependencies`, `differentiate`, `statements`, `written_locals`: what a body's `analog` block contributes,
//!   depends on, differentiates to, commits and writes;
//! - `compile_stack`: [`CompileStack`], the stack every stage of a compile works on, stated here because every stage reads this crate;
//! - `typing`: the typing rules of the digital value forms; `reserved`: the two streams a host reads by meaning.
//!
//! Data path: `IrBuilder` → `Ir` (judged by `check`, refused as `Broken`; read through `Body` handles; printed by the `print` module).

#![deny(missing_docs)]

mod build;
mod compile_stack;
mod contributions;
mod differentiate;
mod ids;
mod model;
use model::{check, reading};
use reading::dependencies;
mod real;
mod reserved;
mod statements;
mod typing;

pub use check::Broken;
pub use compile_stack::CompileStack;
pub use differentiate::{DelayedValue, Differentiation, NotDifferentiable, PartialCode, ReadColumn, SignalValues, TangentCode, Variable};
pub use contributions::{Condition, IrContribution};
pub use dependencies::{BranchIndex, Dependencies, ParamIndex, SiteIndex, DependencyTarget};
pub use build::{BodySpec, BuildError, BuildFunctionSpec, InstanceSpec, IrBuilder, BuildNetSpec, NodeSpec};
pub use reading::net_windows::NetWindows;
pub use reading::{Body, FaultFree, FunctionHandle, InstanceHandle, NatureHandle, NetHandle, Node, RecordSite};
pub use ids::{BodyId, ExpressionId, FunctionId, InstanceId, NatureId, IrNetId, NodeId, StatementId, IrTypeId, AggregateId, WideId};
pub use model::{
    Addend, AggregateData, BranchShare, TerminalCurrent, WideData, ValueAnalysisKind, Derives, TypeFieldsForm, ReprForm, TypeData, ModelTypeKind, TypeReach, TypeVariantData, BinaryOp, BodyData, BodyNode, Branch, BranchKind, ExternalAbi, ExternalBody, Carrier, CarrierRole, Child, ChildValue, TypeConstant, HistoryInterpolation, HistoryOperator, HistoryRole, HistorySite, HistorySiteId, HistorySites, Drive, NoiseSource, Observable, ObservableFaults, ObservableScope, UnlistedObservable, UnlistedPlacement, SessionParameter, TraceSite, PartialDerivative, WholeDerivative, EmitField, ValueEnvironment, Event, EventSource, Expression,
    DispatchArm, ExpressionData, FunctionData, FunctionName, GenericInstance, Hoisted, HoistedParam, OperatorHandle, InstancePathComponent, InstanceData, FrozenParam, Inflow, Merge, Reach, ReachedItem, Ir, LeafEnum, PresencePart, Local, ValueMethod, ExpressionRead, IrNatureData, NetData, Holder, IrResolution, NodeAlias, NodeData, NodeRef,
    NodeRole, Operator, IrOrigin, ParamOrigin, BodyParam, ParamProvenance, ParamStructure, Place, Projection, IrQuantity, QuantityRole, DigitalReaction, AnalogSite, Statement, Stream, StreamField, Terminal, UnaryOp,
    ValueType, ValueExtrapolation, TableControl, TableDegree, CarrierWindow, CommitTarget, ElementNames, EmptyArray, NodeArray, TagWidth, LiveDefault, InstanceRead,
};
pub use real::IrReal;
pub use differentiate::BodyPartials;
pub use reserved::{ReservedField, ReservedStream};
