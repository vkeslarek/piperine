//! The `impl Resolve<X, V> for N` of a discrete nature (§4 rule 8): the one
//! declaration that makes a nature resolved. `E0203` holds each `impl` to its shape, once, at the
//! `impl` (generics Q1 (c)); a drive of the nature picks the `impl` whose `X` it is (`E0180`,
//! `E0181`, §5.2.15).

use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyTypeId, DeclarationId, DeclarationKind, BodyExpressionId, FileId, GenericArgumentNode, GenericParamData, LanguageItem, NatureKind, PomResolution};

use crate::types::check::Checker;
use super::AnalogTyping;
use crate::types::generics::generics::{GenericSignature, ParameterKind};
use crate::types::generics::inference::Inference;
use crate::types::{ConstTerm, GenericValue, ImplEntry, ImplTable, ImplTarget, Length, Substitution, CheckedType};

/// One `impl Resolve<X, V> for N` of a nature: the type of one drive and the type of the value
/// the drives combine into.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolveImpl {
    /// The `impl` declaration.
    pub implementation: DeclarationId,
    /// The type `X` of one drive.
    pub driven: CheckedType,
    /// The type `V` of the combined value, the nature's `value`.
    pub value: CheckedType,
    /// The arguments of the generic parameters of the `impl` (`impl<T: Repr> Resolve<T> for Wire<T>`), in order: each its own
    /// parameter as the `impl` is written, what the carrier gives it once [`ResolveImpl::at`] has instantiated it.
    pub arguments: Vec<GenericValue>,
}

impl ResolveImpl {
    /// This `impl` for a carrier that holds a `carried`: its parameters are what its `V` meeting `carried` gives them (§4
    /// rule 8, the `impl` is chosen with the nature's arguments). `None` when it is written for other arguments of the nature.
    /// The bound of a nature parameter is its own `impl` and is given whole.
    pub fn at(&self, impls: &ImplTable<'_>, carried: &CheckedType) -> Option<ResolveImpl> {
        let design = impls.design();
        if !matches!(design.declaration_data(self.implementation).kind, DeclarationKind::Impl(_)) {
            return Some(self.clone());
        }
        if !impls.carries(self.implementation, carried) {
            return None;
        }
        let signature = GenericSignature::of(design, self.implementation);
        let mut inference = Inference::new(&signature);
        inference.unify(&self.value, carried);
        let given = inference.found();
        let arguments = signature.parameters().iter().map(|parameter| given.get(parameter.declaration).cloned()).collect::<Option<Vec<_>>>()?;
        Some(ResolveImpl { implementation: self.implementation, driven: given.apply(&self.driven), value: given.apply(&self.value), arguments })
    }
}

/// The `impl Resolve`s of a design, read through the checker: the one owner of "which `impl`
/// resolves this nature" and of the `E0203` shape rule.
pub(in crate::types) struct ResolveImpls<'checker, 'design> {
    checker: &'checker mut Checker<'design>,
}

impl<'checker, 'design> ResolveImpls<'checker, 'design> {
    /// The `impl Resolve`s asked through `checker`.
    pub(in crate::types) fn new(checker: &'checker mut Checker<'design>) -> Self {
        ResolveImpls { checker }
    }

    /// The `impl`s of `nature` for a carrier of it that holds a `carried`, in declaration order.
    pub(in crate::types) fn of_carrier(&mut self, nature: DeclarationId, carried: &CheckedType) -> Vec<ResolveImpl> {
        let impls = std::rc::Rc::clone(&self.checker.state.traits);
        self.of(nature).iter().filter_map(|written| written.at(&impls, carried)).collect()
    }

