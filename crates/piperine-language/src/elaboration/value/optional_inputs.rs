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

/// An optional input of a core module once elaboration has read whether it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum OptionalInput {
    /// Left out, or `None` in this instance: the solver's default.
    Left,
    /// `Some(x)` in this instance: `x`, lowered.
    Given(LoweredExpr),
    /// An `Option` whose presence no fold settles before the run: an `if` whose condition, or a `match` whose scrutinee, reads
    /// what the run gives (`temperature()`, a probe).
    Unsettled(BodyExpressionId),
}

impl ValueLowering<'_, '_, '_> {
    /// The optional input `arg`, lowered as `read` says: `Some(None)` for one left out or given `None`, `Some(Some(value))` for a
    /// value, `None` after a diagnostic. One whose presence is not settled is lowered as any expression, as it always was.
    pub(in crate::elaboration) fn optional_input(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, read: OptionalInputRead) -> Option<Option<LoweredExpr>> {
        match self.optional_presence(scope, arg, read)? {
            OptionalInput::Left => Some(None),
            OptionalInput::Given(value) => Some(Some(value)),
            OptionalInput::Unsettled(arg) => Some(Some(self.lower_optional_value(scope, arg, read)?)),
        }
    }

    /// The optional input `arg` read by whether it is given in this instance: a param, a `let`, an `if` or a `match` that folds
    /// is read through to the arm it selects, a value input of a placed module through what its caller gave, read in the
    /// caller's frame; `Unsettled` for one no fold decides. `None` after a diagnostic.
    pub(in crate::elaboration) fn optional_presence(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, read: OptionalInputRead) -> Option<OptionalInput> {
        let Some(arg) = arg else { return Some(OptionalInput::Left) };
        let node = self.state.design.expression_node(arg).clone();
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => return self.optional_presence(scope, Some(*inner), read),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(resolution) if self.state.design.language_items().names(resolution, LanguageItem::OptionNone) => return Some(OptionalInput::Left),
                Some(PomResolution::Declaration(declaration)) => match self.structure().input_of(scope, declaration) {
                    Some(None) => return Some(OptionalInput::Left),
                    Some(Some(given)) => return self.structure().in_caller(scope, |this, scope| this.values().optional_presence(scope, Some(given), read)),
                    None => {}
                },
                _ => {}
            },
            BodyExpressionKind::Call { arguments, .. } if self.is_some_call(arg) => {
                let value = arguments.first().map(|argument| argument.value);
                return Some(self.optional_input(scope, value, read)?.map_or(OptionalInput::Left, OptionalInput::Given));
            }
            BodyExpressionKind::If { condition, then, else_: Some(otherwise) } if self.typed(arg).is_some_and(|ty| ty.is_optional(self.state.design)) => {
                if let Some(holds) = self.analog().folded_decision(scope, *condition) {
                    let chosen = if holds { Self::block_tail(self.state.design, then) } else { Some(*otherwise) };
                    if let Some(chosen) = chosen {
                        return self.optional_presence(scope, Some(chosen), read);
                    }
                }
            }
            BodyExpressionKind::Match { scrutinee, arms } if self.typed(arg).is_some_and(|ty| ty.is_optional(self.state.design)) => {
                if let Some(selected) = self.analog().folded_selection(scope, *scrutinee, arms) {
                    return self.optional_presence(scope, Some(arms[selected].body), read);
                }
            }
            BodyExpressionKind::Block(block) if let Some(tail) = Self::block_tail(self.state.design, block).filter(|_| block.statements.len() == 1) => return self.optional_presence(scope, Some(tail), read),
            _ => {}
        }
        if let Some(folded) = self.folded_option(scope, arg) {
            return Some(folded?.map_or(OptionalInput::Left, OptionalInput::Given));
        }
        if self.typed(arg).is_some_and(|ty| ty.is_optional(self.state.design)) {
            return Some(OptionalInput::Unsettled(arg));
        }
        Some(OptionalInput::Given(self.lower_optional_value(scope, arg, read)?))
    }

    /// `arg` lowered as `read` says.
    fn lower_optional_value(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId, read: OptionalInputRead) -> Option<LoweredExpr> {
        match read {
            OptionalInputRead::EventArgument => self.digital().event_argument(scope, arg),
            OptionalInputRead::Expression => self.lower_expression(scope, arg),
        }
    }

    /// The value of `block`: its last statement when it is an expression with no semicolon.
    fn block_tail(design: &crate::pom::Design, block: &crate::pom::BlockNode) -> Option<BodyExpressionId> {
        match &design.statement_node(*block.statements.last()?).kind {
            crate::pom::BodyStatementKind::Expression { expression, semi: false } => Some(*expression),
            _ => None,
        }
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
