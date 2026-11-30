//! The Piperine IR: an elaborated design as an object model.
//!
//! Arenas owned by one [`Ir`], addressed by typed `u32` ids. A leaf crate: nothing in-tree
//! is imported. The M1 node set covers the analog subset of `tests/e2e/twins/*.msl`. The two record streams a host
//! reads by meaning are named once, by `reserved`'s [`ReservedStream`].

#![deny(missing_docs)]

mod build;
mod check;
mod contributions;
mod dependencies;
mod differentiate;
mod reading;
mod ids;
mod model;
mod print;
mod real;
mod reserved;
mod statements;
mod typing;
mod written_locals;

pub use check::Broken;
pub use differentiate::{Differentiation, NotDifferentiable, Variable};
pub use contributions::{Condition, IrContribution};
pub use dependencies::{BranchIndex, Dependencies, ParamIndex, SiteIndex, DependencyTarget};
pub use build::{BodySpec, BuildError, BuildFunctionSpec, InstanceSpec, IrBuilder, BuildNetSpec, NodeSpec};
pub use reading::{Body, FunctionHandle, InstanceHandle, NatureHandle, NetHandle, Node, RecordSite};
pub use ids::{BodyId, ExpressionId, FunctionId, InstanceId, NatureId, IrNetId, NodeId, StatementId, IrTypeId, AggregateId, WideId};
pub use model::{
    Addend, AggregateData, WideData, ValueAnalysisKind, Derives, TypeFieldsForm, ReprForm, TypeData, ModelTypeKind, TypeVariantData, BinaryOp, BodyData, BodyNode, Branch, BranchKind, Carrier, CarrierRole, Child, ChildValue, TypeConstant, DelaySite, Derivative, Drive, NoiseSource, SessionParameter, TraceSite, PartialDerivative, EmitField, ValueEnvironment, Event, EventSource, Expression,
    ExpressionData, FunctionData, GenericInstance, Hoisted, InstanceData, Inflow, Merge, Reach, ReachedItem, Ir, LevelPart, Local, MathFn, ValueMethod, IrNatureData, NetData, Holder, IrResolution, NodeAlias, NodeData, NodeRef,
    NodeRole, Operator, IrOrigin, BodyParam, Place, Projection, IrQuantity, QuantityRole, DigitalReaction, AnalogSite, Statement, Stream, StreamField, Terminal, UnaryOp,
    ValueType, ValueExtrapolation, TableControl, TableDegree, CarrierWindow, CommitTarget, EmptyArray, NodeArray,
};
pub use real::IrReal;
pub use reserved::{ReservedField, ReservedStream};