    /// Whether the arguments a carrier of `nature` that holds a `carried` gives each `impl` written for it satisfy the bounds of
    /// that `impl`; `E0187` at `at`, the type of the carrier, for each that does not.
    pub(in crate::types) fn bounds_hold(&mut self, nature: DeclarationId, carried: &CheckedType, at: (FileId, Span)) {
        for given in self.of_carrier(nature, carried) {
            let design = self.checker.state.design;
            let item = design.declaration_data(given.implementation).children.iter().copied().find(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Fn(_))).unwrap_or(given.implementation);
            let signature = GenericSignature::of(design, given.implementation);
            let _reported = self.checker.generics().arguments_satisfy_bounds(&signature, &given.arguments, (item, &Substitution::new()), at.0, at.1);
        }
    }

    /// The `impl`s of `nature` as they are written, those whose arguments type, in declaration order. The one-argument form
    /// `impl Resolve<V>` has `X = V` (spec Q4).
    pub(in crate::types) fn of(&mut self, nature: DeclarationId) -> Vec<ResolveImpl> {
        if matches!(self.checker.state.design.declaration_data(nature).kind, DeclarationKind::GenericParam(_)) {
            return self.of_parameter(nature);
        }
        let table = std::rc::Rc::clone(&self.checker.state.traits);
        let entries: Vec<ImplEntry> = table.impls().iter().filter(|entry| entry.language_trait == Some(LanguageItem::Resolve) && entry.target == ImplTarget::Declared(nature)).cloned().collect();
        entries.iter().filter_map(|entry| self.typed(entry)).collect()
    }

    /// What the `Resolve<X, V>` bound of the nature parameter `parameter` says: one entry, whose `implementation` is the
    /// parameter itself (the concrete `impl` is the instance's nature's, found by `X` when the instance is lowered).
    fn of_parameter(&mut self, parameter: DeclarationId) -> Vec<ResolveImpl> {
        let Some(arguments) = GenericSignature::resolve_bound(self.checker.state.design, parameter) else { return Vec::new() };
        let types: Option<Vec<CheckedType>> = arguments.iter().map(|argument| self.checker.expressions().lower_type(*argument)).collect();
        match types.as_deref() {
            Some([value]) => vec![ResolveImpl { implementation: parameter, driven: value.clone(), value: value.clone(), arguments: Vec::new() }],
            Some([driven, value]) => vec![ResolveImpl { implementation: parameter, driven: driven.clone(), value: value.clone(), arguments: Vec::new() }],
            _ => Vec::new(),
        }
    }

    /// The `impl Resolve` blocks written for `nature`, in declaration order.
    pub(in crate::types) fn declarations(impls: &crate::types::ImplTable<'_>, nature: DeclarationId) -> Vec<DeclarationId> {
        impls.impls().iter().filter(|entry| entry.language_trait == Some(LanguageItem::Resolve) && entry.target == ImplTarget::Declared(nature)).map(|entry| entry.declaration).collect()
    }

    /// The `impl` of `entry` with its argument types, `None` when an argument has no type or the
    /// list is neither `<V>` nor `<X, V>` (`E0203` reports the latter).
    fn typed(&mut self, entry: &ImplEntry) -> Option<ResolveImpl> {
        let types: Option<Vec<CheckedType>> = entry.trait_arguments.iter().map(|argument| match argument {
            GenericArgumentNode::Type(ty) => self.checker.expressions().lower_type(*ty),
            GenericArgumentNode::Const(_) => None,
        }).collect();
        let arguments = GenericSignature::of(self.checker.state.design, entry.declaration).parameters().iter().map(|parameter| match parameter.kind {
            ParameterKind::Const(_) => GenericValue::Const(ConstTerm::Param(parameter.declaration)),
            _ => GenericValue::Type(CheckedType::Param(parameter.declaration)),
        }).collect();
        match types?.as_slice() {
            [value] => Some(ResolveImpl { implementation: entry.declaration, driven: value.clone(), value: value.clone(), arguments }),
            [driven, value] => Some(ResolveImpl { implementation: entry.declaration, driven: driven.clone(), value: value.clone(), arguments }),
            _ => None,
        }
    }

    /// `E0203` at the `impl Resolve` `decl` when it is not `impl Resolve<X, V> for N` of a discrete
    /// nature `N` with `V` its `value`, holding one `resolve` with one const parameter `N: usize`,
    /// one parameter `[X; N]` and the result `V` (§4 rule 8).
    pub(in crate::types) fn check(&mut self, decl: DeclarationId) {
        let design = self.checker.state.design;
        let DeclarationKind::Impl(data) = &design.declaration_data(decl).kind else { return };
        let (file, span) = (design.declaration_data(decl).file, design.declaration_data(decl).span);
        let Some(nature) = (match design.type_resolution(data.self_value_type) {
            PomResolution::Declaration(target) if matches!(&design.declaration_data(target).kind, DeclarationKind::Nature(_)) && design.nature_kind(target) == NatureKind::Discrete => Some(target),
            _ => None,
        }) else {
            self.refuse(file, span, "`impl Resolve` is written for a discrete nature (§4 rule 8)");
            return;
        };
        let nature_name = design.declaration_data(nature).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let head = format!("`impl Resolve for {nature_name}`");
        let table = std::rc::Rc::clone(&self.checker.state.traits);
        let Some(entry) = table.impls().iter().find(|entry| entry.declaration == decl) else { return };
        let Some(typed) = self.typed(entry) else {
            if entry.trait_arguments.len() != 1 && entry.trait_arguments.len() != 2 {
                self.refuse(file, span, &format!("{head} takes `<X, V>` (or `<V>`): the type of a drive and the nature's value (§4 rule 8)"));
            }
            return;
        };
        self.check_parameters((file, span), decl, &head, &typed);
        if let Some(value) = self.nature_value(nature, data.self_value_type)
            && value != typed.value
        {
            self.refuse(file, span, &format!("{head}: `V` is `{}`, and `{nature_name}` holds `{}` (§4 rule 8)", typed.value.name(design), value.name(design)));
        }
        self.check_function(decl, &head, &typed);
    }

    /// Every generic parameter of the `impl` `decl` is one its `V` fixes, the type the carrier holds: a drive picks the `impl`
    /// by that type (`ResolveImpl::at`), so any other parameter has no value (`E0203`).
    fn check_parameters(&mut self, at: (FileId, Span), decl: DeclarationId, head: &str, typed: &ResolveImpl) {
        let design = self.checker.state.design;
        let signature = GenericSignature::of(design, decl);
        let mut inference = Inference::new(&signature);
        inference.unify(&typed.value, &typed.value);
        let free: Vec<String> = signature.parameters().iter().filter(|parameter| inference.found().get(parameter.declaration).is_none()).map(|parameter| parameter.name.clone()).collect();
        for name in free {
            self.refuse(at.0, at.1, &format!("{head}: the parameter `{name}` is not fixed by `V`, the type the carrier holds (§4 rule 8)"));
        }
    }

    /// The type the carriers of `nature` hold in the `impl` written for `target`: the nature's one `V`, or, for a nature whose
    /// `V` is its parameter, the argument `target` writes.
    fn nature_value(&mut self, nature: DeclarationId, target: BodyTypeId) -> Option<CheckedType> {
        let value = self.checker.state.design.discrete_value(nature)?;
        if value.parameter.is_none() {
            return self.checker.expressions().lower_type(value.written);
        }
        match self.checker.expressions().lower_type(target) {
            Some(CheckedType::Carrier { value, .. }) => Some(*value),
            _ => None,
        }
    }

    /// The `resolve` of the `impl` `decl`: the only function, `fn resolve<const N: usize>(drives: [X; N]) -> V`.
    fn check_function(&mut self, decl: DeclarationId, head: &str, typed: &ResolveImpl) {
        let design = self.checker.state.design;
        let (file, span) = (design.declaration_data(decl).file, design.declaration_data(decl).span);
        let items: Vec<DeclarationId> = design.declaration_data(decl).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Fn(_) | DeclarationKind::Const(_))).collect();
        let named = |item: DeclarationId| design.declaration_data(item).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let Some(function) = items.iter().copied().find(|item| design.is_library_name(&named(*item), crate::pom::LanguageItem::ResolveFunction) && matches!(design.declaration_data(*item).kind, DeclarationKind::Fn(_))) else {
            self.refuse(file, span, &format!("{head} defines no `resolve` (§4 rule 8)"));
            return;
        };
        for other in items.iter().copied().filter(|item| *item != function) {
            let (other_file, other_span) = (design.declaration_data(other).file, design.declaration_data(other).span);
            self.refuse(other_file, other_span, &format!("{head} defines `{}`, which `Resolve` does not have (§4 rule 8)", named(other)));
        }
        let (function_file, function_span) = (design.declaration_data(function).file, design.declaration_data(function).span);
        let constants: Vec<DeclarationId> = design.declaration_data(function).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::GenericParam(_))).collect();
        let [length] = constants.as_slice() else {
            self.refuse(function_file, function_span, &format!("{head}: `resolve` takes one const parameter `N: usize`, the number of drives (§4 rule 8)"));
            return;
        };
        let counts_drives = matches!(&design.declaration_data(*length).kind, DeclarationKind::GenericParam(GenericParamData::Const { value_type: ty, .. }) if matches!(self.checker.expressions().lower_type(*ty), Some(CheckedType::UnsignedInteger(64))));
        if !counts_drives {
            self.refuse(function_file, function_span, &format!("{head}: the const parameter of `resolve` is `usize` (§4 rule 8)"));
            return;
        }
        self.check_purity(function, head);
        let Some((parameters, result)) = self.checker.expressions().declared_signature(function) else { return };
        let takes_drives = matches!(parameters.as_slice(), [CheckedType::Array(element, Length::Generic(ConstTerm::Param(counted)))] if **element == typed.driven && counted == length);
        if !takes_drives {
            self.refuse(function_file, function_span, &format!("{head}: `resolve` takes one parameter `[{}; N]`, the drives (§4 rule 8)", typed.driven.name(design)));
        } else if result != typed.value {
            self.refuse(function_file, function_span, &format!("{head}: `resolve` returns `{}`, and `V` is `{}` (§4 rule 8)", result.name(design), typed.value.name(design)));
        }
    }

    /// `resolve` MUST be pure (§4 rule 8), since it runs wherever drives combine: the judge reports `E0203` once every declaration
    /// is typed, when `function`, or a function it reaches, reads the solve or emits (`types/stage/purity.rs`).
    fn check_purity(&mut self, function: DeclarationId, head: &str) {
        self.checker.state.positions.note_pure_function(function, head);
    }

    /// One `E0203` at `span`.
    fn refuse(&mut self, file: FileId, span: Span, message: &str) {
        self.checker.coded(file, "E0203", span, message.to_string(), "not an `impl Resolve<X, V>`");
    }
}

