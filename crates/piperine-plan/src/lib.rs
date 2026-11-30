//! What the two backends of an `Ir` share (feature `ir-rust`, MD-63): the plan of a body (its ABI
//! shape and what each function of that shape computes) and the circuit of a design, built over
//! whatever supplies the module of each body. The interpreter (`piperine-interpreter`) and the
//! transpiler (`piperine-transpile`) read one plan, so pins, read order, partial order and affine
//! flags cannot drift between them. `error` holds the error of planning a body `Ir::check` refuses.

#![deny(missing_docs)]

mod array;
mod composite;
mod derive;
mod digital;
mod error;
mod netlist;
mod pin;
mod plan;
mod resolved;
mod widths;

pub use array::ArrayPin;
pub use composite::{CompositeLayout, CompositeLeaf};
pub use derive::{DeriveBinding, DerivePlan, DeriveParamReads};
pub use error::PlanError;
pub use digital::{CarrierLayout, ReactionMode, ReactionPlan, RecordLayout, StatementPlan};
pub use netlist::{Modules, PlanNetlist};
pub use pin::PinLayout;
pub use plan::{BodyPlan, DelayedPins, FunctionPlan, PlanMode, PlanPins, ResolvedPins, PlanSource, PlanTarget, PlanTerm};
pub use resolved::DriveLayout;
pub use widths::NumberLayout;
