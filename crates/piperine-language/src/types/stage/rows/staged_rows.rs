//! Row 5 of T1 (Appendix B.2.1), the arguments of the parameters declared `#[stage(S)]`: each admits `S`, and an excess is
//! the code the item's section gives, `E0188` when it gives none ([`PositionRow::staged`]). So the `ttol` and `etol` of
//! `cross` are read once, when the instance is bound (`E0444`, §13 rule 21), and the kernel inputs of `convolve` are judged
//! by their content stage (P2.6, `E0458`, Part IV §14.14.1, §14.14.2): a closure that reads the solve or a probe is later
//! than `analysis`, a `linearized` read written in it included. A value of `ttol` or `etol` that is not finite and positive
//! is `E0510`, which is no stage and is said where the value is read. The stream name of `emit` is judged by elaboration
//! (`E0602`), which alone knows its text.

use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, Design, LanguageItem};

use super::super::judge::PositionSites;
use super::super::{PositionRow, StageContract};
use super::RowRule;

/// The rule of the row of the staged parameters.
pub(super) struct StagedRows;

impl RowRule for StagedRows {
    /// Row 5.
    fn rows(&self) -> &'static [u8] {
        &[5]
    }

    /// The judge reports an excess written in the argument: no check says it where the call is typed.
    fn judges_written(&self) -> bool {
        true
    }

    /// The analysis calls the two closures of the kernel of `convolve`, so a record one writes is written in the position.
    fn calls_content(&self) -> bool {
        true
    }
}

/// The arguments of a call that stand at a parameter written `#[stage(S)]`, recorded once the call is bound.
pub(in crate::types) struct StagedArguments;

impl StagedArguments {
    /// Record, for each parameter or port of `callee` whose declaration limits its argument, the argument `slots` holds for it:
    /// `slots` has one entry per parameter, in declaration order. The parameters of a function that writes a record are its
    /// stream, which elaboration judges.
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, callee: DeclarationId, slots: &[Option<BodyExpressionId>]) {
        let item = design.language_items().item(callee);
        if item.is_some_and(LanguageItem::writes_record) {
            return;
        }
        let contract = StageContract::of(design, callee);
        let parameters = design.declaration_data(callee).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::FnParam(_) | DeclarationKind::Port(_)));
        for (parameter, slot) in parameters.zip(slots) {
            if let (Some(row), Some(argument)) = (contract.limit(*parameter).and_then(|stage| PositionRow::staged(item, stage)), slot) {
                positions.note_staged(*argument, row, *parameter);
            }
        }
    }
}
