//! The body of a `fn` called inside a differentiated value, run symbolically (Part IV §14.2.3).
//!
//! The call is expanded where it stands (`expansion.rs`) into one expression, so the derivative is built over it as
//! over any other. The body is a list of steps, run in order over an environment that maps each parameter and each
//! `let` to the expression it holds (`AnalogScope::values`):
//!
//! * a `let` and an assignment (`=` and `+=`) set a name to the expression of their right side;
//! * an `if` whose condition folds takes its branch; one that does not forks the run: each branch runs on to the end
//!   of the body, and the value is `if cond { first } else { second }`. So an early `return` inside an `if`, and
//!   assignments in one branch only, need no merge: the code after the `if` runs in each branch;
//! * a `for` over a range whose bounds fold is unrolled, its variable the constant of each iteration;
//! * a `return` ends the run with its value; the last expression of the body without a `;` is the value too.
//!
//! A form with no finite symbolic reading (a `while`, a `loop`, a `break`, a `match` statement, a `let` that takes
//! a pattern, a call made for its effect) ends the run with no value and no diagnostic: the call is left to the
//! differentiator (`expansion.rs`), which differentiates the body as it runs, never a wrong value.

use super::AnalogLowering;
use crate::elaboration::value::ValueLowering;
use piperine_ir::{TypeConstant, Expression, ExpressionId as LoweredExpr, ValueType};

use super::expansion::Environment;
use crate::elaboration::digital::event_values::EventSourceBinding;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::AnalogForm;
use crate::msl::Span;
use crate::pom::{BlockNode, DeclarationId, BodyExpressionId, BodyExpressionKind, BodyPatternKind, LanguageItem, PomResolution, BodyStatementId, BodyStatementKind};
use crate::types::CheckedType;

/// The most forks one expansion makes: each `if` that does not fold doubles the paths still to run.
const FORKS: u32 = 1 << 12;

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

/// What the value of an expanded body is.
#[derive(Clone, Default)]
pub(in crate::elaboration) enum ResultShape {
    /// A value, lowered as it is written.
    #[default]
    Value,
    /// `()`: a body that runs for its effect, such as a `bound_step`.
    Unit,
}

/// What a body is expanded for: it words the refusal of a form the expansion cannot run, so a diagnostic names the
/// construct the author wrote.
#[derive(Clone, Copy)]
pub(in crate::elaboration) enum ExpandedBody {
    /// A `fn` called inside a differentiated value (§14.2.3).
    Differentiated,
    /// A `fn` whose result is an `Event` (§13 rule 7).
    EventFunction,
}

impl ExpandedBody {
    /// The body as a diagnostic names it.
    fn describes(self) -> &'static str {
        match self {
            ExpandedBody::Differentiated => "a `fn` called inside a `ddx`",
            ExpandedBody::EventFunction => "a `fn` that returns an `Event`",
        }
    }
}

/// Where a step leaves the run: the body is done with a value, or the next step runs.
pub(in crate::elaboration) enum SymbolicFlow<T = LoweredExpr> {
    /// The body is done: the value of the call.
    Done(T),
    /// The next step runs.
    Next,
}

