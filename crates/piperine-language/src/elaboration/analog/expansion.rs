//! A `fn` called where an expression is differentiated (Part IV §14.2.3): the call is
//! expanded where it stands, so the derivative of `ddx(diode_current(v(a, k)), v(a, k))` is the derivative of the
//! body of `diode_current` with its parameters read as the arguments.
//!
//! A `ddx` value is lowered standalone (`derivatives.rs`): it holds no local, and its derivative is built over one
//! expression. A `fn` called there is no IR function (its id would be handed out after the derivative is built,
//! `variants.rs`) and no block with locals: its body is *run*, symbolically (`symbolic.rs`), over an environment that
//! maps each parameter and each `let` of the body to the lowered expression it holds, and what the run returns is
//! the one expression the call stands for. The call binds its parameters first: a value to its lowered argument (and
//! to the constant it folds to, so the decisions of a recursion fold), an `Option` to the pair of its flag and its
//! payload, a `str` to its text, a handle to the caller's node. The methods of a type, a method through a bound and
//! a generic `fn` expand the same way, for the arguments their instance takes.

use super::AnalogLowering;
use std::collections::BTreeMap;

use piperine_ir::{TypeConstant, ExpressionId as LoweredExpr};

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
use super::unroll::{DEPTH, Expansion};
use crate::refusal::forms::StructureForm;
use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId};
use crate::elaboration::functions::instances::ConcreteValue;
use crate::types::{Callee, Substitution, CheckedType};

/// What the names of the `fn` being expanded stand for, taken before a call rebinds them and put back after it.
#[derive(Clone)]
pub(in crate::elaboration) struct Environment {
    /// A parameter or a `let`: the expression it holds.
    values: BTreeMap<DeclarationId, LoweredExpr>,
    /// An `Option` parameter: its flag and its payload.
    options: BTreeMap<DeclarationId, (LoweredExpr, LoweredExpr)>,
    /// A `str` parameter: its text.
    texts: BTreeMap<DeclarationId, String>,
    /// A handle parameter: the caller's node.
    handles: BTreeMap<DeclarationId, BodyExpressionId>,
    /// A name that folds to a constant here: a loop variable, a parameter whose argument folds.
    unrolled: Bindings,
}

impl Environment {
    /// The environment `scope` has now.
    pub(in crate::elaboration) fn of(scope: &ElaboratorScope) -> Environment {
        Environment { values: scope.analog.values.clone(), options: scope.analog.option_values.clone(), texts: scope.digital.texts.clone(), handles: scope.digital.handles.clone(), unrolled: scope.values.unrolled.clone() }
    }

    /// Puts this environment back in `scope`.
    pub(in crate::elaboration) fn restore(self, scope: &mut ElaboratorScope) {
        scope.analog.values = self.values;
        scope.analog.option_values = self.options;
        scope.digital.texts = self.texts;
        scope.digital.handles = self.handles;
        scope.values.unrolled = self.unrolled;
    }
}

/// One parameter of an expanded `fn`, evaluated where the call stands, before any parameter is rebound.
pub(in crate::elaboration) enum ExpansionArgument {
    /// A value, and the constant it folds to when it does.
    Value { param: DeclarationId, value: LoweredExpr, folded: Option<TypeConstant> },
    /// An `Option`: its flag and its payload.
    Option { param: DeclarationId, flag: LoweredExpr, payload: LoweredExpr },
    /// A `str`: its text.
    Text { param: DeclarationId, text: String },
    /// A handle: the caller's node.
    Handle { param: DeclarationId, target: BodyExpressionId },
}

