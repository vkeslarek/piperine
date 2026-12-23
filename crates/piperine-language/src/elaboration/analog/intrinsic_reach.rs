//! Which analog intrinsics a function or a closure reaches (§14.2.1), and the calls that are therefore expanded where they stand.
//!
//! `ddx`, `ac_stim` and `bound_step` stand wherever a run-time value is computed, a `fn`, a method and a closure included. Each
//! of the three belongs to the code that calls: a derivative reads the caller's probes and arguments, a stimulus and a step
//! bound are sites of the body's `analog` block. The past of a carrier (`ddt`, `delay`, `convolve`, `last_accepted`, §14 rule 3a)
//! is a site of the body too, of the node the caller names. So one rule holds for user and `std` functions alike: a call that reaches one is
//! expanded in the caller's scope (`expansion.rs`), and where the expansion has no reading of the body it is inlined
//! (`digital/records.rs`), never made a function of the IR. A function or closure that reaches a site therefore
//! has no value of its own, and one used as a value is refused by name.

use std::collections::BTreeSet;

use piperine_ir::ExpressionId as LoweredExpr;

use super::AnalogLowering;
use crate::elaboration::elaborator::{ElaboratorScope, IntrinsicReach};
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, PomResolution};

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
                    let assigned = scope.values.assigned_values.contains_key(&named) || scope.values.unreadable.contains_key(&named) || scope.values.replay_held.contains_key(&named);
                    if assigned || !seen.insert(named) {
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

    /// Whether the value `expression` is a function or a closure that holds a site (`IntrinsicReach::holds_site`): it has no value of
    /// its own, only calls.
    pub(in crate::elaboration) fn holds_site_callable(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        self.intrinsic_callable(scope, expression).is_some_and(|(_, reach)| reach.holds_site())
    }

    /// Whether the call `call` of `function` is expanded where it stands: it is made inside a differentiated value, `function`
    /// reaches an intrinsic, or an argument is a function or a closure that holds a site.
    pub(in crate::elaboration) fn expands_call(&self, scope: &ElaboratorScope, call: BodyExpressionId, function: DeclarationId) -> bool {
        if scope.analog.kept_call == Some(call) {
            return false;
        }
        if scope.analog.differentiated || scope.analog.symbolic_calls {
            return true;
        }
        if self.state.types.record_arguments(call).is_some() {
            return false;
        }
        self.function_reach(function).any() || self.state.types.binding(call).is_some_and(|slots| slots.iter().flatten().any(|argument| self.holds_site_callable(scope, *argument)))
    }

    /// A call of a value that is a function or a closure reaching an intrinsic, expanded where it stands. `None` for any
    /// other call, which is lowered as it always is; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn lower_intrinsic_value_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, arguments: &[BodyExpressionId]) -> Option<Option<LoweredExpr>> {
        if scope.analog.kept_call == Some(call) || self.state.types.callee(call).is_some() {
            return None;
        }
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return None };
        let (callable, reach) = self.intrinsic_callable(scope, *callee)?;
        match callable {
            IntrinsicCallable::Function(function) => {
                let slots = arguments.iter().copied().map(Some).collect();
                Some(self.expand_method_call(scope, call, function, slots, Vec::new()))
            }
            // a closure that only differentiates, called inside a loop that stays a loop, reads the loop's own locals: it is called
            IntrinsicCallable::Closure { .. } if !reach.holds_site() && !scope.values.loops.is_empty() => None,
            IntrinsicCallable::Closure { source, bound_as } => self.expand_intrinsic_closure(scope, call, (source, bound_as), arguments, reach),
        }
    }

    /// The body of the closure `source` lowered where the call `call` stands, its parameters standing for the arguments, in a
    /// scope that holds no local of its own, so it reads what it captured where it was bound (§1.5.14). `None` for a closure
    /// that leaves early, which is called.
    fn expand_intrinsic_closure(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, (source, bound_as): (BodyExpressionId, Option<DeclarationId>), arguments: &[BodyExpressionId], reach: IntrinsicReach) -> Option<Option<LoweredExpr>> {
        let span = self.state.design.expression_node(call).span;
        let guard = if reach.bounds && !scope.analog.observed {
            match self.standalone_guard(scope, span, "a `bound_step`") {
                Some(guard) => guard,
                None => return Some(None),
            }
        } else {
            None
        };
        let mut standalone = Self::standalone_scope(scope);
        standalone.values.locals = scope.values.locals.clone();
        Self::enter_expansion(scope, &mut standalone, call, (reach, guard));
        // a statement of the body is no statement of the `analog` block's own list: a `bound_step` there is moved to it
        standalone.analog.block_depth = 1;
        standalone.analog.symbolic_calls |= reach.differentiates;
        let lowered = self.values().expand_closure_body(&mut standalone, (source, bound_as), arguments);
        scope.exchange_limit_sites(&mut standalone);
        let lowered = lowered?;
        scope.adopt_standalone(&mut standalone);
        scope.values.locals = standalone.values.locals;
        Some(lowered)
    }

    /// Prepares `standalone`, the scope the body the call `call` runs is lowered in, for the sites `reach` says it reaches: they
    /// run under the arms around the call, held as `guard` for a `bound_step` and as the arms themselves for a `limit`, and a
    /// `limit` is numbered among those of `scope`.
    pub(super) fn enter_expansion(scope: &mut ElaboratorScope, standalone: &mut ElaboratorScope, call: BodyExpressionId, (reach, guard): (IntrinsicReach, Option<LoweredExpr>)) {
        if reach.limits {
            standalone.analog.guards = scope.analog.guards.clone();
        } else {
            standalone.analog.branch_conditions.extend(guard);
        }
        scope.exchange_limit_sites(standalone);
        standalone.analog.expanded_calls.push(call);
    }

    /// Whether the call of `function` is expanded in a scope that holds no local: it places a site under a condition of its own,
    /// which the solver evaluates apart from the block.
    pub(super) fn expands_alone(&self, function: DeclarationId, reach: IntrinsicReach) -> bool {
        let decides = |body: &crate::pom::BlockNode| self.body_expressions(body).into_iter().any(|inside| matches!(self.state.design.expression_node(inside).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. }));
        reach.bounds || (reach.limits && matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(declared) if declared.body.as_ref().is_some_and(decides)))
    }
}
