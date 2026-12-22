//! The residual mode (P3.2, P3.3): `Evaluator::residual` gives every expression the IR expression a run evaluates, and a
//! known value only where its position asks one.
//!
//! A position asks a known value when its row of T1 admits nothing later than `const` (a `const`, a length, a param default,
//! the trip count of a loop that makes structure). There the residual is that value. Everywhere else the expression is
//! lowered as written, and no value the evaluator could compute is put in its place: `if run_time { 1 / 0 } else { 2 }`
//! keeps its division, which panics in the run (`E0105`) only if the run reaches it. This file holds what the mode gives
//! ([`Evaluated`]) and what it writes through ([`ResidualLowering`]); the decision is the evaluator's own (`known.rs`).

use piperine_ir::ExpressionId;

use super::{EvaluationEnvironment, KnownValue};
use crate::elaboration::{ConstEval, ConstFault};
use crate::pom::BodyExpressionId;
use crate::types::PositionRow;

/// What the evaluator gives an expression: the IR expression of the run, and its value where the position asked one.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    /// The IR expression a run evaluates.
    pub residual: ExpressionId,
    /// The value, when the position asks one; `None` everywhere else, whatever could be computed.
    pub known: Option<KnownValue>,
}

/// The lowering a residual is written by: the elaborator's, which owns the IR being built. It is a trait, with the
/// elaborator's value lowering its one implementor, because the evaluator decides and the elaborator writes: the evaluator
/// reaches the IR and the scope of the code only through these methods, never through the elaborator's private state.
pub trait ResidualLowering<'d, 't> {
    /// The engine the known mode runs on.
    fn engine(&mut self) -> &mut ConstEval<'d, 't>;

    /// What the names `expression` reads from outside it are bound to where it stands.
    fn environment(&mut self) -> EvaluationEnvironment;

    /// `expression` lowered as written; `None` after the diagnostic of what could not be.
    fn as_written(&mut self, expression: BodyExpressionId) -> Option<ExpressionId>;

    /// The known `value` of `expression` as an IR expression of its type; `None` after a diagnostic.
    fn known(&mut self, expression: BodyExpressionId, value: &KnownValue) -> Option<ExpressionId>;

    /// Reports `fault`, which kept `expression` from the known value `position` asks, with the code of that position.
    fn fault(&mut self, fault: &ConstFault, position: &PositionRow);
}