impl ExpansionArgument {
    /// Binds the parameter in `scope`.
    pub(in crate::elaboration) fn bind(self, scope: &mut ElaboratorScope) {
        match self {
            ExpansionArgument::Value { param, value, folded } => {
                scope.analog.values.insert(param, value);
                match folded {
                    Some(constant) => scope.values.unrolled.bind(param, constant),
                    None => {
                        scope.values.unrolled.unbind(param);
                    }
                }
            }
            ExpansionArgument::Option { param, flag, payload } => {
                scope.analog.option_values.insert(param, (flag, payload));
            }
            ExpansionArgument::Text { param, text } => {
                scope.digital.texts.insert(param, text);
            }
            ExpansionArgument::Handle { param, target } => {
                scope.digital.handles.insert(param, target);
            }
        }
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// A call of a plain or generic `fn` inside a differentiated value, expanded; `None` for a call that is no `fn` (a
    /// probe, a core primitive, an `extern` function, a module) and is lowered as it always is. `Some(None)` after a
    /// diagnostic.
    pub(in crate::elaboration) fn expand_function_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<Option<LoweredExpr>> {
        let before = self.state.diagnostics.len();
        let expanded = self.expand_function_call_symbolically(scope, call)?;
        Some(expanded.or_else(|| self.call_for_the_differentiator(scope, call, before)))
    }

    /// The call `call` of a `fn` as a call of the IR function: what a body the symbolic run has no reading of (a loop, an
    /// early return, a `break`, an `if let`, a pattern `let`) is left to, the differentiator, which gives the function a
    /// tangent function. It replaces the refusals of the run, when every diagnostic the run made is a refusal by name; any other
    /// diagnostic is the call's. `None` after a diagnostic.
    fn call_for_the_differentiator(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, before: usize) -> Option<LoweredExpr> {
        if !self.state.diagnostics[before..].iter().all(|found| crate::refusal::Refusal::is_refusal(&found.diagnostic)) {
            return None;
        }
        self.state.diagnostics.truncate(before);
        scope.analog.differentiated = false;
        let lowered = self.values().lower_expression(scope, call);
        scope.analog.differentiated = true;
        lowered
    }

    /// `expand_function_call`, the symbolic run itself.
    fn expand_function_call_symbolically(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<Option<LoweredExpr>> {
        let Some(Callee::Function(function)) = self.state.types.callee(call) else { return None };
        if matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(f) if f.abi.is_some()) {
            return None;
        }
        let Some(binding) = self.state.types.binding(call).map(<[_]>::to_vec) else {
            self.elaboration.refuse(scope.values.file, self.state.design.expression_node(call).span, StructureForm::CallWhoseArgumentsTypeCheckerDidNot);
            return Some(None);
        };
        // a generic `fn` runs for the arguments the checker read from the call
        if self.state.design.declaration_data(function).generics_span.is_some() {
            let Some(instance) = self.functions().concrete_instance(call) else { return Some(None) };
            let substitution = self.instance_substitution(instance.item, &instance.arguments);
            return Some(self.expand_under(scope, call, instance.item, binding, Some(substitution)));
        }
        Some(self.expand_under(scope, call, function, binding, None))
    }

    /// The call `receiver.f(arguments)` of the method `function` inside a differentiated value, its receiver and arguments in
    /// the `slots` of its parameters, expanded for the `impl` arguments `instance` the receiver's type gives. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn expand_method_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId, slots: Vec<Option<BodyExpressionId>>, instance: Vec<ConcreteValue>) -> Option<LoweredExpr> {
        let substitution = (!instance.is_empty()).then(|| self.instance_substitution(function, &instance));
        let before = self.state.diagnostics.len();
        let expanded = self.expand_under(scope, call, function, slots, substitution);
        expanded.or_else(|| self.call_for_the_differentiator(scope, call, before))
    }

