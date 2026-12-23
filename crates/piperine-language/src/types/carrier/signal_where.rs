//! The `where` of a signal (part II §5.1.11): what a signal may carry one, and what it reads. The condition is `bool` at row
//! 11 of T1, stage `param`, where the signal's own name is the value being committed (`E0318` for anything else).

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, PomResolution};

use super::CarrierTyping;
use crate::types::analog::nature_rules::NatureRules;
use crate::types::check::TypeCheckContext;
use crate::types::CheckedType;

impl CarrierTyping<'_, '_> {
    /// Types the `where` `condition` of the signal `decl` of type `ty`, `generated` when the signal is written in a
    /// generation `for`. `E0318` for a signal that may carry none, and for a condition that is not `bool`; what the
    /// condition reads later than `param` is the judge's (`stage/rows/param_rows.rs`).
    pub(in crate::types) fn signal_where(&mut self, decl: DeclarationId, ty: Option<&CheckedType>, generated: bool, condition: BodyExpressionId) {
        if generated || !ty.is_some_and(|ty| self.takes_a_where(ty)) {
            self.where_on_another_signal(condition, "a `where` stands on a signal that is one discrete carrier of one driver holding a `bool`, an integer or an `f64`, outside generation (§5.1.11)");
            return;
        }
        self.note_committed_reads(decl, condition);
        self.state.positions.note(condition, 11, "the `where` of a signal");
        self.within(TypeCheckContext::Const, |this| this.expressions().check_as(condition, &CheckedType::Bool, "E0318"));
    }

    /// `E0318` at `condition`, the `where` of a signal that may carry none, `message` saying which may.
    pub(in crate::types) fn where_on_another_signal(&mut self, condition: BodyExpressionId, message: &str) {
        let span = self.state.design.expression_node(condition).span;
        let file = self.file_of_expression(condition);
        self.coded(file, "E0318", span, message.to_string(), "no `where` here");
    }

    /// Whether a signal of type `ty` may carry a `where`: one carrier of a nature with one driver, holding a value a
    /// commit gives whole and a fault can show.
    fn takes_a_where(&self, ty: &CheckedType) -> bool {
        let CheckedType::Carrier { nature, value } = ty else { return false };
        !NatureRules::of(self.state.design, *nature).resolved && matches!(**value, CheckedType::Bool | CheckedType::F64 | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_))
    }

    /// Records every read of the signal `decl` written in `condition`: there the name is the value being committed, so
    /// its stage is that of a param.
    fn note_committed_reads(&mut self, decl: DeclarationId, condition: BodyExpressionId) {
        let mut pending = vec![condition];
        while let Some(at) = pending.pop() {
            let design = self.state.design;
            let kind = &design.expression_node(at).kind;
            if let BodyExpressionKind::Path(path) = kind
                && design.path_node(*path).segments.last().is_some_and(|segment| segment.resolution == PomResolution::Declaration(decl))
            {
                self.state.result.committed_reads.insert(at);
            }
            pending.extend(BodyWalk::new(design).expression_children(kind));
        }
    }
}
