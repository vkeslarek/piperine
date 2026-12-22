//! An optional input of a core module whose value the checker judged against its position (Appendix B.2.1): the tolerances of
//! `cross` (row 17), the `max` of `delay` (row 15), the two tolerances of `convolve` (row 19). One left out or given `None`
//! keeps the solver's default; `Some(x)` is `x`; a value input of a placed module is what its caller gave, read in the caller's
//! frame. Whatever value the checker let stand is lowered as any expression, a function of params included: no form is
//! refused here, and a value later than the position admits never reaches elaboration.

use piperine_ir::ExpressionId as LoweredExpr;

use super::ValueLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};

/// How the value of an optional input is lowered once it is unwrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum OptionalInputRead {
    /// As the argument of an event, which binds no local (`cross`).
    EventArgument,
    /// As any expression, in the scope given (the standalone scope of a `delay` or a `convolve` site).
    Expression,
}

impl ValueLowering<'_, '_, '_> {
    /// The optional input `arg`, lowered as `read` says: `Some(None)` for one left out or given `None`, `Some(Some(value))` for a
    /// value, `None` after a diagnostic.
    pub(in crate::elaboration) fn optional_input(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, read: OptionalInputRead) -> Option<Option<LoweredExpr>> {
        let Some(arg) = arg else { return Some(None) };
        let node = self.state.design.expression_node(arg).clone();
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => return self.optional_input(scope, Some(*inner), read),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(resolution) if self.state.design.language_items().names(resolution, LanguageItem::OptionNone) => return Some(None),
                Some(PomResolution::Declaration(declaration)) => match self.structure().input_of(scope, declaration) {
                    Some(None) => return Some(None),
                    Some(Some(given)) => return self.structure().in_caller(scope, |this, scope| this.values().optional_input(scope, Some(given), read)),
                    None => {}
                },
                _ => {}
            },
            BodyExpressionKind::Call { arguments, .. } if self.is_some_call(arg) => return self.optional_input(scope, arguments.first().map(|argument| argument.value), read),
            _ => {}
        }
        if let Some(folded) = self.folded_option(scope, arg) {
            return folded;
        }
        let lowered = match read {
            OptionalInputRead::EventArgument => self.digital().event_argument(scope, arg),
            OptionalInputRead::Expression => self.lower_expression(scope, arg),
        };
        Some(Some(lowered?))
    }

    /// The optional input `arg` read by its value when it is an `Option` that folds over the params of the frame: a param, a
    /// `const`, a `let`, an `if` or a function's result that holds `None` or `Some(x)` is read as that, however it is written
    /// (`Some(None)` for `None`, `Some(Some(x))` for `Some(x)`). `None` when `arg` is no `Option` or does not fold (it reads
    /// what the solve gives), which is then lowered as any expression.
    fn folded_option(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Option<Option<LoweredExpr>>> {
        if !self.typed(arg).is_some_and(|ty| ty.is_optional(self.state.design)) {
            return None;
        }
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let piperine_ir::TypeConstant::Aggregate(id) = self.composite_constant(arg, &bindings).ok()? else { return None };
        let parts = self.state.builder.aggregate_at(id).parts.clone();
        let origin = self.expression_origin(arg);
        Some(Some(parts.first().map(|payload| self.constant_expression(*payload, piperine_ir::ValueType::F64, origin))))
    }
}
