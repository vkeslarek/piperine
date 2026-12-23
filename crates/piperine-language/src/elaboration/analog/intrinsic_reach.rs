//! Which analog intrinsics a function or a closure reaches (§14.2.1), and the calls that are therefore expanded where they stand.
//!
//! `ddx`, `ac_stim` and `bound_step` stand wherever a run-time value is computed, a `fn`, a method and a closure included. Each
//! of the three belongs to the code that calls: a derivative reads the caller's probes and arguments, a stimulus and a step
//! bound are sites of the body's `analog` block. So one rule holds for user and `std` functions alike: a call that reaches one is
//! inlined as statements where it stands (`digital/records.rs`), its parameters locals that hold the arguments, never made a function
//! of the IR. The name of such a function or closure stands for its source, read among the names it was bound among (a closure
//! captures by value where it is made, §1.5.14); one that reaches `ac_stim` or `bound_step` has no value of its own, and one used
//! as a value is refused by name.

use std::collections::BTreeSet;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, StatementId as LoweredStmt, ValueType};

use super::AnalogLowering;
use super::expansion::Environment;
use crate::elaboration::elaborator::{ElaboratorScope, IntrinsicReach};
use crate::refusal::forms::ValueForm;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, DeclarationKind, PomResolution};

/// What a call of a value runs, when it reaches an intrinsic.
#[derive(Clone, Copy)]
pub(in crate::elaboration) enum IntrinsicCallable {
    /// A closure, written at the call or bound by the `let` or the parameter `bound_as`.
    Closure {
        /// The closure expression.
        source: BodyExpressionId,
        /// The name it was read through.
        bound_as: Option<DeclarationId>,
    },
    /// A function named as a value.
    Function(DeclarationId),
}

