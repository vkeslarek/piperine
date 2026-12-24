//! Which analog intrinsics a function or a closure reaches (§14.2.1), and the calls that are therefore expanded where they stand.
//!
//! `ddx`, `ac_stim` and `bound_step` stand wherever a run-time value is computed, a `fn`, a method and a closure included. Each
//! of the three belongs to the code that calls: a derivative reads the caller's probes and arguments, a stimulus and a step
//! bound are sites of the body's `analog` block. The past of a carrier (`ddt`, `delay`, `convolve`, `last_accepted`, §14 rule 3a)
//! is a site of the body too, of the node the caller names. So one rule holds for user and `std` functions alike: a call that reaches one is
//! inlined as statements where it stands (`digital/records.rs`), its parameters locals that hold the arguments, never made a function
//! of the IR. A function value that takes a reference, a node or a discrete carrier, is called the same way: a run holds none, so each call
//! names the one it is given (§3 rule 7). The name of such a function or closure stands for its source, read among the names it was bound among (a closure
//! captures by value where it is made, §1.5.14); one that is a value of the run is the number of the function it is
//! (`value/numbered_functions.rs`).

use std::collections::BTreeSet;
use std::rc::Rc;

use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin, StatementId as LoweredStmt};

use super::AnalogLowering;
use crate::elaboration::elaborator::{ElaboratorScope, IntrinsicReach};
use crate::elaboration::digital::emitting_callables::CapturedNames;
use crate::elaboration::digital::records::InlinedCall;
use crate::elaboration::structure::callables::CallableBody;
use crate::types::{CheckedType, Substitution};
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
    Function {
        /// The function.
        function: DeclarationId,
        /// Where its name is written, `None` for one a param holds that has no generic argument.
        named_at: Option<BodyExpressionId>,
        /// The name it was read through.
        bound_as: Option<DeclarationId>,
    },
}

