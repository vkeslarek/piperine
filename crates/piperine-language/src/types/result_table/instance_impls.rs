//! The impls that fit a receiver, as `Types` finds them (`traits/instance_impls.rs`).

use crate::pom::DeclarationId;
use crate::types::{AnyArgument, ArgumentMatch, CheckedType, GenericSignature, GenericValue, Substitution, Types};
use crate::types::traits::instance_impls::*;

impl Types<'_> {
    /// Every `impl` of the trait `trait_declaration` that applies to `receiver` and gives the trait the arguments `wanted` (none
    /// asks nothing of them), by its declaration, with what the comparison bound its parameters to. A derive is one, and gives the trait
    /// its defaults, `PartialEq<Self, bool>` (H.8 rule 2). An `impl` the check read no header for is never one.
    pub(crate) fn fitting_impls(&self, trait_declaration: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Vec<(DeclarationId, Substitution)> {
        InstanceBounds { types: self, open: Vec::new(), judged: Vec::new() }.fitting(trait_declaration, receiver, wanted)
    }

    /// What the `impl` `entry` binds its parameters to when its self type fits `receiver` and it gives its trait the arguments
    /// `wanted`: those its self type fixes bound first, each admitting what its bounds admit. `None` when it does not fit, or the
    /// check read no header for it.
    pub(crate) fn impl_fits(&self, entry: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Option<Substitution> {
        InstanceBounds { types: self, open: Vec::new(), judged: Vec::new() }.header_fits(entry, receiver, wanted)
    }

    /// What the parameters of the `impl` `entry`, written for `self_type`, are bound to when `receiver` fits that type (§3.7.6);
    /// `None` when it does not fit.
    pub(crate) fn self_type_fits(&self, entry: DeclarationId, self_type: &CheckedType, receiver: &CheckedType) -> Option<Substitution> {
        let signature = GenericSignature::of(self.design, entry);
        let mut context = AnyArgument::over(self);
        let mut matching = ArgumentMatch::new(signature.parameters().iter().map(|parameter| parameter.declaration), &mut context);
        matching.header(&signature, (self_type, receiver), &[], &[]).fits().then(|| matching.found().clone())
    }

    /// What the `impl` `entry` binds its parameters to when its self type is met by `receiver`: those its self type fixes.
    /// Empty for anything with no header (a derive).
    pub(crate) fn self_type_bindings(&self, entry: DeclarationId, receiver: &CheckedType) -> Substitution {
        let Some(header) = self.impl_header(entry) else { return Substitution::new() };
        let signature = GenericSignature::of(self.design, entry);
        let mut context = AnyArgument::over(self);
        let mut matching = ArgumentMatch::new(signature.parameters().iter().map(|parameter| parameter.declaration), &mut context);
        matching.learn(&signature, &header.self_type, receiver);
        matching.found().clone()
    }

    /// The arguments a use of the trait `trait_declaration` that writes none gives it on `receiver`: its defaults, `Self` the type.
    pub(in crate::types) fn default_trait_arguments(&self, trait_declaration: DeclarationId, receiver: &CheckedType) -> Vec<GenericValue> {
        let mut own = Substitution::new();
        own.bind(trait_declaration, GenericValue::Type(receiver.clone()));
        self.impl_header(trait_declaration).map_or_else(Vec::new, |header| header.trait_arguments.iter().map(|value| own.folded_value(self, value)).collect())
    }
}
