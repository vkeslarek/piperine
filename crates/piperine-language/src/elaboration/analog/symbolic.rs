//! The steps of a body that runs at elaboration: a `fn` that returns an `Event` (§13 rule 7), whose value is the events it
//! names (`functions/events.rs`). The body is a list of steps, run in order over an environment that maps each parameter and each
//! `let` to the expression it holds (`AnalogScope::values`): a `let` and an assignment set a name to the expression of their right
//! side, and a `for` over a range whose bounds fold is unrolled, its variable the constant of each iteration.

use super::AnalogLowering;
use crate::elaboration::value::ValueLowering;
use piperine_ir::{TypeConstant, Expression, ExpressionId as LoweredExpr};

use crate::elaboration::digital::event_values::EventSourceBinding;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::AnalogForm;
use crate::msl::Span;
use crate::pom::{BlockNode, DeclarationId, BodyExpressionId, BodyExpressionKind, BodyPatternKind, PomResolution, BodyStatementId, BodyStatementKind};
use crate::types::CheckedType;

/// The most iterations one loop of an expanded body is unrolled into.
const ITERATIONS: i128 = 1 << 12;

/// What an expanded body still has to run; the next step is the last of the list.
#[derive(Clone)]
pub(in crate::elaboration) enum SymbolicStep {
    /// A statement that is no expression: a `let`, a lone `;`.
    Statement(BodyStatementId),
    /// An expression statement, and whether it is the value of the body.
    Expression { expression: BodyExpressionId, value: bool },
    /// A loop variable takes the constant of an iteration.
    Iterate(DeclarationId, i128),
    /// A loop variable goes out of scope.
    Leave(DeclarationId),
}

/// Where a step leaves the run: the body is done with a value, or the next step runs.
pub(in crate::elaboration) enum SymbolicFlow<T = LoweredExpr> {
    /// The body is done: the value of the call.
    Done(T),
    /// The next step runs.
    Next,
}