impl AnalogLowering<'_, '_, '_> {
    /// What a call of the value `expression` runs when it reaches an intrinsic: the closure or the function it is, through
    /// the `let`s and the parameters that name it. `None` for any other value.
    pub(in crate::elaboration) fn intrinsic_callable(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> Option<(IntrinsicCallable, IntrinsicReach)> {
        let mut current = self.peel_parentheses(expression);
        let mut bound_as = None;
        let mut seen = BTreeSet::new();
        loop {
            match &self.state.design.expression_node(current).kind {
                BodyExpressionKind::Closure { .. } => {
                    let reach = self.expression_reach(current);
                    return reach.any().then_some((IntrinsicCallable::Closure { source: current, bound_as }, reach));
                }
                BodyExpressionKind::Path(path) => {
                    let Some(PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
                    if matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_)) {
                        let reach = self.function_reach(named);
                        return reach.any().then_some((IntrinsicCallable::Function(named), reach));
                    }
                    // an assigned name holds a value, not one source
                    if self.state.types.is_assigned(named) || !seen.insert(named) {
                        return None;
                    }
                    let source = scope.values.let_sources.get(&named).copied().or_else(|| self.body_let_value(named))?;
                    bound_as = Some(named);
                    current = self.peel_parentheses(source);
                }
                _ => return None,
            }
        }
    }

    /// Whether the value `expression` is a function or a closure that holds an `ac_stim` or a `bound_step`: it has no value of
    /// its own, only calls.
    pub(in crate::elaboration) fn holds_site_callable(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        self.intrinsic_callable(scope, expression).is_some_and(|(_, reach)| reach.holds_site())
    }

    /// Whether the call `call` of `function` is inlined where it stands: `function` is (`records.rs`), or an argument is a function or
    /// a closure that reaches an intrinsic, which no value holds. A recursion is called when the argument has a value.
    pub(in crate::elaboration) fn inlines_call(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, function: DeclarationId) -> bool {
        if self.digital().is_inlined(function) {
            return true;
        }
        if self.state.types.record_arguments(call).is_some() || matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(declared) if declared.body.is_none()) {
            return false;
        }
        let slots = self.values().call_slots(call);
        let reached: Vec<IntrinsicReach> = slots.into_iter().flatten().filter_map(|argument| self.intrinsic_callable(scope, argument)).map(|(_, reach)| reach).collect();
        reached.iter().any(|reach| reach.holds_site()) || !reached.is_empty() && !self.reaches_recursion(function)
    }

    /// Makes `binding`, a `let` or a parameter, stand for `source`, a function or a closure that reaches an intrinsic: read later
    /// among the names it is bound among here, each assigned local copied by a statement of `out`.
    pub(in crate::elaboration) fn bind_callable(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, source: BodyExpressionId) {
        let environment = self.callable_environment(scope, out, source);
        Self::name_callable(scope, binding, source, environment);
    }

    /// The names `source` reads now, each assigned local copied by a statement of `out`: a closure captures by value (§1.5.14).
    pub(in crate::elaboration) fn callable_environment(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, source: BodyExpressionId) -> std::rc::Rc<Environment> {
        let (copies, lets) = self.values().copy_captured(scope, source);
        out.extend(lets);
        let environment = std::rc::Rc::new(Environment::of(scope));
        for (declaration, original) in copies {
            scope.values.local_index.insert(declaration, original);
        }
        environment
    }

    /// Makes `binding` stand for `source`, read among the names of `environment`.
    pub(in crate::elaboration) fn name_callable(scope: &mut ElaboratorScope, binding: DeclarationId, source: BodyExpressionId, environment: std::rc::Rc<Environment>) {
        scope.values.let_sources.insert(binding, source);
        scope.values.callables.insert(binding, environment);
    }

    /// What `lower` gives among the names the callable `bound_as` was bound among, or among those of `scope` for one no name holds.
    pub(in crate::elaboration) fn in_callable_environment<T>(&mut self, scope: &mut ElaboratorScope, bound_as: Option<DeclarationId>, lower: impl FnOnce(&mut AnalogLowering<'_, '_, '_>, &mut ElaboratorScope) -> T) -> T {
        let Some(environment) = bound_as.and_then(|name| scope.values.callables.get(&name).cloned()) else { return lower(self, scope) };
        let outer = Environment::of(scope);
        (*environment).clone().restore(scope);
        let lowered = lower(self, scope);
        outer.restore(scope);
        lowered
    }

    /// A call of a value that is a function or a closure reaching an intrinsic, inlined where it stands. `None` for any
    /// other call, which is lowered as it always is; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn lower_intrinsic_value_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, arguments: &[BodyExpressionId], origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        if self.state.types.callee(call).is_some() {
            return None;
        }
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return None };
        match self.intrinsic_callable(scope, *callee)?.0 {
            IntrinsicCallable::Function(function) => {
                let slots: Vec<Option<BodyExpressionId>> = arguments.iter().copied().map(Some).collect();
                Some(self.digital().inline_emitting_value(scope, (call, &slots), function, origin.clone()))
            }
            IntrinsicCallable::Closure { source, bound_as } => Some(self.inline_closure(scope, (source, bound_as), arguments, origin)),
        }
    }

    /// The body of the closure `source`, bound as `bound_as`, inlined where its call with `arguments` stands: each parameter a local
    /// that holds its argument, then the body among the names the closure was bound among. `None` after a diagnostic.
    fn inline_closure(&mut self, scope: &mut ElaboratorScope, (source, bound_as): (BodyExpressionId, Option<DeclarationId>), arguments: &[BodyExpressionId], origin: &IrOrigin) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(source).clone();
        let BodyExpressionKind::Closure { params, body, .. } = node.kind else { return None };
        let mut statements = Vec::new();
        let mut bound = Vec::new();
        for (parameter, argument) in params.iter().zip(arguments) {
            let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(parameter.pattern).kind else {
                self.refuse(scope.values.file, node.span, ValueForm::ClosureParameterThatIsNotName);
                return None;
            };
            bound.push(self.digital().inlined_argument(scope, &mut statements, "closure", binding, *argument)?);
        }
        let (inner, value) = self.in_callable_environment(scope, bound_as, |analog, scope| {
            for argument in bound {
                argument.bind(scope);
            }
            analog.values().lower_inlined_closure(scope, source, body, origin)
        })?;
        statements.extend(inner);
        let value_type = value.map_or(ValueType::Unit, |value| self.type_of(value));
        if statements.is_empty() && value.is_some() {
            return value;
        }
        Some(self.emit(Expression::Block { statements, value }, value_type, origin.clone()))
    }
}
