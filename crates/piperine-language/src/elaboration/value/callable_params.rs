//! Calls of a param that holds a function value (§8.1.19, §8.4.1, §1.5.14): `f(v(c))` of `f: F` with `F: Fn(f64) -> f64`. The body variant
//! fixes which closure or function `f` is (`structure/callables.rs`), so the call runs that one: a function as any call of it, a
//! closure lowered where it is called or called as a value, its body read under the environment it was bound with.

use std::collections::BTreeMap;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, StatementId as LoweredStmt, TypeConstant, ValueType};

use super::ValueLowering;
use crate::elaboration::constants::Bindings;
use crate::elaboration::digital::emitting_callables::{CapturedNames, EmittingCallable, InlinedArgument};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::callables::{CallableBody, CallableValue, ClosureEnvironment, EnvironmentEntry, EnvironmentRead, EnvironmentSource};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, FileId, PatternId, PomResolution};
use crate::types::Substitution;

/// How many `let`s that name one another a callee is followed through (`let g = f;`).
const CALLEE_NAMES: usize = 32;

/// What the code around a closure's body read, to go back to after it (`ValueLowering::leave_callable`).
struct CallableCaller {
    /// The file of the code.
    file: FileId,
    /// The key params it read.
    keys: Bindings,
    /// The constants its names stood for.
    unrolled: Bindings,
    /// The captured values it read.
    environment: ClosureEnvironment,
    /// The function values its captured names held.
    callables: BTreeMap<DeclarationId, TypeConstant>,
    /// The params its types read.
    frame_params: Bindings,
    /// The generic arguments it stood under.
    substitution: Substitution,
}

