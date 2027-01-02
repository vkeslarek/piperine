//! The positions of T1 that a check records from a whole call or body, once it is bound: the arguments of a staged parameter
//! (row 5), the inputs of a core primitive (row 20), the statements of a reaction (row 22) and of a function (row 24), and a
//! placement where a row places none.

use crate::pom::{BlockNode, BodyExpressionId, BodyStatementKind, DeclarationId, DeclarationKind, Design, LanguageItem};
use crate::types::check::TypeCheckContext;

use super::judge::PositionSites;
use super::{PositionRow, StageContract};

/// The arguments of a call that stand at a parameter written `#[stage(S)]`, recorded once the call is bound.
pub(in crate::types) struct StagedArguments;

impl StagedArguments {
    /// Record, for each parameter or port of `callee` whose declaration limits its argument, the argument `slots` holds for it:
    /// `slots` has one entry per parameter, in declaration order. The staged parameter of a function that writes a record is its
    /// stream.
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, callee: DeclarationId, slots: &[Option<BodyExpressionId>]) {
        let writes_record = design.language_items().item(callee).is_some_and(LanguageItem::writes_record);
        let contract = StageContract::of(design, callee);
        let parameters = design.declaration_data(callee).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_)));
        for (parameter, slot) in parameters.zip(slots) {
            if let (Some(stage), Some(argument)) = (contract.limit(*parameter), slot) {
                let row = if writes_record { &PositionRow::STREAM_NAME } else { PositionRow::staged(stage) };
                positions.note_staged(*argument, row, *parameter);
            }
        }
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

/// The body of a function or a closure, recorded as the positions of row 24.
pub(in crate::types) struct FunctionBodyPositions;

impl FunctionBodyPositions {
    /// Record each expression a statement of the block `body` holds.
    pub(in crate::types) fn note_block(positions: &mut PositionSites, design: &Design, body: &BlockNode) {
        BodyStatements::note(positions, design, body, 24, "the body of a `fn`, a method or a closure");
    }

    /// Record the expression that is the body of a closure.
    pub(in crate::types) fn note_closure(positions: &mut PositionSites, body: BodyExpressionId) {
        positions.note(body, 24, "the body of a `fn`, a method or a closure");
    }
}