impl AnalogLowering<'_, '_, '_> {
    /// The body that runs, as a diagnostic names it.
    const EVENT_FUNCTION: &'static str = "a `fn` that returns an `Event`";

    /// Pushes the statements `stmts` of a block on `steps`, the first to run last; the last of them, written with
    /// no `;`, is the value when `value`.
    pub(in crate::elaboration) fn push_block(&self, steps: &mut Vec<SymbolicStep>, stmts: &[BodyStatementId], value: bool) {
        for (index, stmt) in stmts.iter().enumerate().rev() {
            steps.push(match &self.state.design.statement_node(*stmt).kind {
                BodyStatementKind::Expression { expression: expr, semi } => SymbolicStep::Expression { expression: *expr, value: value && !*semi && index + 1 == stmts.len() },
                _ => SymbolicStep::Statement(*stmt),
            });
        }
    }

    /// `let name = init;`: the name holds the lowered initializer (a `str` its text).
    pub(in crate::elaboration) fn bind_expanded_let(&mut self, scope: &mut ElaboratorScope, pat: crate::pom::PatternId, init: BodyExpressionId, span: Span) -> Option<()> {
        let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(pat).kind else {
            self.refuse_with(scope.values.file, span, AnalogForm::LetOfPatternThatIsNoName, [Self::EVENT_FUNCTION.to_string()]);
            return None;
        };
        match self.typed_local(binding) {
            Some(CheckedType::Str) if self.digital().is_text_known(scope, init) => {
                let text = self.digital().text_of(scope, init)?;
                scope.digital.texts.insert(binding, text);
            }
            // a function or a closure that reaches a site stands for its source
            _ if self.intrinsic_callable(scope, init).is_some() => {
                let (source, environment) = self.held_callable(scope, init);
                Self::name_callable(scope, binding, source, environment);
            }
            _ => self.set_expanded_name(scope, binding, init)?,
        }
        Some(())
    }

    /// The name `binding` holds the value of `source` from here on, and the constant it folds to, when it does.
    fn set_expanded_name(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, source: BodyExpressionId) -> Option<()> {
        // a name that holds an event stands for its source as it is here (§13 rule 8, `event_values.rs`)
        if self.typed_local(binding).is_some_and(|held| self.digital().holds_event(&held)) {
            let held = EventSourceBinding::here(scope, source);
            scope.digital.event_sources.insert(binding, held);
            return Some(());
        }
        let folded = self.fold_scalar(scope, source);
        let value = self.values().lower_expression(scope, source)?;
        scope.analog.values.insert(binding, value);
        match folded {
            Some(constant) => scope.values.unrolled.bind(binding, constant),
            None => {
                scope.values.unrolled.unbind(binding);
            }
        }
        Some(())
    }

    /// `name = value;` and `name op= value;`: the name of a parameter or a `let` holds the new expression.
    pub(in crate::elaboration) fn run_assignment(&mut self, scope: &mut ElaboratorScope, assignment: BodyExpressionId) -> Option<()> {
        let node = self.state.design.expression_node(assignment).clone();
        let BodyExpressionKind::Assign { op, left: lhs, right: rhs } = node.kind else { return None };
        let target = self.peel_parentheses(lhs);
        let named = match &self.state.design.expression_node(target).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if scope.analog.values.contains_key(&decl) || (op.is_none() && scope.digital.event_sources.contains_key(&decl)) => Some(decl),
                _ => None,
            },
            _ => None,
        };
        let Some(decl) = named else {
            self.refuse_with(scope.values.file, node.span, AnalogForm::AssignmentToSomethingThatIsNoName, [Self::EVENT_FUNCTION.to_string()]);
            return None;
        };
        let Some(op) = op else { return self.set_expanded_name(scope, decl, rhs) };
        if matches!(self.state.types.callee(assignment), Some(crate::types::Callee::Method(_))) {
            self.refuse_with(scope.values.file, node.span, AnalogForm::CompoundAssignmentThroughOperatorOfTypeIn, [Self::EVENT_FUNCTION.to_string()]);
            return None;
        }
        let old = self.own_copy(scope.analog.values[&decl]);
        let operand = self.values().lower_expression(scope, rhs)?;
        let (ty, origin) = (self.type_of(old), self.expression_origin(assignment));
        let value = self.emit(Expression::Binary { operator: ValueLowering::binary_op(op), left: old, right: operand }, ty, origin);
        scope.analog.values.insert(decl, value);
        scope.values.unrolled.unbind(decl);
        Some(())
    }

    /// The `else` of an `if`: a block, or the `if` of an `else if`.
    pub(in crate::elaboration) fn push_else(&mut self, scope: &ElaboratorScope, otherwise: BodyExpressionId, value: bool, steps: &mut Vec<SymbolicStep>) -> Option<()> {
        match &self.state.design.expression_node(otherwise).kind {
            BodyExpressionKind::Block(block) => self.push_block(steps, &block.statements, value),
            BodyExpressionKind::If { .. } => steps.push(SymbolicStep::Expression { expression: otherwise, value }),
            _ => {
                self.elaboration.refuse_with(scope.values.file, self.state.design.expression_node(otherwise).span, AnalogForm::ElseThatIsNoBlockOrIf, [Self::EVENT_FUNCTION.to_string()]);
                return None;
            }
        }
        Some(())
    }

    /// `for i in lo..hi { body }` over bounds that fold: the body once per value of `i`, pushed on `steps`.
    pub(in crate::elaboration) fn unroll_expanded(&mut self, scope: &mut ElaboratorScope, pat: crate::pom::PatternId, iter: BodyExpressionId, body: &BlockNode, steps: &mut Vec<SymbolicStep>, span: Span) -> Option<()> {
        let iter = self.peel_parentheses(iter);
        let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = self.state.design.expression_node(iter).kind else {
            self.refuse_with(scope.values.file, span, AnalogForm::ForThatIsNotOverRangeWith, [Self::EVENT_FUNCTION.to_string()]);
            return None;
        };
        let variable = match self.state.design.pattern_node(pat).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(binding),
            BodyPatternKind::Wild => None,
            _ => {
                self.refuse_with(scope.values.file, span, AnalogForm::ForWhoseVariableIsNoNameIn, [Self::EVENT_FUNCTION.to_string()]);
                return None;
            }
        };
        let (Some(TypeConstant::Integer(first)), Some(TypeConstant::Integer(last))) = (self.fold_scalar(scope, lo), self.fold_scalar(scope, hi)) else {
            self.refuse_with(scope.values.file, span, AnalogForm::ForWhoseBoundsDoNotFoldTo, [Self::EVENT_FUNCTION.to_string()]);
            return None;
        };
        let end = if inclusive { last + 1 } else { last };
        if end - first > ITERATIONS {
            self.refuse_with(scope.values.file, span, AnalogForm::ForOfMoreThanIterationsIn, [Self::EVENT_FUNCTION.to_string()]);
            return None;
        }
        if self.body_expressions(body).iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. })) {
            self.refuse_with(scope.values.file, span, AnalogForm::BreakContinueOrNestedWhileInLoop, [Self::EVENT_FUNCTION.to_string()]);
            return None;
        }
        if let Some(variable) = variable {
            steps.push(SymbolicStep::Leave(variable));
        }
        for value in (first..end.max(first)).rev() {
            self.push_block(steps, &body.statements, false);
            if let Some(variable) = variable {
                steps.push(SymbolicStep::Iterate(variable, value));
            }
        }
        Some(())
    }
}
