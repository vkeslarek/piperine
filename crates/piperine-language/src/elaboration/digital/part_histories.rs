//! The history of a part of a carrier's value (part II §5.1.7): `s.a.changed()`, `v[1].prev()`. A part has a history of its own, that
//! of an internal carrier an undelayed definition gives the part: it changes where the part does, and its previous value is the part
//! before that change, however the other parts of the carrier moved.

use super::DigitalLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind};
use piperine_ir::{Carrier, CarrierRole};

impl DigitalLowering<'_, '_, '_> {
    /// The internal carrier that follows the part `expr` of a carrier's value. `None` after a diagnostic: a part an index of the run
    /// names is refused, for a definition would change with the index as it does with the value.
    pub(super) fn history_carrier(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        self.folded_part(scope, expr)?;
        let origin = self.expression_origin(expr);
        let (value, _) = self.lower_drive_value(scope, expr, None)?;
        let name = format!("{}part${}", self.state.structure.frames[scope.values.frame].prefix, self.state.digital.structure.carriers.len());
        let carrier = self.add_carrier(Carrier { name, value_type: self.type_of(value), role: CarrierRole::Internal, initial_value: None, origin: origin.clone(), count: None });
        self.define_whole(carrier, value, origin);
        Some(carrier)
    }

    /// Checks that every index written in `expr` folds. `None` after `P0001`.
    fn folded_part(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<()> {
        match self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.folded_part(scope, inner),
            BodyExpressionKind::Field { expression, .. } => self.folded_part(scope, expression),
            BodyExpressionKind::Index { expression, index } => {
                let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
                if self.state.constants.value(index, &bindings).is_err() {
                    let span = self.state.design.expression_node(index).span;
                    let message = "`changed()` and `prev()` of a part an index of the run names is not supported: write the index as a constant, or read the history of the whole carrier".to_string();
                    self.report(scope.values.file, Diagnostic::new("P0001", message, span, "an index of the run"));
                    return None;
                }
                self.folded_part(scope, expression)
            }
            _ => Some(()),
        }
    }
}