impl AnalogLowering<'_, '_, '_> {
    /// The value of the body `body` of a `fn` expanded at the call at `at`, its parameters bound in `scope`. `None`
    /// after a diagnostic.
    pub(super) fn run_body(&mut self, scope: &mut ElaboratorScope, body: &BlockNode, at: Span) -> Option<LoweredExpr> {
        let mut steps = Vec::new();
        self.push_block(&mut steps, &body.statements, true);
        self.run_steps(scope, steps, at)
    }

    /// Runs `steps` to the end of the body. `None` after a diagnostic.
    fn run_steps(&mut self, scope: &mut ElaboratorScope, mut steps: Vec<SymbolicStep>, at: Span) -> Option<LoweredExpr> {
        while let Some(step) = steps.pop() {
            let flow = match step {
                SymbolicStep::Iterate(variable, value) => {
                    scope.values.unrolled.bind(variable, TypeConstant::Integer(value));
                    SymbolicFlow::Next
                }
                SymbolicStep::Leave(variable) => {
                    scope.values.unrolled.unbind(variable);
                    SymbolicFlow::Next
                }
                SymbolicStep::Statement(stmt) => self.run_statement(scope, stmt)?,
                SymbolicStep::Expression { expression: expr, value } => self.run_expression(scope, expr, value, &mut steps, at)?,
            };
            if let SymbolicFlow::Done(value) = flow {
                return Some(value);
            }
        }
        // the end of a body with no value is `()`
        matches!(scope.analog.result_shape, ResultShape::Unit).then(|| self.unit_value(scope, at))
    }

    /// `()`, the value of a body that runs for its effect.
    fn unit_value(&mut self, scope: &ElaboratorScope, at: Span) -> LoweredExpr {
        let origin = self.state.locator.origin(scope.values.file, at);
        self.emit(Expression::Unit, ValueType::Unit, origin)
    }

    /// The value `value` of the body being expanded, as the call reads it.
    fn expanded_result(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId) -> Option<LoweredExpr> {
        self.values().lower_expression(scope, value)
    }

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

    /// A statement that is no expression: a `let` of a name, or a lone `;`.
    fn run_statement(&mut self, scope: &mut ElaboratorScope, stmt: BodyStatementId) -> Option<SymbolicFlow> {
        let node = self.state.design.statement_node(stmt).clone();
        match &node.kind {
            BodyStatementKind::Empty => Some(SymbolicFlow::Next),
            BodyStatementKind::Let { pattern: pat, initial_value: Some(init), else_: None, .. } => {
                self.bind_expanded_let(scope, *pat, *init, node.span, ExpandedBody::Differentiated)?;
                Some(SymbolicFlow::Next)
            }
            _ => {
                None
            }
        }
    }

    /// `let name = init;`: the name holds the lowered initializer (a `str` its text).
    pub(in crate::elaboration) fn bind_expanded_let(&mut self, scope: &mut ElaboratorScope, pat: crate::pom::PatternId, init: BodyExpressionId, span: Span, body: ExpandedBody) -> Option<()> {
        let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(pat).kind else {
            self.refuse_with(scope.values.file, span, AnalogForm::LetOfPatternThatIsNoName, [body.describes().to_string()]);
            return None;
        };
        match self.typed_local(binding) {
            Some(CheckedType::Str) if self.digital().is_text_known(scope, init) => {
                let text = self.digital().text_of(scope, init)?;
                scope.digital.texts.insert(binding, text);
            }
            // a function or a closure that holds a site has no value: the name stands for its source
            _ if self.holds_site_callable(scope, init) => self.values().bind_source(scope, binding, init),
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

    /// An expression statement, or the value of the body when `value`.
    fn run_expression(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, value: bool, steps: &mut Vec<SymbolicStep>, at: Span) -> Option<SymbolicFlow> {
        let expr = self.peel_parentheses(expr);
        let node = self.state.design.expression_node(expr).clone();
        match &node.kind {
            BodyExpressionKind::Return(Some(returned)) => Some(SymbolicFlow::Done(self.expanded_result(scope, *returned)?)),
            BodyExpressionKind::Return(None) if matches!(scope.analog.result_shape, ResultShape::Unit) => Some(SymbolicFlow::Done(self.unit_value(scope, at))),
            // a `bound_step` of the body is a step of the `analog` block, under what the body runs under
            BodyExpressionKind::Call { .. } if self.state.types.core_item(expr) == Some(LanguageItem::BoundStep) => {
                scope.analog.block_depth += 1;
                let placed = self.lower_bound_step(scope, &mut Vec::new(), expr);
                scope.analog.block_depth -= 1;
                if placed != Some(true) {
                    return None;
                }
                Some(SymbolicFlow::Next)
            }
            BodyExpressionKind::Assign { .. } => {
                self.run_assignment(scope, expr, ExpandedBody::Differentiated)?;
                Some(SymbolicFlow::Next)
            }
            BodyExpressionKind::If { condition: cond, then, else_ } => self.run_if(scope, *cond, then, *else_, value, steps, at),
            BodyExpressionKind::Block(block) => {
                self.push_block(steps, &block.statements, value);
                Some(SymbolicFlow::Next)
            }
            BodyExpressionKind::For { pattern: pat, iter, body } => {
                self.unroll_expanded(scope, *pat, *iter, body, steps, node.span, ExpandedBody::Differentiated)?;
                Some(SymbolicFlow::Next)
            }
            BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } => {
                None
            }
            BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::Return(None) => {
                None
            }
            _ if value => Some(SymbolicFlow::Done(self.expanded_result(scope, expr)?)),
            // a call made for its effect has a reading when what it calls bounds the step: the value is `()`
            BodyExpressionKind::Call { .. } if self.call_bounds_the_step(scope, expr) => {
                self.values().lower_expression(scope, expr)?;
                Some(SymbolicFlow::Next)
            }
            _ => {
                None
            }
        }
    }

    /// Whether the call `call` runs a function or a closure that reaches `bound_step`.
    fn call_bounds_the_step(&self, scope: &ElaboratorScope, call: BodyExpressionId) -> bool {
        match self.state.types.callee(call) {
            Some(crate::types::Callee::Function(function) | crate::types::Callee::Method(function)) => self.function_reach(function).bounds,
            Some(crate::types::Callee::Bound { item }) => self.function_reach(item).bounds,
            None => {
                let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return false };
                self.intrinsic_callable(scope, *callee).is_some_and(|(_, reach)| reach.bounds)
            }
            _ => false,
        }
    }

    /// `name = value;` and `name op= value;`: the name of a parameter or a `let` holds the new expression.
    pub(in crate::elaboration) fn run_assignment(&mut self, scope: &mut ElaboratorScope, assignment: BodyExpressionId, body: ExpandedBody) -> Option<()> {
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
            self.refuse_with(scope.values.file, node.span, AnalogForm::AssignmentToSomethingThatIsNoName, [body.describes().to_string()]);
            return None;
        };
        let Some(op) = op else { return self.set_expanded_name(scope, decl, rhs) };
        if matches!(self.state.types.callee(assignment), Some(crate::types::Callee::Method(_))) {
            self.refuse_with(scope.values.file, node.span, AnalogForm::CompoundAssignmentThroughOperatorOfTypeIn, [body.describes().to_string()]);
            return None;
        }
        let old = scope.analog.values[&decl];
        let operand = self.values().lower_expression(scope, rhs)?;
        let (ty, origin) = (self.type_of(old), self.expression_origin(assignment));
        let value = self.emit(Expression::Binary { operator: ValueLowering::binary_op(op), left: old, right: operand }, ty, origin);
        scope.analog.values.insert(decl, value);
        scope.values.unrolled.unbind(decl);
        Some(())
    }

    /// `if cond { then } else { else_ }` in the body. A condition that folds takes its branch; one that does not forks
    /// the run into the two branches, each followed by the rest of the body.
    fn run_if(&mut self, scope: &mut ElaboratorScope, cond: BodyExpressionId, then: &BlockNode, else_: Option<BodyExpressionId>, value: bool, steps: &mut Vec<SymbolicStep>, at: Span) -> Option<SymbolicFlow> {
        if matches!(self.state.design.expression_node(cond).kind, BodyExpressionKind::Let { .. }) {
            return None;
        }
        if let Some(holds) = self.folded_decision(scope, cond) {
            match (holds, else_) {
                (true, _) => self.push_block(steps, &then.statements, value),
                (false, Some(otherwise)) => self.push_else(scope, otherwise, value, steps, ExpandedBody::Differentiated)?,
                (false, None) => {}
            }
            return Some(SymbolicFlow::Next);
        }
        scope.analog.forks += 1;
        if scope.analog.forks > FORKS {
            return None;
        }
        let test = self.values().lower_expression(scope, cond)?;
        let origin = self.expression_origin(cond);
        let refused = self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Not, expression: test }, ValueType::Bool, origin.clone());
        let before = Environment::of(scope);
        scope.values.decisions += 1;
        let mut taken = steps.clone();
        self.push_block(&mut taken, &then.statements, value);
        scope.analog.branch_conditions.push(test);
        let first = self.run_steps(scope, taken, at);
        scope.analog.branch_conditions.pop();
        before.clone().restore(scope);
        let mut skipped = steps.clone();
        let pushed = match else_ {
            Some(otherwise) => self.push_else(scope, otherwise, value, &mut skipped, ExpandedBody::Differentiated),
            None => Some(()),
        };
        scope.analog.branch_conditions.push(refused);
        let second = pushed.and_then(|()| self.run_steps(scope, skipped, at));
        scope.analog.branch_conditions.pop();
        before.restore(scope);
        scope.values.decisions -= 1;
        let (first, second) = (first?, second?);
        let ty = self.type_of(first);
        if ty == ValueType::Unit {
            return Some(SymbolicFlow::Done(first));
        }
        Some(SymbolicFlow::Done(self.emit(Expression::If { condition: test, then: first, otherwise: second }, ty, origin)))
    }

    /// The `else` of an `if`: a block, or the `if` of an `else if`.
    pub(in crate::elaboration) fn push_else(&mut self, scope: &ElaboratorScope, otherwise: BodyExpressionId, value: bool, steps: &mut Vec<SymbolicStep>, body: ExpandedBody) -> Option<()> {
        match &self.state.design.expression_node(otherwise).kind {
            BodyExpressionKind::Block(block) => self.push_block(steps, &block.statements, value),
            BodyExpressionKind::If { .. } => steps.push(SymbolicStep::Expression { expression: otherwise, value }),
            _ => {
                self.elaboration.refuse_with(scope.values.file, self.state.design.expression_node(otherwise).span, AnalogForm::ElseThatIsNoBlockOrIf, [body.describes().to_string()]);
                return None;
            }
        }
        Some(())
    }

    /// `for i in lo..hi { body }` over bounds that fold: the body once per value of `i`, pushed on `steps`.
    pub(in crate::elaboration) fn unroll_expanded(&mut self, scope: &mut ElaboratorScope, pat: crate::pom::PatternId, iter: BodyExpressionId, body: &BlockNode, steps: &mut Vec<SymbolicStep>, span: Span, context: ExpandedBody) -> Option<()> {
        let iter = self.peel_parentheses(iter);
        let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = self.state.design.expression_node(iter).kind else {
            self.refuse_with(scope.values.file, span, AnalogForm::ForThatIsNotOverRangeWith, [context.describes().to_string()]);
            return None;
        };
        let variable = match self.state.design.pattern_node(pat).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(binding),
            BodyPatternKind::Wild => None,
            _ => {
                self.refuse_with(scope.values.file, span, AnalogForm::ForWhoseVariableIsNoNameIn, [context.describes().to_string()]);
                return None;
            }
        };
        let (Some(TypeConstant::Integer(first)), Some(TypeConstant::Integer(last))) = (self.fold_scalar(scope, lo), self.fold_scalar(scope, hi)) else {
            self.refuse_with(scope.values.file, span, AnalogForm::ForWhoseBoundsDoNotFoldTo, [context.describes().to_string()]);
            return None;
        };
        let end = if inclusive { last + 1 } else { last };
        if end - first > ITERATIONS {
            self.refuse_with(scope.values.file, span, AnalogForm::ForOfMoreThanIterationsIn, [context.describes().to_string()]);
            return None;
        }
        if self.body_expressions(body).iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. })) {
            self.refuse_with(scope.values.file, span, AnalogForm::BreakContinueOrNestedWhileInLoop, [context.describes().to_string()]);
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
