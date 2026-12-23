//! The functions a call through a bound runs in one instance (§3.8.7, P4.2): the `impl` the instance's type arguments choose,
//! read under the parameters that `impl` (or the trait's default) has there. The stage inference reads the stage, the effect
//! and the function values of each.

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId};
use crate::types::generics::generics::GenericBound;
use crate::types::{ArgumentMatch, Callee, CheckedType, GenericSignature, GenericValue, Substitution};

use super::environments::EnvironmentId;
use super::inference::StageInference;
use super::StageContract;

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
    /// How many blanket `impl`s deep a bound is followed before it is taken to hold.
    const BOUND_CHAIN: usize = 16;

    /// Whether a blanket `impl` that asks `bound` of its type may apply to `ty`. A trait of the design is implemented by the
    /// `impl`s written for it, so a type with none does not meet it; a trait of `std`, whose bound some types meet by their
    /// shape, and every other bound are taken to hold, which only adds a candidate.
    fn blanket_bound_holds(&self, ty: &CheckedType, bound: &GenericBound, depth: usize) -> bool {
        let GenericBound::Trait { declaration, .. } = bound else { return true };
        if self.design.is_declared_in_std(*declaration) || depth == 0 {
            return true;
        }
        self.types.traits.implements(ty, *declaration, &mut |ty, bound| self.blanket_bound_holds(ty, bound, depth - 1))
    }

    /// The functions the call `expr` through a bound runs in the current environment, each with the environment its body
    /// is read in; `None` for any other call, when the instance does not fix the receiver, or when the trait's function
    /// writes its stage (`#[stage]`), which is the contract of every `impl`.
    pub(super) fn bound_targets(&mut self, expr: BodyExpressionId) -> Option<Vec<(DeclarationId, EnvironmentId)>> {
        let BoundCall { item, receiver, wanted } = self.bound_call(expr)?;
        if StageContract::of(self.design, item).result().is_some() {
            return None;
        }
        let outer = self.environment();
        let receiver = outer.apply(&receiver);
        if receiver.has_param() {
            return None;
        }
        let wanted: Vec<GenericValue> = wanted.iter().map(|value| outer.folded_value(self.design, value)).collect();
        let trait_declaration = self.design.declaration_data(item).parent?;
        let mut entries = self.types.traits.implementations(item, &receiver, &mut |ty, bound| self.blanket_bound_holds(ty, bound, Self::BOUND_CHAIN));
        // several headed `impl`s of one trait (`Resolve<A>`, `Resolve<B>`): the one the bound's arguments name
        if entries.len() > 1 && !wanted.is_empty() {
            let named: Vec<(DeclarationId, DeclarationId)> = entries.iter().copied().filter(|(entry, _)| self.types.impl_header(*entry).is_some_and(|header| header.trait_arguments == wanted)).collect();
            if !named.is_empty() {
                entries = named;
            }
        }
        let targets: Vec<(DeclarationId, EnvironmentId)> = entries
            .into_iter()
            .map(|(entry, function)| {
                let mut bindings = if function == item { self.default_bindings(trait_declaration, entry, &receiver, &wanted) } else { self.implementation_bindings(entry, &receiver) };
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

    /// What the parameters of the `impl` `entry` are when its self type is met by `receiver`.
    fn implementation_bindings(&self, entry: DeclarationId, receiver: &CheckedType) -> Substitution {
        let Some(header) = self.types.impl_header(entry) else { return Substitution::new() };
        let signature = GenericSignature::of(self.design, entry);
        let mut admits = |_: DeclarationId, _: &GenericValue| true;
        let mut matching = ArgumentMatch::new(self.design, signature.parameters().iter().map(|parameter| parameter.declaration), &mut admits);
        matching.learn(&signature, &header.self_type, receiver);
        matching.found().clone()
    }

    /// Binds the parameters `function` declares of its own to what the call `expr` gives them.
    fn bind_method_arguments(&self, expr: BodyExpressionId, function: DeclarationId, outer: &Substitution, bindings: &mut Substitution) {
        let Some(arguments) = self.types.method_arguments(expr) else { return };
        for (parameter, argument) in GenericSignature::of(self.design, function).parameters().iter().zip(arguments) {
            bindings.bind(parameter.declaration, outer.folded_value(self.design, argument));
        }
    }

    /// The environment the body of the function or `impl` a call names is read in: what the check inferred for its type
    /// parameters, each read under the current environment.
    pub(super) fn callee_environment(&mut self, expr: BodyExpressionId) -> EnvironmentId {
        let outer = self.environment();
        let mut bindings = Substitution::new();
        if let Some(instantiation) = self.types.instantiation(expr) {
            for (parameter, argument) in GenericSignature::of(self.design, instantiation.item).parameters().iter().zip(&instantiation.arguments) {
                bindings.bind(parameter.declaration, outer.folded_value(self.design, argument));
            }
        }
        if let Some(Callee::Method(function)) = self.types.callee(expr) {
            self.bind_method_arguments(expr, function, &outer, &mut bindings);
        }
        self.environment_of(bindings)
    }
}
