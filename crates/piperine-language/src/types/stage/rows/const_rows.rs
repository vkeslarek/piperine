//! Rows 1, 2 and 3 of T1 (Appendix B.2.1), the positions that admit `const`: a `const` initializer, an array length, the bound of
//! a range index, a const generic argument, a discriminant, the `where` of a `fn`, an argument of a `#[stage(const)]`
//! parameter; a width; the range or condition of a generation. An expression there later than `const` is reported by the
//! judge, written in the position or reached through a call. The checks that said it where a call was typed (an environment
//! function or a probe in a const context) were one check for every position typed in a const context, rows 7 to 10 included
//! (`param_default.rs`, `param_rows.rs`), and are gone with these rules; what stays is a fault that is no stage (an expression
//! the checker's folder does not reach, a width out of range, a generation range that reads a carrier).

use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, Design, LanguageItem};

use super::super::judge::PositionSites;
use super::super::{Stage, StageContract};
use super::RowRule;

/// The rule of the rows that admit `const`.
pub(super) struct ConstRows;

impl RowRule for ConstRows {
    /// Rows 1 to 3 (rows 7 to 10, typed in a const context too, are `param_default.rs` and `param_rows.rs`).
    fn rows(&self) -> &'static [u8] {
        &[1, 2, 3]
    }

    /// The judge reports an excess written in these positions: no check where the form is typed says it any more.
    fn judges_written(&self) -> bool {
        true
    }

    /// The judge reports an instance placed in these positions, with the code the row names (`E0352` at row 1).
    fn judges_placements(&self) -> bool {
        true
    }
}

/// The arguments of a call that stand at a parameter written `#[stage(const)]` (row 1), recorded once the call is bound.
pub(in crate::types) struct ConstArguments;

impl ConstArguments {
    /// Record, for each parameter of `callee` whose declaration limits its argument to `const`, the argument `slots` holds for
    /// it: `slots` has one entry per parameter, in declaration order.
    /// The stream of a function that writes a record is row 5, not row 1 (Appendix B.2.1, row 1: "a stream name excepted").
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, callee: DeclarationId, slots: &[Option<BodyExpressionId>]) {
        if design.language_items().item(callee).is_some_and(LanguageItem::writes_record) {
            return;
        }
        let contract = StageContract::of(design, callee);
        let parameters = design.declaration_data(callee).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_)));
        for (parameter, slot) in parameters.zip(slots) {
            if let (Some(Stage::Const), Some(argument)) = (contract.limit(*parameter), slot) {
                positions.note(*argument, 1, "an argument of a `#[stage(const)]` parameter");
            }
        }
    }
}