impl AnalogTyping<'_, '_> {
    /// The value of a definition or a commit to `target`: a carrier of a resolved nature takes the
    /// type of the `impl Resolve` its value picks (`ResolveChoice::pick`), any other the type it
    /// holds, mismatching with `code`.
    pub(in crate::types) fn check_drive_value(&mut self, target: &crate::types::carrier::element_target::DriveTarget, value: BodyExpressionId, code: &'static str) {
        let resolved = match self.state.result.carriers.get(&target.carrier).map(CheckedType::innermost) {
            Some(CheckedType::Carrier { nature, value }) if super::nature_rules::NatureRules::of_carrier(&self.state.traits, *nature, value).resolved => Some((*nature, (**value).clone())),
            _ => None,
        };
        match resolved.map(|(nature, carried)| (nature, carried, target.levels)) {
            // a part of the value of a drive is typed as the part the place reads, so the drive holds the type the carrier reads
            Some((nature, carried, None)) => {
                if let Some(picked) = crate::types::carrier::resolve_choice::ResolveChoice::new(self).pick_carried((nature, &carried), value) {
                    self.state.result.carrier_drive_impls.entry(target.carrier).or_default().push(picked.implementation);
                    self.expressions().check_as(value, &target.held, code);
                }
            }
            Some((nature, carried, Some(levels))) => {
                if let Some(picked) = crate::types::carrier::resolve_choice::ResolveChoice::new(self).pick((nature, &carried), (&target.held, levels), value) {
                    self.state.result.carrier_drive_impls.entry(target.carrier).or_default().push(picked.implementation);
                }
            }
            None => self.expressions().check_as(value, &target.held, code),
        }
    }
}

