//! The declaration rules of `impl` blocks (part I §3.1, §3.7), checked on every `impl` the check sees (the whole-model
//! check sees them all): an inherent `impl` is in the crate of its type, two `impl`s of one trait for one type are `E0187`,
//! a trait `impl` is in the crate of the trait or of the type, and a module type takes `impl`s whose functions read what
//! their call site admits (§3.1.4: judged at the call, by the judge of its position). An `impl` holds any item its trait or its type allows, and a trait is a capability of a nature, a
//! bundle or a value type alike (§3.1.9).

use crate::pom::{Declaration, DeclarationId, DeclarationKind, LanguageItem, Reflect, PomResolution};

use super::TraitTyping;
use crate::types::generics::bounds::BoundCheck;
use crate::types::CheckedType;

impl TraitTyping<'_, '_> {
    /// Holds the `impl` `decl` to the rules of §3.1 and §3.7.
    pub(in crate::types) fn coherence(&mut self, decl: DeclarationId) {
        let DeclarationKind::Impl(data) = &self.state.design.declaration_data(decl).kind else { return };
        let inherent = data.trait_.is_none();
        if self.state.design.declaration_data(decl).generics_span.is_some() {
            self.generics().generic_names_are_distinct(decl);
        }
        if inherent {
            self.inherent_crate_rule(decl);
            self.inherent_overlap_rule(decl);
        } else {
            self.intrinsic_impl_rule(decl);
            BoundCheck::new(self).record_impl_header(decl);
            self.trait_impl_rules(decl);
            self.overlap_rule(decl);
        }
    }

    /// §3.7.6: for one trait and one type at most one `impl` applies, used or not. Two `impl`s of a
    /// trait that have a type in common, and write the trait with the same arguments, are `E0187`
    /// at the later one, naming the trait and the type. A derive is an `impl` of its trait for the type (H.8 rule 6), so a written
    /// one beside it is refused in whichever order they are written.
    fn overlap_rule(&mut self, decl: DeclarationId) {
        let table = std::rc::Rc::clone(&self.state.traits);
        let Some(position) = table.impls().iter().position(|entry| entry.declaration == decl) else { return };
        let current = table.impls()[position].clone();
        let Some(trait_declaration) = current.trait_declaration else { return };
        let (file, span) = (self.state.design.declaration_data(decl).file, self.state.design.declaration_data(decl).span);
        for earlier in table.impls()[..position].iter().chain(table.impls().iter().filter(|entry| entry.derived)) {
            if earlier.trait_declaration != current.trait_declaration || !table.overlap(earlier, &current, &mut BoundCheck::new(self)) {
                continue;
            }
            // the arguments are compared by the one comparison, types and constants by position, the defaults filled with `Self`
            // the type the `impl` is written for, and the parameters of both `impl`s free (§3.7.6, §3.8.10): `impl A<2, u8>` and
            // `impl A<3, u8>` of one type are two instances of `A`, `impl<T> A<T>` and `impl A<u8>` overlap; for a trait of `std`
            // the one argument that tells two `impl`s apart is the `Rhs` (H.10 rule 2), or the source of a `From`
            let first_only = self.state.design.is_declared_in_std(trait_declaration);
            if !BoundCheck::new(self).impl_arguments_overlap((earlier.declaration, decl), trait_declaration, first_only) {
                continue;
            }
            let name = current.trait_declaration.and_then(|tr| self.state.design.declaration_data(tr).name.as_ref()).map(|n| n.text.clone()).unwrap_or_default();
            let target = match &current.target {
                crate::types::ImplTarget::Declared(decl) => self.state.design.declaration_data(*decl).name.as_ref().map_or_else(String::new, |n| n.text.clone()),
                crate::types::ImplTarget::Primitive(ty) => ty.name(self.state.design),
                _ => "a type its bound admits".to_string(),
            };
            let (which, label) = if earlier.derived { (format!("its `#[derive({name})]` is one, and "), "an impl beside a derive of the same trait") } else { (String::new(), "an impl that overlaps an earlier one") };
            self.coded(file, "E0187", span, format!("two `impl`s of `{name}` apply to `{target}`: {which}at most one may (§3.7.6)"), label);
            return;
        }
    }

