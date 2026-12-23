//! The state of generic items: the item being typed and the substitutions in force.

use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, DeclarationId};

use crate::types::{ConstTerm, Substitution};

/// What typing generic items (§3.8) is under: the generic item being checked and the substitutions in force.
#[derive(Default)]
pub(in crate::types) struct GenericsTables {
    /// The derives being judged at an instance (a generic struct or enum with the library trait), outermost first: a part that
    /// reaches one again holds by the derive being judged, so a type that holds itself through an `Option` ends.
    pub(in crate::types) derives_judged: Vec<(DeclarationId, crate::pom::LanguageItem)>,
    /// The generic function whose definition is being checked or whose signature is being typed:
    /// what a definition defers is recorded under it.
    pub(super) generic_item: Option<DeclarationId>,
    /// The module whose definition is being checked: a length over its params is recorded under it (`Types::body_obligations`).
    module: Option<DeclarationId>,
    /// The value a placement or a template gives to a param or a port, while it is checked: a length over the params of the module
    /// that takes it is recorded under the value (`Types::given_obligations`).
    given: Option<GivenValue>,
    /// The arguments of the generic module whose placement is being connected: the ports are typed under it.
    pub(super) placement_substitution: Option<Substitution>,
    /// The arguments a bound writes for its trait, set for the call through it being typed (`bounds.rs`).
    pub(super) bound_substitution: Option<Substitution>,
    /// The expression that stands for each length written over const parameters, by its tokens (`length_identity.rs`).
    pub(super) canonical_lengths: BTreeMap<String, BodyExpressionId>,
    /// What the const params of the generic module being placed stand for in the definition being checked, while a value given to
    /// one of its params is checked (`Tri::<M> { c: .. }`): a length written in that module over its own params is judged under
    /// them at each instantiation of the definition (`Obligation::SameLength`).
    pub(in crate::types) length_under: Vec<(DeclarationId, ConstTerm)>,
}

/// A value given to a param or a port of a module.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) struct GivenValue {
    /// The value, as the placement or the template writes it.
    pub(in crate::types) value: BodyExpressionId,
    /// The module that declares the param or the port.
    pub(in crate::types) module: DeclarationId,
}

impl GenericsTables {
    /// The module whose definition is being checked.
    pub(super) fn module(&self) -> Option<DeclarationId> {
        self.module
    }

    /// Set the module whose definition is being checked, and give the one it replaces.
    pub(in crate::types) fn replace_module(&mut self, module: Option<DeclarationId>) -> Option<DeclarationId> {
        std::mem::replace(&mut self.module, module)
    }

    /// The value given to a param or a port that is being checked.
    pub(super) fn given(&self) -> Option<GivenValue> {
        self.given
    }

    /// Set the value given to a param or a port that is being checked, and give the one it replaces.
    pub(in crate::types) fn replace_given(&mut self, given: Option<GivenValue>) -> Option<GivenValue> {
        std::mem::replace(&mut self.given, given)
    }

    /// The generic item being checked.
    pub(in crate::types) fn generic_item(&self) -> Option<DeclarationId> {
        self.generic_item
    }

    /// The generic item `decl` is checked as: itself when it has a list, or sits in an `impl` or a trait that has one, whose
    /// params a method's signature and body write lengths over as its own (§1.2.3). `None` for an item with no generics around it.
    pub(in crate::types) fn scope_of(design: &crate::pom::Design, decl: DeclarationId) -> Option<DeclarationId> {
        let generic = |item: DeclarationId| design.declaration_data(item).generics_span.is_some();
        let enclosing = design.declaration_data(decl).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, crate::pom::DeclarationKind::Impl(_) | crate::pom::DeclarationKind::Trait(_)));
        (generic(decl) || enclosing.is_some_and(generic)).then_some(decl)
    }

    /// Set the generic item being checked, and give the one it replaces.
    pub(in crate::types) fn replace_generic_item(&mut self, item: Option<DeclarationId>) -> Option<DeclarationId> {
        std::mem::replace(&mut self.generic_item, item)
    }

    /// Set the arguments of the generic module whose placement is being connected, and give the ones it replaces.
    pub(in crate::types) fn replace_placement_substitution(&mut self, substitution: Option<Substitution>) -> Option<Substitution> {
        std::mem::replace(&mut self.placement_substitution, substitution)
    }

    /// Set what the const params of the callee being met stand for (`length_under`), and give the terms it replaces: a call, a method
    /// call and a placement meet a callee's lengths under the arguments they give it, and put the old terms back after.
    pub(in crate::types) fn replace_length_under(&mut self, terms: Vec<(DeclarationId, ConstTerm)>) -> Vec<(DeclarationId, ConstTerm)> {
        std::mem::replace(&mut self.length_under, terms)
    }

    /// Take the arguments a bound writes for its trait, once.
    pub(in crate::types) fn take_bound_substitution(&mut self) -> Option<Substitution> {
        self.bound_substitution.take()
    }
}