impl AnalogTyping<'_, '_> {
    /// The initial value `init` of the resolved carrier `carrier`, of the type `ty` (one carrier, or an array of them), is the module's first drive of it, at `(0, 0)`: it
    /// picks the `impl Resolve` its type names like any drive (§5.2.3, §5.2.15).
    pub(in crate::types) fn resolved_initial(&mut self, carrier: DeclarationId, ty: &CheckedType, init: BodyExpressionId) {
        let CheckedType::Carrier { nature, value } = ty.innermost() else { return };
        let (held, levels) = (ty.read_value(), ty.array_levels());
        self.state.positions.note(init, 10, "the initial value of a resolved carrier");
        self.within(crate::types::check::TypeCheckContext::Const, |this| {
            if let Some(picked) = crate::types::carrier::resolve_choice::ResolveChoice::new(this).pick((*nature, &**value), (&held, levels), init) {
                this.state.result.carrier_drive_impls.entry(carrier).or_default().push(picked.implementation);
            }
        });
    }

    /// `E0187` for a resolved carrier this module drives with no initial value whose driven type has no `Default`
    /// (§5.2.12): the drive has a value from `(0, 0)` on. An undelayed definition gives it one.
    pub(in crate::types) fn missing_resolved_initial_value(&mut self, carrier: DeclarationId) {
        // each element of an array has a drive of its own: one driven after a delay or by a commit has no value before it
        let starts_empty = match self.state.result.carriers.get(&carrier) {
            Some(CheckedType::Array(..)) => self.state.carriers.drives_an_element_later(carrier),
            _ => self.state.carriers.drives_whole(carrier) && !self.state.carriers.is_driven_without_delay(carrier),
        };
        if !starts_empty || self.carriers().has_initial(carrier) {
            return;
        }
        let Some(implementation) = self.state.result.carrier_drive_impls.get(&carrier).and_then(|picked| picked.first().copied()) else { return };
        let Some(CheckedType::Carrier { nature, value }) = self.state.result.carriers.get(&carrier).map(|ty| ty.innermost().clone()) else { return };
        let impls = self.state.result.impl_table();
        let Some(driven) = self.state.result.resolve_tables.get(&nature).and_then(|table| table.iter().find(|candidate| candidate.implementation == implementation)).and_then(|candidate| candidate.at(&impls, &value)).map(|candidate| candidate.driven) else { return };
        // a hand-written `Default` is a function the elaborator folds
        self.modules().reach_written_defaults(&driven);
        if self.trait_typing().implements(&driven, crate::types::traits::derives::DerivedTrait::Default) {
            return;
        }
        let item = self.state.design.declaration_data(carrier).clone();
        let name = item.name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let found = driven.name(self.state.design);
        let message = format!("`{name}` has no initial value and its drive type `{found}` does not implement `Default`: a drive has a value from (0, 0) on (§5.2.12)");
        self.report(item.file, Diagnostic::new("E0187", message, item.span, "no initial value").with_help(format!("write `= value` after the type of `{name}`, or drive an `Option<{found}>`")));
    }
}
