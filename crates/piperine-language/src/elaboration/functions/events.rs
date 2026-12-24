//! Functions that return `Event` (part IV §13 rule 7, design D14): an IR function is a pure value and an event is
//! not (it has a pin, a guard and a place in a reaction's head), so a call of a `fn` whose result is `Event` is no IR
//! function. It is inlined where it stands: the event its body yields becomes the event of the head, of the body read,
//! of the guard or of the module result the call is written in, and a call inside that body nests the inlining.
//!
//! The parameters bind as `expansion.rs` binds them (the checker's slot per parameter; a handle to the caller's carrier,
//! a `str` to its text, any other parameter to the argument lowered where the call
//! stands) and are put back when the body is done, so two calls of one function never see each other's arguments. The
//! body runs at elaboration, step by step (`event_runs.rs`). A recursion unrolls through the same expansion stack as the one of
//! `analog`.

use super::FunctionLowering;
use crate::elaboration::digital::events::Disjunct;
use crate::elaboration::analog::expansion::{Environment, ExpansionArgument};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::analog::symbolic::{SymbolicStep, SymbolicTarget};
use crate::elaboration::analog::unroll::Expansion;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind};
use crate::types::{Callee, Substitution, CheckedType};

impl FunctionLowering<'_, '_, '_> {
    /// Whether `function` is a `fn` whose declared result is an `Event` (§13 rule 7). The type of a call is not asked: a
    /// call read as a `bool` (§13 rules 2 and 9) is typed `bool`, and is the same call of the same function.
    pub(in crate::elaboration) fn is_event_function(&self, function: DeclarationId) -> bool {
        matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(function_data) if function_data.return_type.is_some_and(|ret| self.typed_written(ret) == Some(CheckedType::Event)))
    }

    /// The disjuncts of the call `call` of the event function `function`: those of the event its body yields, over the
    /// parameters the call binds (§13 rule 7). `None` after a diagnostic.
    pub(in crate::elaboration) fn event_function_disjuncts(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId) -> Option<Vec<Disjunct>> {
        let Some(slots) = self.state.types.binding(call).map(<[_]>::to_vec) else {
            self.internal_error("a call of a function that returns an `Event` whose arguments the check did not bind");
            return None;
        };
        // a function generic over a nature runs for the nature the call is instantiated at
        if self.state.design.declaration_data(function).generics_span.is_some() {
            let instance = self.concrete_instance(call)?;
            let substitution = self.instance_substitution(instance.item, &instance.arguments);
            return self.event_function_under(scope, call, instance.item, slots, Some(substitution));
        }
        self.event_function_under(scope, call, function, slots, None)
    }

    /// Whether the call `call` is of a method, or of a function of a trait, whose declared result is an `Event`.
    pub(in crate::elaboration) fn is_event_method(&self, call: BodyExpressionId) -> bool {
        matches!(self.state.types.callee(call), Some(Callee::Method(function) | Callee::Bound { item: function }) if self.is_event_function(function))
    }

    /// Whether the call `call` of a method gives an aggregate of which a part is asked for as an event.
    pub(in crate::elaboration) fn gives_event_parts(&self, scope: &ElaboratorScope, call: BodyExpressionId) -> bool {
        !scope.digital.event_parts.is_empty() && matches!(self.state.types.callee(call), Some(Callee::Method(function) | Callee::Bound { item: function }) if self.has_body(function) || self.state.design.is_trait_function(function))
    }

    /// Whether `function` is a `fn` with a body, which a call can be expanded over.
    pub(in crate::elaboration) fn has_body(&self, function: DeclarationId) -> bool {
        matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(function_data) if function_data.body.is_some())
    }

    /// The disjuncts of `chosen`, an `if`, a `match` or a block whose value is an event, run as the body of a function that
    /// returns one: a choice that folds is its arm, and one decided at the instant guards the event of each arm by what
    /// selects it (§13 rule 8). `None` after a diagnostic.
    pub(in crate::elaboration) fn chosen_event_disjuncts(&mut self, scope: &mut ElaboratorScope, chosen: BodyExpressionId) -> Option<Vec<Disjunct>> {
        self.event_of_steps(scope, vec![SymbolicStep::Expression { expression: chosen, target: SymbolicTarget::Result }])
    }

    /// The disjuncts of the event `steps`, code read at elaboration, give: the names they set are theirs alone. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn event_of_steps(&mut self, scope: &mut ElaboratorScope, steps: Vec<SymbolicStep>) -> Option<Vec<Disjunct>> {
        let before = Environment::of(scope);
        let disjuncts = crate::stack::Stack::deep(|| self.run_event_steps(scope, steps));
        before.restore(scope);
        disjuncts
    }

    /// The disjuncts of the call `call` of a method whose result is an `Event` (`x.fires()`, `Trait::fires(x)`, or a
    /// call through a bound): the body of the `impl`'s function for the receiver's type, or the trait's default body,
    /// over the receiver and the arguments (§3.7.8, §13 rule 7). `None` after a diagnostic.
    pub(in crate::elaboration) fn event_method_disjuncts(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<Vec<Disjunct>> {
        let (Some(Callee::Method(named) | Callee::Bound { item: named }), Some((receiver, arguments))) = (self.state.types.callee(call), self.method_operands(call)) else { return None };
        let receiver_type = self.typed(receiver)?;
        let target = if self.state.design.is_trait_function(named) {
            let Some(target) = self.values().bound_implementation(call, named, &receiver_type) else {
                self.internal_error("a call of a method that returns an `Event` which no `impl` gives for its receiver");
                return None;
            };
            target
        } else {
            named
        };
        let instance = if self.state.design.is_trait_function(target) {
            self.values().trait_function_instance(scope, call, target, receiver)?
        } else if self.is_generic_impl_item(target) {
            self.values().method_impl_arguments(scope, call, target, receiver)?
        } else {
            Vec::new()
        };
        // the receiver and the arguments in the slots of the parameters, by the checker's one binder (§3.2)
        let slots: Vec<Option<BodyExpressionId>> = match self.state.types.binding(call) {
            Some(slots) => slots.to_vec(),
            None => std::iter::once(receiver).chain(arguments).map(Some).collect(),
        };
        let substitution = (!instance.is_empty()).then(|| self.instance_substitution(target, &instance));
        self.event_function_under(scope, call, target, slots, substitution)
    }

    /// The receiver and the arguments of the call `call` of a method: `recv.f(arguments)`, or `Trait::f(recv, arguments)`.
    pub(in crate::elaboration) fn method_operands(&self, call: BodyExpressionId) -> Option<(BodyExpressionId, Vec<BodyExpressionId>)> {
        let values: Vec<BodyExpressionId> = match &self.state.design.expression_node(call).kind {
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } => std::iter::once(*recv).chain(args.iter().map(|arg| arg.value)).collect(),
            BodyExpressionKind::Call { arguments: args, .. } => args.iter().map(|arg| arg.value).collect(),
            _ => return None,
        };
        let (receiver, arguments) = values.split_first()?;
        Some((*receiver, arguments.to_vec()))
    }

    /// The disjuncts of the call `call` of `function` with the argument `slots`: the arguments are evaluated under the generic arguments
    /// of the caller, and the body runs under those of the instance, `substitution`, when there is one. `None` after a diagnostic.
    fn event_function_under(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId, slots: Vec<Option<BodyExpressionId>>, substitution: Option<Substitution>) -> Option<Vec<Disjunct>> {
        let children = self.state.design.declaration_data(function).children.clone();
        let parameters = self.digital().under_instance(substitution.as_ref(), |digital| digital.analog().typed_parameters(&children));
        let mut slots = slots;
        slots.resize(parameters.len(), None);
        let arguments = self.analog().expanded_arguments(scope, call, &parameters, &slots)?;
        self.digital().under_instance(substitution.as_ref(), |digital| digital.functions().event_function_body(scope, call, function, arguments))
    }

    /// The disjuncts of the event `function`'s body for the call `call` with its `arguments`, its parameters bound
    /// for the length of the walk the way an ordinary call binds them (the checker's slot per parameter: a named
    /// argument in its place, a left-out optional one `None`). A recursion unrolls
    /// while its decisions fold and is `E0126` naming the function when it does not (§3 rule 12).
    fn event_function_body(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, function: DeclarationId, arguments: Vec<ExpansionArgument>) -> Option<Vec<Disjunct>> {
        let span = self.state.design.expression_node(call).span;
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(function_data) = &data.kind else { return None };
        let Some(body) = function_data.body.as_ref() else {
            self.internal_error("a call of a function that returns an `Event` and has no body");
            return None;
        };
        if !self.analog().may_expand(scope, function, span) {
            return None;
        }
        let before = Environment::of(scope);
        // the operands held around the call are the caller's: a recursion runs the same expressions again
        scope.values.held.clear();
        scope.values.unrolled.forget_held(|_| true);
        for argument in arguments {
            argument.bind(scope);
        }
        scope.analog.expanding.push(Expansion::begin(function, scope.values.decisions));
        let mut steps = Vec::new();
        self.analog().push_block(scope, &mut steps, &body.statements, SymbolicTarget::Result);
        let disjuncts = crate::stack::Stack::deep(|| self.run_event_steps(scope, steps));
        scope.analog.expanding.pop();
        before.restore(scope);
        disjuncts
    }
}