impl AnalogLowering<'_, '_, '_> {
    /// What a call of the value `expression` runs when it reaches an intrinsic: the closure or the function it is, through
    /// the `let`s and the parameters that name it. `None` for any other value.
    pub(in crate::elaboration) fn intrinsic_callable(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> Option<(IntrinsicCallable, IntrinsicReach)> {
        let mut current = self.named_place(scope, expression);
        let mut bound_as = None;
        let mut seen = BTreeSet::new();
        loop {
            match &self.state.design.expression_node(current).kind {
                BodyExpressionKind::Closure { .. } => {
                    let reach = IntrinsicReach { takes_a_reference: self.closure_takes_a_reference(current), ..self.expression_reach(current) };
                    return reach.any().then_some((IntrinsicCallable::Closure { source: current, bound_as }, reach));
                }
                BodyExpressionKind::Path(path) => {
                    let Some(PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
                    // a param holds the closure or the function its placement bound (`callable_params.rs`)
                    let held = self.bound_callable(scope, named).map(|callable| callable.body.clone());
                    if let Some(CallableBody::Closure { site, .. }) = held {
                        bound_as = Some(named);
                        current = site;
                        continue;
                    }
                    if let Some(CallableBody::Function { function, .. }) = held {
                        let reach = IntrinsicReach { takes_a_reference: self.function_takes_a_reference(function), ..self.function_reach(function) };
                        return (reach.any() && !self.state.design.declaration_data(function).generics_span.is_some()).then_some((IntrinsicCallable::Function { function, named_at: None, bound_as: None }, reach));
                    }
                    if matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_)) {
                        let reach = IntrinsicReach { takes_a_reference: self.function_takes_a_reference(named), ..self.function_reach(named) };
                        return reach.any().then_some((IntrinsicCallable::Function { function: named, named_at: Some(current), bound_as }, reach));
                    }
                    // an assigned name holds a value, not one source
                    if self.state.types.is_assigned(named) || !seen.insert(named) {
                        return None;
                    }
                    let source = scope.values.let_sources.get(&named).copied().or_else(|| self.body_let_value(named))?;
                    bound_as = Some(named);
                    current = self.state.design.inside_parentheses(source);
                }
                _ => return None,
            }
        }
    }

    /// Whether `expression` is a closure or the name of a function that takes a reference: the value it is runs where a call names one.
    pub(in crate::elaboration) fn takes_a_reference(&self, expression: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Closure { .. } => self.closure_takes_a_reference(expression),
            BodyExpressionKind::Path(path) => matches!(self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(named)) if matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_)) && self.function_takes_a_reference(named)),
            _ => false,
        }
    }

    /// Whether the closure `closure` takes a reference: by the type a call gives a parameter, or by a name of its patterns.
    fn closure_takes_a_reference(&self, closure: BodyExpressionId) -> bool {
        let BodyExpressionKind::Closure { params, .. } = &self.state.design.expression_node(closure).kind else { return false };
        let is_given = matches!(self.typed(closure), Some(CheckedType::Fn(taken, ..)) if taken.iter().any(|taken| self.is_a_discrete_reference(taken) || self.is_no_value_of_a_run(taken)));
        is_given || params.iter().flat_map(|param| self.state.design.pattern_bindings(param.pattern)).any(|name| self.names_a_reference(name))
    }

    /// Whether a parameter of type `taken` takes a discrete carrier or an array of them, one that may be left out included (§3.2.8).
    fn is_a_discrete_reference(&self, taken: &CheckedType) -> bool {
        matches!(taken.optional_payload(self.state.design).unwrap_or(taken).innermost(), CheckedType::Carrier { .. })
    }

    /// Whether the function `function` takes a reference.
    fn function_takes_a_reference(&self, function: DeclarationId) -> bool {
        let design = self.state.design;
        design.declaration_data(function).children.iter().any(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_)) && self.names_a_reference(*child))
    }

    /// Whether the parameter `name` stands for a node or a discrete carrier, an optional one of either, or a bundle.
    fn names_a_reference(&self, name: DeclarationId) -> bool {
        self.state.types.handle(name) || self.state.types.optional_reference(name) || self.typed_local(name).is_some_and(|held| self.is_no_value_of_a_run(&held))
    }

    /// Whether `ty` is the type of a node, an array of them, a value with an optional node in a part, or a bundle.
    pub(in crate::elaboration) fn is_no_value_of_a_run(&self, ty: &CheckedType) -> bool {
        matches!(ty.innermost(), CheckedType::Node(_) | CheckedType::AnyNode) || self.holds_optional_node(Some(ty)) || self.is_bundle(Some(ty))
    }

    /// Whether the value `expression` is a function or a closure that holds a site (`IntrinsicReach::holds_site`): it has no value of
    /// its own, only calls.
    pub(in crate::elaboration) fn holds_site_callable(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        self.intrinsic_callable(scope, expression).is_some_and(|(_, reach)| reach.holds_site())
    }

    /// Makes `binding`, a `let` or a parameter, stand for `source`, a function or a closure that reaches an intrinsic: read later
    /// among the names it is bound among here, each assigned local copied by a statement of `out`.
    pub(in crate::elaboration) fn bind_callable(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, source: BodyExpressionId) {
        let (source, environment) = self.callable_environment(scope, out, source);
        Self::name_callable(scope, binding, source, environment);
    }

    /// The function or the closure `source` is and the names it is read among, each assigned local copied by a statement of `out`: a
    /// closure captures by value (§1.5.14). A name that stands for one already gives what it stands for.
    pub(in crate::elaboration) fn callable_environment(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, source: BodyExpressionId) -> (BodyExpressionId, Rc<CapturedNames>) {
        if let Some(held) = self.named_callable(scope, source) {
            return held;
        }
        let (copies, lets) = self.values().copy_captured(scope, source);
        out.extend(lets);
        let held = self.held_callable(scope, source);
        for (declaration, original) in copies {
            scope.values.local_index.insert(declaration, original);
        }
        held
    }

    /// [`Self::callable_environment`] in code that runs at elaboration, whose names hold no local.
    pub(in crate::elaboration) fn held_callable(&self, scope: &ElaboratorScope, source: BodyExpressionId) -> (BodyExpressionId, Rc<CapturedNames>) {
        let source = self.named_place(scope, source);
        self.named_callable(scope, source).unwrap_or_else(|| (source, Rc::new(CapturedNames::of(scope, self.state.constants.substitution().clone()))))
    }

    /// What the name `source` stands for and the names that is read among, when it names a function or a closure bound here.
    fn named_callable(&self, scope: &ElaboratorScope, source: BodyExpressionId) -> Option<(BodyExpressionId, Rc<CapturedNames>)> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.named_place(scope, source)).kind else { return None };
        let PomResolution::Declaration(named) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        Some((scope.values.let_sources.get(&named).copied()?, scope.values.callable_environments.get(&named)?.clone()))
    }

    /// Makes `binding` stand for `source`, read among the names of `environment`.
    pub(in crate::elaboration) fn name_callable(scope: &mut ElaboratorScope, binding: DeclarationId, source: BodyExpressionId, environment: Rc<CapturedNames>) {
        scope.values.let_sources.insert(binding, source);
        scope.values.callable_environments.insert(binding, environment);
    }

    /// What `lower` gives among the names the callable `bound_as` was bound among, or among those of `scope` for one no name holds.
    pub(in crate::elaboration) fn in_callable_environment<T>(&mut self, scope: &mut ElaboratorScope, bound_as: Option<DeclarationId>, lower: impl FnOnce(&mut AnalogLowering<'_, '_, '_>, &mut ElaboratorScope) -> T) -> T {
        let Some(environment) = bound_as.and_then(|name| scope.values.callable_environments.get(&name).cloned()) else { return lower(self, scope) };
        let outer = CapturedNames::of(scope, Substitution::new());
        environment.restore(scope);
        let lowered = self.digital().under_instance(Some(environment.substitution()), |digital| lower(&mut digital.analog(), scope));
        outer.restore(scope);
        lowered
    }

    /// A call of a value that is a function or a closure reaching an intrinsic, inlined where it stands. `None` for any
    /// other call, a probe among them, whose function names the branch and is never run (§14.1): it is lowered as it always is;
    /// `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn lower_intrinsic_value_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, arguments: &[BodyExpressionId], origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        if self.state.types.callee(call).is_some() || self.state.design.call_is_probe(call) {
            return None;
        }
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return None };
        let (callable, reach) = self.intrinsic_callable(scope, *callee)?;
        if !reach.belongs_to_its_caller() {
            // one that takes a reference and no more is called as any other the param that is the callee holds (`callable_params.rs`)
            if self.values().called_callable(scope, call).is_some() {
                return None;
            }
            // code that holds no local writes the body with the arguments in place
            if let IntrinsicCallable::Closure { source, bound_as } = callable
                && scope.digital.no_locals
                && let Some(expanded) = self.values().expand_closure_body(scope, (source, bound_as), arguments)
            {
                return Some(expanded);
            }
        }
        match callable {
            IntrinsicCallable::Function { function, named_at, bound_as } => {
                let slots: Vec<Option<BodyExpressionId>> = arguments.iter().copied().map(Some).collect();
                let under = named_at.and_then(|named_at| self.in_callable_environment(scope, bound_as, |analog, _| analog.functions().named_instance(named_at)));
                let under = under.map(|(_, under)| under).filter(|under| !under.is_empty());
                Some(self.digital().inline_emitting_value(scope, &InlinedCall { call, slots: &slots, function, under }, origin.clone()))
            }
            // one a param holds reads the environment its placement bound it with (`callable_params.rs`)
            IntrinsicCallable::Closure { source, bound_as: Some(holder) } if let Some(callable) = self.bound_callable(scope, holder).cloned() => {
                Some(self.values().inline_bound_closure(scope, (holder, &callable), source, arguments, origin.clone()))
            }
            IntrinsicCallable::Closure { source, bound_as } => Some(self.inline_closure(scope, (source, bound_as), arguments, origin)),
        }
    }

    /// The body of the closure `source`, bound as `bound_as`, inlined where its call with `arguments` stands: each parameter a local
    /// that holds its argument, then the body among the names the closure was bound among. `None` after a diagnostic.
    fn inline_closure(&mut self, scope: &mut ElaboratorScope, (source, bound_as): (BodyExpressionId, Option<DeclarationId>), arguments: &[BodyExpressionId], origin: &IrOrigin) -> Option<LoweredExpr> {
        let BodyExpressionKind::Closure { params, body, .. } = self.state.design.expression_node(source).kind.clone() else { return None };
        let mut statements = Vec::new();
        let given = self.digital().closure_arguments(scope, &mut statements, source, &params, arguments)?;
        let (inner, value) = self.in_callable_environment(scope, bound_as, |analog, scope| {
            for argument in given {
                argument.bind(scope);
            }
            analog.values().lower_inlined_closure(scope, source, body, origin.clone())
        })?;
        statements.extend(inner);
        Some(self.digital().inlined_block(statements, value, origin.clone()))
    }
}