    /// The call `call` of a trait's function with no `self` through a type inside a differentiated value, expanded for the
    /// function `function` and the instance `instance` the dispatch chose (`W::f(..)`, `Self::f(..)`, `S::f(..)`). `None`
    /// after a diagnostic.
    pub(in crate::elaboration) fn expand_associated_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId, instance: Vec<ConcreteValue>) -> Option<LoweredExpr> {
        let Some(binding) = self.state.types.binding(call).map(<[_]>::to_vec) else {
            self.elaboration.refuse(scope.values.file, self.state.design.expression_node(call).span, StructureForm::CallWhoseArgumentsTypeCheckerDidNot);
            return None;
        };
        let substitution = (!instance.is_empty()).then(|| self.instance_substitution(function, &instance));
        let before = self.state.diagnostics.len();
        let expanded = self.expand_under(scope, call, function, binding, substitution);
        expanded.or_else(|| self.call_for_the_differentiator(scope, call, before))
    }

    /// `expand` under the substitution of the instance, when there is one.
    fn expand_under(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId, slots: Vec<Option<BodyExpressionId>>, substitution: Option<Substitution>) -> Option<LoweredExpr> {
        let outer = substitution.map(|substitution| self.state.constants.set_substitution(substitution));
        let expanded = self.expand(scope, call, function, &slots);
        if let Some(outer) = outer {
            self.state.constants.set_substitution(outer);
        }
        expanded
    }

    /// The call `call` of `function` with the argument `slots` (one per parameter, `None` for one left out),
    /// expanded: its body run over the environment its parameters make (`symbolic.rs`). `None` after a diagnostic.
    fn expand(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId, slots: &[Option<BodyExpressionId>]) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(call).span;
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(f) = &data.kind else { return None };
        let Some(body) = f.body.clone() else {
            self.refuse(scope.values.file, span, StructureForm::CallOfFunctionWithNoBodyInside);
            return None;
        };
        if self.state.types.emits(function).is_some() {
            self.refuse(scope.values.file, span, StructureForm::CallOfFunctionThatEmitsInsideDdx);
            return None;
        }
        if !self.may_expand(scope, function, span) {
            return None;
        }
        let arguments = self.expanded_arguments(scope, call, &data.children, slots)?;
        let before = Environment::of(scope);
        for argument in arguments {
            argument.bind(scope);
        }
        if scope.analog.expanding.is_empty() {
            scope.analog.forks = 0;
        }
        scope.analog.expanding.push(Expansion::begin(function, scope.values.decisions));
        // the body is run in the file the function is written in; a fault in another than the call's is labelled with it
        let caller = scope.values.enter_callee(data.file, span);
        let (before, site) = (self.state.diagnostics.len(), scope.values.called_from);
        let value = crate::stack::Stack::deep(|| self.run_body(scope, &body, span));
        scope.values.leave_callee(caller);
        self.label_call(before, data.file, site);
        scope.analog.expanding.pop();
        before.restore(scope);
        value
    }

    /// Whether the call of `function` may be expanded one level deeper: a recursion is followed to 1 024 calls and
    /// while the decisions it hangs on fold (`E0126` naming the function otherwise, §3 rule 12).
    pub(in crate::elaboration) fn may_expand(&mut self, scope: &ElaboratorScope, function: DeclarationId, span: Span) -> bool {
        // the depth is the recursion's: a function that is not open is no part of it, however deep the calls around it
        if scope.analog.expanding.len() >= DEPTH && scope.analog.expanding.iter().any(|open| open.is_of(function)) {
            self.unfoldable_recursion(scope, function, span, "it is deeper than 1 024 calls");
            return false;
        }
        if scope.analog.expanding.iter().any(|open| open.hangs_on_unfolded(function, scope.values.decisions)) {
            self.unfoldable_recursion(scope, function, span, "a decision it hangs on does not fold");
            return false;
        }
        true
    }

    /// Each parameter of `function` with its argument evaluated where the call stands. `None` after a diagnostic.
    pub(in crate::elaboration) fn expanded_arguments(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, children: &[DeclarationId], slots: &[Option<BodyExpressionId>]) -> Option<Vec<ExpansionArgument>> {
        let params: Vec<DeclarationId> = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::FnParam(_))).collect();
        let mut arguments = Vec::new();
        for (index, (param, slot)) in params.iter().zip(slots).enumerate() {
            let local = self.typed_local(*param);
            let argument = match (local.as_ref(), *slot) {
                (Some(local), slot) if local.is_optional(self.state.design) => {
                    let payload = local.optional_payload(self.state.design)?;
                    let [flag, payload] = self.values().lower_option_slot(scope, slot, payload, call)?;
                    ExpansionArgument::Option { param: *param, flag, payload }
                }
                // a parameter left out is `Omittable::omitted()` of its type (§3.2.2)
                (_, None) => ExpansionArgument::Value { param: *param, value: self.values().lower_omitted(scope, call, index)?, folded: None },
                (_, Some(arg)) if self.state.types.handle(*param) => ExpansionArgument::Handle { param: *param, target: self.functions().handle_argument_target(scope, arg) },
                (Some(CheckedType::Str), Some(arg)) => match self.digital().text_of(scope, arg) {
                    Some(text) => ExpansionArgument::Text { param: *param, text },
                    None => {
                        self.elaboration.refuse(scope.values.file, self.state.design.expression_node(arg).span, StructureForm::StrThatIsNotTextAfterExpansion);
                        return None;
                    }
                },
                (_, Some(arg)) => {
                    let folded = self.fold_scalar(scope, arg);
                    ExpansionArgument::Value { param: *param, value: self.values().lower_expression(scope, arg)?, folded }
                }
            };
            arguments.push(argument);
        }
        Some(arguments)
    }

    /// The constant `expr` folds to over the frame's params and the names an expansion has bound; `None` when it is no
    /// scalar constant here.
    pub(super) fn fold_scalar(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<TypeConstant> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        match self.state.constants.value(expr, &bindings) {
            Ok(constant @ (TypeConstant::Integer(_) | TypeConstant::Bool(_) | TypeConstant::Real(_))) => Some(constant),
            _ => None,
        }
    }
}
