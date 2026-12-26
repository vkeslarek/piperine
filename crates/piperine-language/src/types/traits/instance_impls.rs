//! The `impl` a receiver chooses in one instance (§3.7.6, §3.7.8, P4.2): the headers and the bounds the check read, compared with a
//! type that has no parameter left. The constant evaluator, the elaborator and the stage inference ask here, once each; the checker,
//! whose types may still be open, compares by the same [`ArgumentMatch`] (`bounds.rs`).

use crate::pom::{DeclarationId, DeclarationKind, LanguageItem};
use crate::types::{AnyArgument, ArgumentMatch, BoundOracle, CheckedType, GenericBound, GenericSignature, GenericValue, ImplEntry, MatchContext, Substitution, Types};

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
    fn default_trait_arguments(&self, trait_declaration: DeclarationId, receiver: &CheckedType) -> Vec<GenericValue> {
        let mut own = Substitution::new();
        own.bind(trait_declaration, GenericValue::Type(receiver.clone()));
        self.impl_header(trait_declaration).map_or_else(Vec::new, |header| header.trait_arguments.iter().map(|value| own.folded_value(self, value)).collect())
    }
}

/// The bounds of one choice among `impl`s: whether a type of the instance meets what an `impl` asks. The check judged every bound that
/// names no trait before the instance exists.
struct InstanceBounds<'t, 'd> {
    /// What the check read.
    types: &'t Types<'d>,
    /// The parameters of the item the bound being judged is written in, which match any argument.
    open: Vec<DeclarationId>,
    /// The types whose derive of a trait is being judged: a part that reaches one again holds by it.
    judged: Vec<(CheckedType, DeclarationId)>,
}

impl InstanceBounds<'_, '_> {
    /// The `impl`s of [`Types::fitting_impls`], under the bounds being judged.
    fn fitting(&mut self, trait_declaration: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Vec<(DeclarationId, Substitution)> {
        let table = std::rc::Rc::clone(&self.types.traits);
        let entries: Vec<&ImplEntry> = table.implementing(receiver, trait_declaration, self);
        entries.into_iter().filter_map(|entry| {
            let found = if entry.derived { self.derive_fits(trait_declaration, receiver, wanted) } else { self.header_fits(entry.declaration, receiver, wanted) };
            found.map(|found| (entry.declaration, found))
        }).collect()
    }

    /// Whether the arguments a derive gives its trait on `receiver` are the ones `wanted`; it has no parameter to bind.
    fn derive_fits(&self, trait_declaration: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Option<Substitution> {
        let mut context = AnyArgument::over(self.types);
        let mut matching = ArgumentMatch::new(self.open.iter().copied(), &mut context);
        matching.arguments(&self.types.default_trait_arguments(trait_declaration, receiver), wanted);
        matching.verdict().fits().then(Substitution::new)
    }

    /// The comparison of [`Types::impl_fits`], under the bounds being judged.
    fn header_fits(&mut self, entry: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Option<Substitution> {
        let types = self.types;
        let header = types.impl_header(entry)?;
        let signature = GenericSignature::of(types.design, entry);
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).chain(self.open.iter().copied()).collect();
        let mut context = InstanceMatch { bounds: self, signature: &signature };
        let mut matching = ArgumentMatch::new(free, &mut context);
        // a constant still pending never chooses an `impl`
        matching.header(&signature, (&header.self_type, receiver), &header.trait_arguments, wanted).fits().then(|| matching.found().clone())
    }

    /// The types of the parts of `ty`: the items of a tuple, the element of an array, the fields of a struct and of the variants of
    /// an enum, read at its arguments.
    fn parts(&self, ty: &CheckedType) -> Vec<CheckedType> {
        let design = self.types.design;
        let fields = |owner, nominal| self.types.instance_fields(owner, nominal).into_iter().map(|field| field.value_type);
        match ty {
            CheckedType::Array(element, _) => vec![(**element).clone()],
            CheckedType::Tuple(items) => items.clone(),
            CheckedType::Struct(nominal) => fields(nominal.declaration, nominal).collect(),
            CheckedType::Enum(nominal) => {
                let variants = design.declaration_data(nominal.declaration).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::Variant(_)));
                variants.flat_map(|variant| fields(*variant, nominal)).collect()
            }
            _ => Vec::new(),
        }
    }
}

impl BoundOracle for InstanceBounds<'_, '_> {
    /// Whether an `impl` gives `ty` the trait `bound` names with the arguments it writes, or its defaults where it writes none
    /// (`T: P<u8>` is not met by `impl P<u16> for X`); a parameter of the item the bound is written in matches any argument.
    fn satisfies(&mut self, ty: &CheckedType, bound: &GenericBound) -> bool {
        let GenericBound::Trait { declaration, .. } = bound else { return true };
        // the engine gives these by the shape of the type, which the check judged
        if matches!(self.types.design.language_items().item(*declaration), Some(LanguageItem::RecordValue | LanguageItem::RecordFields | LanguageItem::EnumWithoutFields | LanguageItem::TableRow)) {
            return true;
        }
        let (wanted, open) = match self.types.bound_values(bound) {
            Some(written) => (written.values.clone(), written.parameters.clone()),
            None => (self.types.default_trait_arguments(*declaration, ty), Vec::new()),
        };
        let outer = std::mem::replace(&mut self.open, open);
        let holds = !self.fitting(*declaration, ty, &wanted).is_empty();
        self.open = outer;
        holds
    }

    /// Whether every part of `ty` has the trait as a bound that writes it alone asks.
    fn every_part_has(&mut self, ty: &CheckedType, trait_declaration: DeclarationId) -> bool {
        let judged = (ty.clone(), trait_declaration);
        if self.judged.contains(&judged) {
            return true;
        }
        self.judged.push(judged);
        let bound = GenericBound::Trait { declaration: trait_declaration, arguments: Vec::new() };
        let holds = self.parts(ty).iter().all(|part| self.satisfies(part, &bound));
        self.judged.pop();
        holds
    }
}

/// The comparison of the header of an `impl` with what an instance gives: a parameter of the `impl` admits what its bounds accept.
struct InstanceMatch<'m, 't, 'd> {
    /// The bounds of the choice.
    bounds: &'m mut InstanceBounds<'t, 'd>,
    /// The parameters of the `impl`.
    signature: &'m GenericSignature,
}

impl MatchContext for InstanceMatch<'_, '_, '_> {
    /// The types the check read.
    fn types(&self) -> &Types<'_> {
        self.bounds.types
    }

    /// Whether every bound of `parameter` holds for a type; a constant is always admitted.
    fn admits(&mut self, parameter: DeclarationId, argument: &GenericValue) -> bool {
        let GenericValue::Type(ty) = argument else { return true };
        self.signature.parameters().iter().filter(|own| own.declaration == parameter).flat_map(|own| own.bounds.iter()).all(|bound| self.bounds.satisfies(ty, bound))
    }
}