impl ValueLowering<'_, '_, '_> {
    /// The name that holds the function value the call `call` calls: a param, a name a closure captured, or a module-body `let` of
    /// one. `None` for a call of anything else.
    pub(in crate::elaboration) fn called_callable(&self, scope: &ElaboratorScope, call: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return None };
        let mut at = *callee;
        for _ in 0..CALLEE_NAMES {
            let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.state.design.inside_parentheses(at)).kind else { return None };
            let PomResolution::Declaration(named) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
            if self.bound_callable(scope, named).is_some() {
                return Some(named);
            }
            at = self.body_let_value(named)?;
        }
        None
    }

    /// The call `call` of the function value `holder` holds, with `arguments`. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_callable_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, holder: DeclarationId, arguments: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let callable = self.bound_callable(scope, holder)?.clone();
        let (site, parameters) = match &callable.body {
            CallableBody::Function { function, site } => return self.lower_callable_function(scope, call, (*function, *site, &callable.substitution), arguments, origin),
            CallableBody::Closure { site, parameters, .. } => (*site, parameters),
        };
        if scope.digital.no_locals && let Some(lowered) = self.expand_closure_body(scope, (site, Some(holder)), arguments) {
            return lowered;
        }
        // one that writes records or reaches an analog intrinsic, that takes a node or a pattern, or whose value is a leaf runs where it
        // is called
        let runs_in_place = self.digital().is_emitting_param(scope, holder) || self.expression_reach(site).any() || !parameters.iter().all(|parameter| self.names_a_value(*parameter)) || self.leaf_type_of_expression(scope, site).is_some() || self.is_numbered(site);
        if runs_in_place {
            return self.inline_bound_closure(scope, (holder, &callable), site, arguments, origin);
        }
        self.call_bound_closure(scope, (holder, &callable), site, arguments, origin)
    }

    /// A call of the function `function`, held as a value: as a call of its name is lowered, for the instance its name was written at.
    fn lower_callable_function(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, (function, site, substitution): (DeclarationId, Option<BodyExpressionId>, &Substitution), arguments: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let instance = match site {
            Some(site) => {
                let outer = self.state.constants.set_substitution(substitution.clone());
                let instance = self.functions().concrete_instance(site);
                self.state.constants.set_substitution(outer);
                instance?.arguments
            }
            None => Vec::new(),
        };
        let slots: Vec<Option<BodyExpressionId>> = arguments.iter().copied().map(Some).collect();
        if let Some(inlined) = self.lower_inlined_call(scope, (call, function), &slots, &instance, &origin) {
            return inlined;
        }
        let lowered = arguments.iter().map(|argument| self.lower_expression(scope, *argument)).collect::<Option<Vec<_>>>()?;
        let (id, ret) = self.functions().request_instance(function, instance)?;
        Some(self.emit(Expression::Call { function: id, arguments: lowered }, ret, origin))
    }

    /// The closure at `site`, which `holder` holds, made here and called with `arguments`: one that leaves early leaves itself alone.
    fn call_bound_closure(&mut self, scope: &mut ElaboratorScope, bound: (DeclarationId, &CallableValue), site: BodyExpressionId, arguments: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let lowered = arguments.iter().map(|argument| self.lower_expression(scope, *argument)).collect::<Option<Vec<_>>>()?;
        let made = self.bound_closure_value(scope, bound, site, origin.clone())?;
        let ValueType::Fn(_, result) = self.type_of(made) else {
            let node = self.state.design.expression_node(site);
            let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
            self.broken_invariant(file, span, "a callee whose function value has no function type once lowered reached lowering");
            return None;
        };
        Some(self.emit(Expression::CallValue { callee: made, arguments: lowered }, *result, origin))
    }

    /// The closure at `site`, which `bound` names, as a value of the body that reads it. `None` after a diagnostic.
    fn bound_closure_value(&mut self, scope: &mut ElaboratorScope, bound: (DeclarationId, &CallableValue), site: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let BodyExpressionKind::Closure { params, body, .. } = self.state.design.expression_node(site).kind.clone() else { return None };
        let caller = self.enter_callable(scope, bound)?;
        let made = self.lower_closure(scope, site, &params, body, origin);
        self.leave_callable(scope, caller);
        made
    }

    /// The function value `holder` holds, read at `expr` as a value of type `value_type` (`apply(f, x)`, `let g = f;`): its closure made
    /// here, or the function it names. `None` after a diagnostic.
    pub(super) fn lower_callable_value(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, holder: DeclarationId, value_type: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let callable = self.bound_callable(scope, holder)?.clone();
        match &callable.body {
            CallableBody::Closure { .. } if self.is_numbered(expr) => self.number_function(scope, (expr, EmittingCallable::Param(holder)), origin),
            CallableBody::Closure { site, .. } => self.bound_closure_value(scope, (holder, &callable), *site, origin),
            CallableBody::Function { function, site: None } => self.lower_function_value(scope, (expr, *function), value_type, origin),
            // a generic function is the instance its name was written at
            CallableBody::Function { site: Some(site), .. } => {
                let outer = self.state.constants.set_substitution(callable.substitution.clone());
                let lowered = self.lower_expression(scope, *site);
                self.state.constants.set_substitution(outer);
                lowered
            }
        }
    }

    /// The body of the closure at `site`, which `bound` names, run where its call with `arguments` stands.
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn inline_bound_closure(&mut self, scope: &mut ElaboratorScope, bound: (DeclarationId, &CallableValue), site: BodyExpressionId, arguments: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let BodyExpressionKind::Closure { params, .. } = self.state.design.expression_node(site).kind.clone() else { return None };
        let mut out = Vec::new();
        let given = self.digital().closure_arguments(scope, &mut out, site, &params, arguments)?;
        self.run_bound_closure(scope, bound, site, (out, given), origin)
    }

    /// The body of the closure at `site`, which `bound` names, with its parameters bound as `given`, after the statements `out`. `None`
    /// after a diagnostic.
    pub(super) fn run_bound_closure(&mut self, scope: &mut ElaboratorScope, bound: (DeclarationId, &CallableValue), site: BodyExpressionId, (mut out, given): (Vec<LoweredStmt>, Vec<InlinedArgument>), origin: IrOrigin) -> Option<LoweredExpr> {
        let (_, body) = self.digital().closure_parts(site);
        let names = CapturedNames::of(scope, Substitution::new());
        for argument in given {
            argument.bind(scope);
        }
        let caller = self.enter_callable(scope, bound)?;
        let lowered = self.lower_inlined_closure(scope, site, body, origin.clone());
        self.leave_callable(scope, caller);
        names.restore(scope);
        let (statements, value) = lowered?;
        out.extend(statements);
        Some(self.digital().inlined_block(out, value, origin))
    }

    /// The body `body` of the closure `bound` names, lowered where it is called, its parameters bound already.
    pub(super) fn lower_callable_body(&mut self, scope: &mut ElaboratorScope, bound: (DeclarationId, &CallableValue), body: BodyExpressionId) -> Option<LoweredExpr> {
        let caller = self.enter_callable(scope, bound)?;
        let lowered = self.lower_expression(scope, body);
        self.leave_callable(scope, caller);
        lowered
    }

    /// Whether the closure parameter `pattern` is a name of a value: no node, no carrier and no pattern to take apart.
    fn names_a_value(&self, pattern: PatternId) -> bool {
        matches!(self.state.design.pattern_node(pattern).kind, BodyPatternKind::Identifier { binding, sub: None, .. } if !self.state.types.handle(binding))
    }

    /// Reads the code after it as the body of the closure `callable`, which `holder` holds: its file, its generic arguments and what it
    /// captured. What the code before read comes back with `leave_callable`; `None` after a diagnostic.
    fn enter_callable(&mut self, scope: &mut ElaboratorScope, (holder, callable): (DeclarationId, &CallableValue)) -> Option<CallableCaller> {
        let environment = self.callable_environment(scope, holder, callable)?;
        let CallableBody::Closure { site, .. } = &callable.body else { return None };
        let file = self.state.design.declaration_data(self.state.design.expression_node(*site).owner).file;
        let substitution = self.state.constants.set_substitution(callable.substitution.clone());
        let mut fixed = Bindings::new();
        for (name, tree, read) in &callable.fixed {
            match self.structure().template_field_constant(*read, tree) {
                Ok(value) => self.bind_param(&mut fixed, *name, value),
                Err(fault) => {
                    self.state.constants.set_substitution(substitution);
                    self.const_fault(&fault, "a value a closure captured");
                    return None;
                }
            }
        }
        let read = self.frame_bindings(scope.values.frame).overlaid(&fixed);
        let frame_params = self.state.constants.set_frame_params(read);
        let (keys, unrolled) = (scope.values.keys.overlaid(&fixed), scope.values.unrolled.overlaid(&fixed));
        Some(CallableCaller {
            file: std::mem::replace(&mut scope.values.file, file),
            keys: std::mem::replace(&mut scope.values.keys, keys),
            unrolled: std::mem::replace(&mut scope.values.unrolled, unrolled),
            environment: std::mem::replace(&mut scope.values.environment, environment),
            callables: std::mem::replace(&mut scope.values.callables, callable.callables.iter().copied().collect()),
            frame_params,
            substitution,
        })
    }

    /// Back to the code `caller` left.
    fn leave_callable(&mut self, scope: &mut ElaboratorScope, caller: CallableCaller) {
        scope.values.file = caller.file;
        scope.values.keys = caller.keys;
        scope.values.unrolled = caller.unrolled;
        scope.values.environment = caller.environment;
        scope.values.callables = caller.callables;
        self.state.constants.set_frame_params(caller.frame_params);
        self.state.constants.set_substitution(caller.substitution);
    }

    /// What the function value `callable`, which `holder` holds where `scope` reads it, captured: the params of the instance that hold
    /// it, or, in a hoisted module, which has no instance, the values its placer reads. `None` after a diagnostic.
    fn callable_environment(&mut self, scope: &mut ElaboratorScope, holder: DeclarationId, callable: &CallableValue) -> Option<ClosureEnvironment> {
        if scope.values.frame == 0 || scope.values.callables.contains_key(&holder) {
            return Some(scope.values.environment.of_holder(holder));
        }
        let mut environment = ClosureEnvironment::default();
        for entry in &callable.environment {
            let read = self.structure().in_caller(scope, |structure, scope| structure.values().placed_read(scope, entry))?;
            environment.insert(entry.key.clone(), read);
        }
        Some(environment)
    }

    /// The captured value `entry` as the placement that gave it reads it, `scope` being the placer's.
    fn placed_read(&mut self, scope: &mut ElaboratorScope, entry: &EnvironmentEntry) -> Option<EnvironmentRead> {
        let EnvironmentSource::Passed(key) = &entry.source else {
            return self.lower_expression(scope, entry.read).map(EnvironmentRead::Value);
        };
        let found = key.split().and_then(|(holder, inner)| {
            let callable = self.bound_callable(scope, holder)?.clone();
            self.callable_environment(scope, holder, &callable)?.get(&inner).cloned()
        });
        if found.is_none() {
            self.internal_error("a function value passed on has no environment in the module that passes it");
        }
        found
    }

    /// A read of the captured value `read`.
    pub(super) fn environment_expression(&mut self, read: EnvironmentRead, origin: IrOrigin) -> LoweredExpr {
        match read {
            EnvironmentRead::Param(index, value_type) => self.emit(Expression::Param(index), value_type, origin),
            EnvironmentRead::Value(value) => value,
        }
    }
}
