//! Rows 20 and 22 of T1 (Appendix B.2.1), the positions that admit `continuous`: a body `let`, the argument of a value input,
//! a result expression, the event head of `on` and the inputs of a core module (row 20), and the body of a reaction (row 22).
//! An expression there of stage `linearized` is `E0450`, written in the position or reached through a function, and the judge
//! says it where the check of the class of a core primitive's namespace said it in a module body or a reaction. A module placed
//! in a reaction body, or in the body of a `fn`, a method or a closure (row 24), an event source included, is `E0350`: the
//! "Places" cell of those rows, which the judge reads.

use crate::pom::{BodyExpressionId, BodyStatementKind, DeclarationId, DeclarationKind, Design, BlockNode};
use crate::types::check::TypeCheckContext;

use super::super::judge::PositionSites;
use super::super::{Stage, StageContract};
use super::RowRule;

/// The rule of the rows that admit `continuous` and refuse a placement.
pub(super) struct ContinuousRows;

impl RowRule for ContinuousRows {
    /// Rows 20 and 22.
    fn rows(&self) -> &'static [u8] {
        &[20, 22]
    }

    /// The judge reports a `linearized` read written in these positions: no check where a core primitive is typed says it.
    fn judges_written(&self) -> bool {
        true
    }
}

/// The inputs of a core module, recorded once the call is bound.
pub(in crate::types) struct ContinuousInputs;

impl ContinuousInputs {
    /// Record, as a position of row 20, the argument `slots` holds for each port of `module` that writes no `#[stage]` limit or
    /// the limit `continuous` (the input of `last_accepted`, whose result does not read it); one with another limit is a
    /// position of its own row. `slots` has one entry per port, in order. A call that is itself a position reports the excess
    /// once, at the outer one. A core module placed in an `analog` block takes `linearized` inputs (§14.3.1).
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, context: TypeCheckContext, module: DeclarationId, slots: &[Option<BodyExpressionId>]) {
        let contract = StageContract::of(design, module);
        let ports = design.declaration_data(module).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::Port(_)));
        for (port, slot) in ports.zip(slots) {
            let limit = contract.limit(*port);
            // in an `analog` block a core module is a statement of row 23, whose inputs admit `linearized` (§14.3.1); the input of
            // `last_accepted` is evaluated at every accepted solution wherever it stands (§14.15.1)
            let free = limit.is_none() && context != TypeCheckContext::Analog;
            if let (true, Some(argument)) = (free || limit == Some(Stage::Continuous), slot) {
                positions.note(*argument, 20, "an input of a core module");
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
