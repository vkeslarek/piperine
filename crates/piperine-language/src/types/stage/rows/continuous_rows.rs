//! Rows 20 and 22 of T1 (Appendix B.2.1): a body `let`, the argument of a value input, a result expression, the event head of
//! `on` and the inputs of a core module (row 20), which admit `linearized` (an analog intrinsic stands wherever the
//! module computes a run-time value, §14.2.1), and the body of a reaction (row 22), which admits `continuous`: an expression
//! of stage `linearized` there is `E0450`, written in the reaction or reached through a function, and the judge says it. A module placed
//! in a reaction body, or in the body of a `fn`, a method or a closure (row 24), an event source included, is `E0350`: the
//! "Places" cell of those rows, which the judge reads.

use crate::pom::{BodyExpressionId, BodyStatementKind, DeclarationId, DeclarationKind, Design, BlockNode};
use crate::types::check::TypeCheckContext;

use super::super::judge::PositionSites;
use super::super::StageContract;
use super::RowRule;

/// The rule of the rows that admit `continuous` and refuse a placement.
pub(super) struct ContinuousRows;

impl RowRule for ContinuousRows {
    /// Rows 20 and 22.
    fn rows(&self) -> &'static [u8] {
        &[20, 22]
    }

    /// The judge reports a `linearized` read written in a reaction: no check where a core primitive is typed says it.
    fn judges_written(&self) -> bool {
        true
    }
}

/// The inputs of a core module or of a function over a carrier, recorded once the call is bound.
pub(in crate::types) struct ContinuousInputs;

impl ContinuousInputs {
    /// Record, as a position of row 20, the argument `slots` holds for each port or parameter of `callee` that writes no `#[stage]`
    /// limit; one with a limit is a position of its own row. `slots` has one entry per port or parameter, in order; the carriers of
    /// a function over one are in no row, so their entries are `None`. A call that is itself a position reports the excess once, at the
    /// outer one. In an `analog` block the call is a part of a statement of row 23, whose inputs admit `linearized` (§14.3.1).
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, context: TypeCheckContext, callee: DeclarationId, slots: &[Option<BodyExpressionId>]) {
        if context == TypeCheckContext::Analog {
            return;
        }
        let contract = StageContract::of(design, callee);
        let parameters = design.declaration_data(callee).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_)));
        for (parameter, slot) in parameters.zip(slots) {
            if let (None, Some(argument)) = (contract.limit(*parameter), slot) {
                positions.note(*argument, 20, "an input of a core primitive");
            }
        }
    }
}

/// The statements of a body, recorded as the positions of one row.
pub(super) struct BodyStatements;

impl BodyStatements {
    /// Record, as positions of `row` named `words`, each expression a statement of `body` holds: a `let` value, an expression
    /// statement, the value and the `after` of a commit.
    pub(super) fn note(positions: &mut PositionSites, design: &Design, body: &BlockNode, row: u8, words: &'static str) {
        for statement in &body.statements {
            let held: Vec<BodyExpressionId> = match &design.statement_node(*statement).kind {
                BodyStatementKind::Let { initial_value, .. } => initial_value.iter().copied().collect(),
                BodyStatementKind::Expression { expression, .. } => vec![*expression],
                BodyStatementKind::Commit { value, after, .. } => std::iter::once(*value).chain(*after).collect(),
                _ => Vec::new(),
            };
            for expression in held {
                positions.note(expression, row, words);
            }
        }
    }
}

/// The statements of a reaction body, recorded as the positions of row 22.
pub(in crate::types) struct ReactionBody;

impl ReactionBody {
    /// Record each expression a statement of `body` holds.
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, body: &BlockNode) {
        BodyStatements::note(positions, design, body, 22, "the body of a reaction");
    }
}

/// A module placed where the position places none: in a reaction body (row 22) or in the body of a `fn`, a method or a closure
/// (row 24).
pub(in crate::types) struct MisplacedPlacement;

impl MisplacedPlacement {
    /// Record `placement` as a position of the row of `context` when that row refuses a placement; whether it did. The judge
    /// reports it with `E0350`.
    pub(in crate::types) fn note(positions: &mut PositionSites, context: TypeCheckContext, placement: BodyExpressionId) -> bool {
        let (row, words) = match context {
            TypeCheckContext::Reaction => (22, "a reaction body"),
            TypeCheckContext::Function => (24, "the body of a `fn`, a method or a closure"),
            _ => return false,
        };
        positions.note_placement(placement, row, words);
        true
    }
}
