//! The one evaluator of the value language (P3): the meaning an expression has in a `const`, a param default, a length, a
//! const generic argument, a guard, a reaction and `analog` alike.
//!
//! It reads the POM and the check's [`Types`](crate::types::Types) and writes neither. Its modes are files of their own:
//!
//! * `known.rs`: [`Evaluator::known`], the required mode (P3.2): an expression to its [`KnownValue`], building no IR.
//! * `residual.rs`: [`Evaluator::residual`], every expression to the IR a run evaluates ([`Evaluated`]), with its known value
//!   only where its position asks one (P3.3).
//! * `classes.rs`: [`PositionClass`], how a position is treated (required, conditional, specialised, residual), from its row and stage (P3.3).
//! * `limits.rs`: [`EvaluationLimits`], the bounds of Appendix C.2 (`E0106`, `E0341`), and the [`StepCounter`] of one evaluation.
//! * `presence.rs`: [`Presence`], the variant tag of an `Option` evaluated with the params it does not know as unknowns, and
//!   the params that tag depends on (§8.1.2: whether the `max` of a `delay` is given).
//! * `const_positions.rs`: [`ConstPosition`], the positions that admit only `const` (T1 rows 1, 2, 5 and 6), each of which
//!   asks [`ConstPosition::evaluate`] (P3.5).
//! * `demand.rs`: the order of evaluations, each demanded when reached, and the [`DemandChain`] of one that reaches itself.
//! * `leaves.rs`: elaboration values (P2.1, P2.2): the [`LeafSet`] of every expression of a type with no `Repr` that is no `fn`
//!   pointer, its [`Selector`] and the environment of each leaf ([`ElaborationValue`]).
//! * `leaf_groups.rs`: the [`LeafGroups`], the closures chosen at run time in one function that lower as an enum over their
//!   leaves (P2.2).
//!
//! * `specialisations.rs`: the [`CarriedParameters`] a leaf set is carried into and the [`LeafArguments`] that key the
//!   specialisation of a function by the leaves of its arguments (P3.3, third class).
//!
//! The engine under it is the constant evaluator of `elaboration/constants`, which the evaluator replaces piece by piece.
//! The value lowering of the elaborator writes every expression through the residual mode (`elaboration/value/residual_lowering.rs`).

mod classes;
mod conditional;
mod const_positions;
mod demand;
mod known;
mod leaf_groups;
mod leaves;
mod limits;
pub(crate) mod presence;
mod residual;
mod specialisations;
mod structure_choice;

pub use classes::{PositionClass, PositionContent};
pub(crate) use conditional::ConditionalPosition;
pub(crate) use structure_choice::StructureUse;
pub use const_positions::ConstPosition;
pub use demand::DemandChain;
pub use limits::{EvaluationLimits, StepCounter};
pub use known::{EvaluationEnvironment, Evaluator, KnownValue};
pub use presence::{Deciding, InputTags, Presence};
pub use leaf_groups::LeafGroups;
pub use specialisations::{CarriedParameters, LeafArguments};
pub use leaves::{ElaborationTypes, ElaborationValue, Leaf, LeafEnvironment, LeafKind, LeafSet, LeafSets, Selector};
pub use residual::{Evaluated, ResidualLowering};