    /// The rules of `impl Tr for T` (§3.7.3, §3.7.4, §3.7.7, §3.7.11), each `E0187` naming the trait and
    /// the type: the `impl` is in the crate of the trait or of the type, every supertrait is
    /// implemented, every item of the trait without a default is defined and none the trait lacks is,
    /// each with the trait's signature under `Self = T` and the trait's arguments, and no item is `pub`.
    /// The crate and `pub` rules hold for every trait. `Repr` has its signatures from §2 (`repr_impl_rules`), and `Resolve`
    /// has its shape, its items and its supertrait `Discrete` from §4 rule 8, each `E0203` (`ResolveImpls::check`).
    fn trait_impl_rules(&mut self, decl: DeclarationId) {
        let DeclarationKind::Impl(data) = self.state.design.declaration_data(decl).kind.clone() else { return };
        let Some(path) = data.trait_ else { return };
        let language_trait = self.state.traits.impls().iter().find(|entry| entry.declaration == decl).and_then(|entry| entry.language_trait);
        let Some(PomResolution::Declaration(trait_decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return };
        let (file, span) = (self.state.design.declaration_data(decl).file, self.state.design.declaration_data(decl).span);
        // a value type, a nature, a bundle or a module type (§3.1.9)
        let Some(self_ty) = self.expressions().lower_reference_type(data.self_value_type) else { return };
        let trait_name = self.state.design.declaration_data(trait_decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let head = format!("`impl {trait_name} for {}`", self_ty.source_name(self.state.design));
        self.impl_crate_rule(decl, trait_decl, data.self_value_type, &head, file, span);
        let impl_items = self.state.design.declaration_data(decl).children.clone();
        let items = |owner: &[DeclarationId], this: &Self| -> Vec<(String, DeclarationId)> {
            owner.iter().filter(|child| matches!(this.state.design.declaration_data(**child).kind, DeclarationKind::Fn(_) | DeclarationKind::Const(_))).filter_map(|child| Some((this.state.design.declaration_data(*child).name.as_ref()?.text.clone(), *child))).collect()
        };
        let defined = items(&impl_items, self);
        for (name, item) in &defined {
            let data = self.state.design.declaration_data(*item);
            if data.public {
                self.coded(data.file, "E0187", data.span, format!("{head}: the item `{name}` is written `pub`, and an item of a trait impl has the visibility of the trait (§3.7.11)"), "`pub` in a trait impl");
            }
        }
        if language_trait == Some(LanguageItem::Resolve) {
            crate::types::analog::nature::ResolveImpls::new(self).check(decl);
            return;
        }
        self.supertrait_rule(trait_decl, &self_ty, &head, file, span);
        let hand_written_repr = language_trait == Some(LanguageItem::Repr);
        let substitution = if hand_written_repr { None } else { self.trait_substitution(trait_decl, path, &self_ty, file, span) };
        let trait_items = self.state.design.declaration_data(trait_decl).children.clone();
        let declared = items(&trait_items, self);
        for (name, item) in &declared {
            if !defined.iter().any(|(own, _)| own == name) && !self.state.traits.has_default(*item) {
                self.coded(file, "E0187", span, format!("{head} leaves out `{name}`, which the trait has no default for (§3.7.4)"), "an item the trait requires");
            }
        }
        for (name, item) in &defined {
            let (item_file, item_span) = (self.state.design.declaration_data(*item).file, self.state.design.declaration_data(*item).span);
            match declared.iter().find(|(declared, _)| declared == name) {
                None => self.coded(item_file, "E0187", item_span, format!("{head} defines `{name}`, which the trait does not have (§3.7.4)"), "an item the trait lacks"),
                Some((_, required)) => self.signature_rule(*required, *item, substitution.as_ref(), &head, name),
            }
        }
        if hand_written_repr {
            self.repr_impl_rules(decl, &self_ty, &head);
        }
    }

    /// §3.7.7: the `impl` is in the crate that declares the trait or in the crate that declares the type.
    fn impl_crate_rule(&mut self, decl: DeclarationId, trait_decl: DeclarationId, self_ty: crate::pom::BodyTypeId, head: &str, file: crate::pom::FileId, span: crate::msl::Span) {
        let krate = |item: DeclarationId| Declaration::new(self.state.design, item).owning_crate().id();
        let type_crate = match self.state.design.type_resolution(self_ty) {
            PomResolution::Declaration(target) if matches!(self.state.design.declaration_data(target).kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_) | DeclarationKind::Nature(_) | DeclarationKind::Module(_)) => Some(krate(target)),
            _ => None,
        };
        if krate(decl) != krate(trait_decl) && type_crate != Some(krate(decl)) {
            self.coded(file, "E0187", span, format!("{head} is written in a crate that declares neither the trait nor the type (§3.7.7)"), "an impl in a foreign crate");
        }
    }

    /// §3.7.3: the type implements every supertrait of the trait.
    fn supertrait_rule(&mut self, trait_decl: DeclarationId, self_ty: &crate::types::CheckedType, head: &str, file: crate::pom::FileId, span: crate::msl::Span) {
        let table = std::rc::Rc::clone(&self.state.traits);
        for supertrait in table.supertraits(trait_decl) {
            // a type parameter has what its bounds name, whatever arguments they write
            let given_by_a_bound = matches!(self_ty, crate::types::CheckedType::Param(param) if BoundCheck::new(self).is_named_by_a_bound(*param, supertrait));
            // `Nature` the engine implements for each nature (§4): the bound it gives says which types have it
            let given_by_the_engine = self.state.design.language_items().item(supertrait) == Some(crate::pom::LanguageItem::NatureBound) && BoundCheck::new(self).satisfies(self_ty, &crate::types::generics::generics::GenericBound::Nature);
            if !given_by_a_bound && !given_by_the_engine && !table.implements(self_ty, supertrait, &mut BoundCheck::new(self)) {
                let name = self.state.design.declaration_data(supertrait).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                self.checker.coded(file, "E0187", span, format!("{head}: `{}` does not implement the supertrait `{name}` (§3.7.3)", self_ty.source_name(self.checker.state.design)), "a supertrait that is not implemented");
            }
        }
    }

    /// What the trait's own types stand for in an `impl`: `Self` is the type and each generic parameter
    /// of the trait the argument the `impl` writes (`impl Resolve<Driven> for Wire`) or its default.
    fn trait_substitution(&mut self, trait_decl: DeclarationId, path: crate::pom::PathId, self_ty: &crate::types::CheckedType, file: crate::pom::FileId, span: crate::msl::Span) -> Option<crate::types::Substitution> {
        let signature = crate::types::GenericSignature::of(self.state.design, trait_decl);
        let nodes = match self.state.design.path_node(path).segments.last().and_then(|segment| segment.arguments.clone()) {
            Some(crate::pom::GenericArgumentsNode::Angle { arguments: args, .. }) => args,
            _ => Vec::new(),
        };
        let mut substitution = crate::types::Substitution::new();
        substitution.bind(trait_decl, crate::types::GenericValue::Type(self_ty.clone()));
        if !self.generics().generic_argument_count(trait_decl, nodes.len(), file, span) {
            return None;
        }
        for (index, parameter) in signature.parameters().iter().enumerate() {
            let value = match nodes.get(index) {
                Some(node) => self.generics().generic_argument(parameter, node, file)?,
                None => self.generics().default_argument(parameter, &substitution, file)?,
            };
            substitution.bind(parameter.declaration, value);
        }
        Some(substitution)
    }

    /// §3.7.4: the `impl`'s item has the signature the trait gives it under `Self = T`.
    fn signature_rule(&mut self, required: DeclarationId, defined: DeclarationId, substitution: Option<&crate::types::Substitution>, head: &str, name: &str) {
        let (file, span) = (self.state.design.declaration_data(defined).file, self.state.design.declaration_data(defined).span);
        let Some(substitution) = substitution else { return };
        let (wanted, found) = match (&self.state.design.declaration_data(required).kind, &self.state.design.declaration_data(defined).kind) {
            (DeclarationKind::Fn(_), DeclarationKind::Fn(_)) => {
                let (Some((wanted_params, wanted_ret)), Some((found_params, found_ret))) = (self.expressions().declared_signature(required), self.expressions().declared_signature(defined)) else { return };
                let substitution = &self.method_generics(required, defined, substitution);
                let wanted_params: Vec<CheckedType> = wanted_params.iter().map(|ty| self.generics().substitute(substitution, ty)).collect();
                let wanted_ret = self.generics().substitute(substitution, &wanted_ret);
                // `Self` of an `impl` for `N: Discrete<T>` and an `N` it writes are one carrier
                let wanted_params: Vec<CheckedType> = wanted_params.into_iter().enumerate().map(|(index, wanted)| self.as_the_carrier(wanted, found_params.get(index))).collect();
                let wanted_ret = self.as_the_carrier(wanted_ret, Some(&found_ret));
                let function = |params: Vec<CheckedType>, ret: CheckedType| CheckedType::Fn(params, Box::new(ret), crate::types::Capture::nothing());
                (function(wanted_params, wanted_ret), function(found_params, found_ret))
            }
            (DeclarationKind::Const(wanted), DeclarationKind::Const(found)) => {
                let (wanted, found) = (wanted.value_type, found.value_type);
                let (Some(wanted), Some(found)) = (self.expressions().lower_type(wanted), self.expressions().lower_type(found)) else { return };
                (self.generics().substitute(substitution, &wanted), found)
            }
            _ => {
                self.coded(file, "E0187", span, format!("{head}: `{name}` is not the kind of item the trait declares (§3.7.4)"), "a function for a constant or the reverse");
                return;
            }
        };
        if !found.fits(&wanted) {
            self.checker.coded(file, "E0187", span, format!("{head}: `{name}` has the type `{}`, the trait gives it `{}` (§3.7.4)", found.name(self.checker.state.design), wanted.name(self.checker.state.design)), "a signature the trait does not give");
        }
    }

    /// `wanted`, read as the carrier its bounds make it when it is a nature parameter and `found` is written as that carrier.
    fn as_the_carrier(&mut self, wanted: CheckedType, found: Option<&CheckedType>) -> CheckedType {
        match (wanted.innermost(), found.map(CheckedType::innermost)) {
            (CheckedType::Param(parameter), Some(CheckedType::Carrier { nature, .. })) if parameter == nature => self.carriers().carrier_of_parameter(wanted.clone()).unwrap_or(wanted),
            _ => wanted,
        }
    }

    /// `substitution` with each generic parameter of the trait's method `required` standing for the parameter of the `impl`'s
    /// method `defined` at its position: the two are declared apart, so `[f64; K]` of the trait names another `K` than the
    /// `impl`'s until the trait's is replaced by the `impl`'s (§3.7.4, §3.8).
    fn method_generics(&self, required: DeclarationId, defined: DeclarationId, substitution: &crate::types::Substitution) -> crate::types::Substitution {
        let mut joined = substitution.clone();
        let (wanted, found) = (crate::types::GenericSignature::of(self.state.design, required), crate::types::GenericSignature::of(self.state.design, defined));
        for (wanted, found) in wanted.parameters().iter().zip(found.parameters()) {
            let value = match wanted.kind {
                crate::types::ParameterKind::Const(_) => crate::types::GenericValue::Const(crate::types::ConstTerm::Param(found.declaration)),
                crate::types::ParameterKind::Type | crate::types::ParameterKind::Nature => crate::types::GenericValue::Type(CheckedType::Param(found.declaration)),
            };
            joined.bind(wanted.declaration, value);
        }
        joined
    }
}
