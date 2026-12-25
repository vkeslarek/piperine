//! The functions a call through a bound runs in one instance (§3.8.7, P4.2): the `impl` the instance's type arguments choose,
//! read under the parameters that `impl` (or the trait's default) has there. The stage inference reads the stage, the effect
//! and the function values of each.

use crate::evaluation::EvaluationLimits;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId};
use crate::types::{Callee, CheckedType, GenericSignature, GenericValue, Substitution};

use super::super::environments::EnvironmentId;
use super::StageInference;
use super::super::StageContract;

/// A call through a bound as written: the trait's item, the type it is made on and the arguments it gives the trait.
struct BoundCall {
    /// The trait's function or constant.
    item: DeclarationId,
    /// The receiver's type, before the instance's bindings.
    receiver: CheckedType,
    /// The trait's arguments, before the instance's bindings; empty when the call writes none.
    wanted: Vec<GenericValue>,
}

impl StageInference<'_, '_> {
    /// The functions the call `expr` through a bound runs in the current environment, each with the environment its body
    /// is read in; `None` for any other call, when the instance does not fix the receiver, or when the trait's function
    /// writes its stage (`#[stage]`), which is the contract of every `impl`.
    pub(in crate::types::stage) fn bound_targets(&mut self, expr: BodyExpressionId) -> Option<Vec<(DeclarationId, EnvironmentId)>> {
        let BoundCall { item, receiver, wanted } = self.bound_call(expr)?;
        if StageContract::of(self.design, item).result().is_some() {
            return None;
        }
        let outer = self.environment();
        let receiver = outer.apply(&receiver);
        if receiver.has_param() {
            return None;
        }
        let wanted: Vec<GenericValue> = wanted.iter().map(|value| outer.folded_value(self.types, value)).collect();
        let trait_declaration = self.design.declaration_data(item).parent?;
        // of several `impl`s of one trait (`Resolve<A>`, `Resolve<B>`) the call runs the one that gives the trait the bound's arguments;
        // where the instance leaves an argument open, it may run any
        let settled = !wanted.iter().any(GenericValue::has_param);
        let named = if settled { self.types.fitting_impls(trait_declaration, &receiver, &wanted) } else { Vec::new() };
        let chosen = if named.is_empty() { self.types.fitting_impls(trait_declaration, &receiver, &[]) } else { named };
        let targets: Vec<(DeclarationId, EnvironmentId)> = chosen
            .into_iter()
            .filter_map(|(entry, implemented)| Some((entry, self.types.traits.item_of_impl(entry, item)?, implemented)))
            .map(|(entry, function, implemented)| {
                let mut bindings = if function == item { self.default_bindings(trait_declaration, entry, &receiver, &wanted) } else { implemented };
                self.bind_method_arguments(expr, function, &outer, &mut bindings);
                (function, self.environment_of(bindings))
            })
            .collect();
        (!targets.is_empty()).then_some(targets)
    }

    /// The bound call `expr` is, if it is one: a method or operator through a bound, or a path to a trait's item.
    fn bound_call(&self, expr: BodyExpressionId) -> Option<BoundCall> {
        let kind = &self.design.expression_node(expr).kind;
        if let Some(Callee::Bound { item }) = self.types.callee(expr) {
            let receiver = match kind {
                BodyExpressionKind::MethodCall { receiver, .. } => *receiver,
                BodyExpressionKind::Binary { left, .. } => *left,
                BodyExpressionKind::Unary { expression, .. } => *expression,
                BodyExpressionKind::Call { arguments, .. } => arguments.first()?.value,
                _ => return None,
            };
            return Some(BoundCall { item, receiver: self.types.value_type(receiver)?.clone(), wanted: self.types.bound_arguments(expr).to_vec() });
        }
        let BodyExpressionKind::Call { callee, .. } = kind else { return None };
        let read = self.types.associated_read(*callee)?;
        Some(BoundCall { item: read.item, receiver: read.receiver.clone(), wanted: read.arguments.values.clone() })
    }

    /// What the default body of a trait's function reads the parameters as: `Self` the receiver, the trait's own parameters
    /// the arguments of the `impl` `entry`, else those the bound writes.
    fn default_bindings(&self, trait_declaration: DeclarationId, entry: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Substitution {
        let arguments = self.types.impl_header(entry).map_or_else(|| wanted.to_vec(), |header| header.trait_arguments.clone());
        let mut bindings = Substitution::new();
        for (parameter, argument) in GenericSignature::of(self.design, trait_declaration).parameters().iter().zip(arguments) {
            bindings.bind(parameter.declaration, argument);
        }
        bindings.bind(trait_declaration, GenericValue::Type(receiver.clone()));
        bindings
    }

    /// Binds the parameters `function` declares of its own to what the call `expr` gives them.
    fn bind_method_arguments(&self, expr: BodyExpressionId, function: DeclarationId, outer: &Substitution, bindings: &mut Substitution) {
        let Some(arguments) = self.types.method_arguments(expr) else { return };
        for (parameter, argument) in GenericSignature::of(self.design, function).parameters().iter().zip(arguments) {
            self.bind_given(parameter.declaration, argument, outer, bindings);
        }
    }

    /// Binds `parameter` to what a call gives it, `argument` read under `outer`. One that makes a type of more parts than a type may have
    /// (Appendix C.2) is never built: the parameter is left out, as one given no concrete type is, and the elaborator refuses the
    /// instance (`E0106`). So a chain of calls whose type grows at each one ends here.
    fn bind_given(&self, parameter: DeclarationId, argument: &GenericValue, outer: &Substitution, bindings: &mut Substitution) {
        if !self.types.argument_has_more_parts_than(EvaluationLimits::default().type_parts, argument, outer) {
            bindings.bind(parameter, outer.folded_value(self.types, argument));
        }
    }

    /// The environment the body of the function or `impl` a call names is read in: what the check inferred for its type
    /// parameters, each read under the current environment.
    pub(in crate::types::stage) fn callee_environment(&mut self, expr: BodyExpressionId) -> EnvironmentId {
        let outer = self.environment();
        let mut bindings = Substitution::new();
        if let Some(instantiation) = self.types.instantiation(expr) {
            for (parameter, argument) in GenericSignature::of(self.design, instantiation.item).parameters().iter().zip(&instantiation.arguments) {
                self.bind_given(parameter.declaration, argument, &outer, &mut bindings);
            }
        }
        if let Some(Callee::Method(function) | Callee::Function(function)) = self.types.callee(expr) {
            self.bind_method_arguments(expr, function, &outer, &mut bindings);
        }
        self.environment_of(bindings)
    }
}
