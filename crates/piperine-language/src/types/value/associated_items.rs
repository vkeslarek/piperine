//! A trait's item reached through a type (§3.7.1, §3.7.8, §3.7.9): `W::NAME`, `Self::NAME` and `S::NAME` read a constant, and
//! `W::f(..)`, `Self::f(..)` and `S::f(..)` call a function with no `self`, by one lookup, one dispatch and one instancing; a
//! constant is read as the call of a function with no parameter is made. The lookup gives the candidates: the traits that bound
//! a type parameter, a trait's own `Self` with its supertraits, the trait an `impl` implements for the `Self` of its items, and
//! the ranks of a named type; a call's arguments narrow them. Two candidates left are `E0164`; one is recorded as the
//! [`AssociatedRead`] the instance dispatches, so the item is the one of the `impl` chosen, or the trait's default instantiated
//! for that `impl`.

use crate::msl::words::PathWord;
use crate::pom::{BodyArgument, BodyTypeId, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, FnParamData, GenericParamData, PomResolution};

use std::ops::ControlFlow;

use super::ExpressionTyping;
use crate::types::generics::inference::Inference;
use crate::types::generics::bounds::BoundCheck;
use crate::types::traits::derives::DerivedTrait;
use crate::types::{AssociatedKind, AssociatedName, AssociatedRead, CheckedType, GenericSignature, GenericValue, InherentCandidate, InherentDispatch, Substitution, TraitArguments};

/// What the lookup of an item through a type gives.
pub(super) enum AssociatedLookup {
    /// One candidate, which the instance dispatches.
    Read(AssociatedRead),
    /// No trait gives the item through this type: it is read or called as the path names it (a free item).
    AsNamed,
    /// Rank 1 of the lookup: the item an inherent `impl` of the type writes, which no instance changes.
    Inherent(DeclarationId),
    /// The lookup reported its diagnostic (`E0164`, `E0181`).
    Refused,
}

impl From<Option<AssociatedRead>> for AssociatedLookup {
    /// A read when there is one, else the item as it is named.
    fn from(read: Option<AssociatedRead>) -> AssociatedLookup {
        read.map_or(AssociatedLookup::AsNamed, AssociatedLookup::Read)
    }
}

impl ExpressionTyping<'_, '_> {
    /// Judges the read `expr` of the constant `constant` through a type, and records how the instance dispatches it. Nothing
    /// is recorded for a constant that is no trait's (a free `const`, an inherent `impl`'s), which is read as it is named.
    pub(super) fn associated_constant(&mut self, expr: BodyExpressionId, constant: DeclarationId, declared: BodyTypeId) -> Option<CheckedType> {
        if let Some((lookup, own)) = self.inherent_item_by_owner(expr, constant, &[]) {
            return match lookup {
                AssociatedLookup::Inherent(chosen) => self.inherent_constant_read(expr, chosen, &own),
                AssociatedLookup::Read(read) => {
                    let value = self.associated_constant_type(&read, declared);
                    self.record_read(expr, read);
                    value
                }
                AssociatedLookup::AsNamed => self.lower_type(declared),
                AssociatedLookup::Refused => None,
            };
        }
        match self.associated_item(expr, None, constant, &[]) {
            AssociatedLookup::Read(read) => {
                let value = self.associated_constant_type(&read, declared);
                self.record_read(expr, read);
                value
            }
            AssociatedLookup::AsNamed if self.written_for_other_arguments(expr, constant) => {
                self.unimplemented_item(expr, expr);
                None
            }
            AssociatedLookup::Refused => None,
            _ => self.lower_type(declared),
        }
    }

    /// The type of the constant `read` names, as its trait declares it with `Self` the type it is read through and the trait's
    /// parameters the arguments the read gives it (`T::ZERO` of `T: Zero` is a `T`, though the trait writes `Self`).
    fn associated_constant_type(&mut self, read: &AssociatedRead, declared: BodyTypeId) -> Option<CheckedType> {
        let value = self.lower_type(declared)?;
        let Some(trait_declaration) = self.trait_declaring(read.item) else { return Some(value) };
        let values = match read.implementation {
            Some(entry) => BoundCheck::new(self).impl_header(entry, trait_declaration, &read.receiver).map_or_else(Vec::new, |(_, header)| header),
            None => read.arguments.values.clone(),
        };
        let mut substitution = Substitution::of(&self.generics().generic_signature(trait_declaration), &values);
        substitution.bind(trait_declaration, GenericValue::Type(read.receiver.clone()));
        Some(substitution.apply(&value))
    }

    /// Whether the path `callee` writes arguments on its owner type (`W::<4>::z()`) and `item` is an item of an `impl` of a trait:
    /// the path then reached an `impl` written for other arguments, not one the lookup of §3.7.8 found for `W<4>`.
    fn written_for_other_arguments(&mut self, callee: BodyExpressionId, item: DeclarationId) -> bool {
        let design = self.state.design;
        let in_impl = design.declaration_data(item).parent.is_some_and(|parent| matches!(&design.declaration_data(parent).kind, DeclarationKind::Impl(data) if data.trait_.is_some()));
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return false };
        let written = matches!(design.path_node(*path).segments.as_slice(), [.., owner, _] if owner.arguments.is_some());
        in_impl && written && matches!(self.path_owner_type(callee), Some(CheckedType::Struct(_) | CheckedType::Enum(_)))
    }

    /// `E0187` at `expr` for the item the path `callee` names through a type no `impl` of its trait is written for (§3.7.8).
    fn unimplemented_item(&mut self, expr: BodyExpressionId, callee: BodyExpressionId) {
        let design = self.state.design;
        let (file, span) = (self.file_of_expression(expr), design.expression_node(expr).span);
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return };
        let [.., owner, member] = design.path_node(*path).segments.as_slice() else { return };
        let message = format!("`{}` with the arguments written here does not implement the trait that gives `{}` (§3.7.8)", owner.name.text, member.name.text);
        self.checker.coded(file, "E0187", span, message, "a type that does not implement the trait");
    }

    /// The call `expr` of the function `function` with no `self` through a type (`W::f(..)`, `Self::f(..)`, `S::f(..)`,
    /// `Tr::f(..)`), which the callee path `callee` names, by the lookup a constant is read by. Through a named type whose one
    /// `impl` left writes the function, the call is of that function (`Continue`), typed as any call of it is, its `impl`'s
    /// parameters read from the call; otherwise the call is typed by the trait's declaration with `Self` the type and the
    /// trait's parameters the arguments of the candidate, and recorded for the instance to dispatch (`Break`, with the call's
    /// type). `Continue(function)` for a call that is no such call (a function with a `self`, a path with no owner, an item of
    /// no trait).
    pub(super) fn trait_item_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, args: &[BodyArgument]) -> ControlFlow<Option<CheckedType>, DeclarationId> {
        let design = self.state.design;
        let takes_self = design.declaration_data(function).children.iter().any(|child| matches!(&design.declaration_data(*child).kind, DeclarationKind::FnParam(FnParamData::SelfValue)));
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return ControlFlow::Continue(function) };
        if takes_self && let Some(chosen) = self.method_by_path(expr, callee, function, args) {
            return chosen;
        }
        let chosen = if takes_self { None } else { self.inherent_item_by_owner(callee, function, args).map(|(lookup, _)| lookup) };
        let lookup = match chosen {
            Some(lookup) => lookup,
            None if takes_self || design.path_node(*path).segments.len() < 2 || !self.of_a_trait(function) => return ControlFlow::Continue(function),
            None => self.associated_item(callee, Some(expr), function, args),
        };
        match lookup {
            AssociatedLookup::Read(read) => {
                if let Some(own) = self.written_by_named_implementation(callee, &read) {
                    return ControlFlow::Continue(own);
                }
                let Some((params, ret)) = self.associated_signature(&read) else { return ControlFlow::Break(None) };
                let (params, ret, read) = self.settle_implementation_parameters(read, params, ret, args);
                let item = read.item;
                self.record_read(callee, read);
                ControlFlow::Break(self.finish_call(expr, callee, item, params, ret, args))
            }
            // a trait's own function no candidate gives: the type does not implement its trait
            AssociatedLookup::AsNamed if self.trait_declaring(function).is_some() => {
                self.unimplemented_call(expr, callee, args);
                ControlFlow::Break(None)
            }
            AssociatedLookup::AsNamed if self.written_for_other_arguments(callee, function) => {
                self.unimplemented_call(expr, callee, args);
                ControlFlow::Break(None)
            }
            AssociatedLookup::AsNamed => ControlFlow::Continue(function),
            AssociatedLookup::Inherent(item) => ControlFlow::Continue(item),
            AssociatedLookup::Refused => ControlFlow::Break(None),
        }
    }

    /// Records the read `read` of the path `expr` for the instance to dispatch, and reaches every item it may dispatch to, as a
    /// call through a bound reaches every `impl`'s function.
    pub(super) fn record_read(&mut self, expr: BodyExpressionId, read: AssociatedRead) {
        self.reach(read.item);
        let implementations = self.state.traits.implementations_of(read.item);
        implementations.into_iter().for_each(|implementation| self.reach(implementation));
        let item = read.item;
        // recorded before the headers are read: a header may write this very constant
        let is_first = self.state.result.associated_reads.insert(expr, read).is_none();
        if is_first && matches!(self.state.design.declaration_data(item).kind, DeclarationKind::Const(_)) {
            self.record_headers_of_the_trait_of(item);
        }
    }

    /// Records the header of every `impl` of the trait that declares the constant `constant`: a length the constant gives is folded
    /// while the check runs, by the `impl` a type chooses.
    fn record_headers_of_the_trait_of(&mut self, constant: DeclarationId) {
        let Some(trait_declaration) = self.trait_declaring(constant) else { return };
        let headers = &self.state.result.impl_headers;
        let entries: Vec<DeclarationId> = self.state.traits.impls().iter().filter(|entry| entry.trait_declaration == Some(trait_declaration)).map(|entry| entry.declaration).filter(|entry| !headers.contains_key(entry)).collect();
        entries.into_iter().for_each(|entry| BoundCheck::new(self).record_impl_header(entry));
    }

    /// The function the `impl` `read` names writes itself, when the path `callee` reaches it through a named type (no `Self`, no
    /// type parameter): no instance chooses another, so the call is of it.
    fn written_by_named_implementation(&self, callee: BodyExpressionId, read: &AssociatedRead) -> Option<DeclarationId> {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return None };
        let [.., owner, member] = design.path_node(*path).segments.as_slice() else { return None };
        let through_parameter = matches!(owner.resolution, PomResolution::Declaration(parameter) if matches!(design.declaration_data(parameter).kind, DeclarationKind::GenericParam(_)));
        if owner.name.text == PathWord::SELF_TYPE || through_parameter {
            return None;
        }
        // the layout of an array or a tuple is an entry of the table with no `impl` written: the trait itself, whose function is no `impl`'s
        let implementation = read.implementation.filter(|entry| matches!(design.declaration_data(*entry).kind, DeclarationKind::Impl(_)))?;
        self.own_item(implementation, AssociatedName::function(&member.name.text))
    }

    /// The function or constant `name` the `impl` `entry` writes itself, when it does.
    fn own_item(&self, entry: DeclarationId, name: AssociatedName<'_>) -> Option<DeclarationId> {
        let design = self.state.design;
        design.declaration_data(entry).children.iter().copied().find(|child| {
            let data = design.declaration_data(*child);
            let kind = match data.kind {
                DeclarationKind::Fn(_) => AssociatedKind::Function,
                DeclarationKind::Const(_) => AssociatedKind::Constant,
                _ => return false,
            };
            kind == name.kind && data.name.as_ref().is_some_and(|written| written.text == name.text)
        })
    }

    /// The read of the item `item` of a trait of H.8 (`Default`) that `own` has by a derive or by its parts, with no `impl`
    /// written for it (H.8 rule 4, P1.12: a derived struct, a tuple, an array, `()`): dispatched in the instance to the
    /// default built from the parts. `None` when `item` is of no such trait or `own` does not have it.
    fn derived_read(&mut self, item: DeclarationId, own: &CheckedType) -> Option<AssociatedRead> {
        let trait_declaration = self.trait_declaring(item)?;
        let which = DerivedTrait::of_item(self.state.design.language_items().item(trait_declaration)?)?;
        self.trait_typing().implements(own, which).then(|| AssociatedRead { item, receiver: own.clone(), arguments: TraitArguments::default(), implementation: None })
    }

    /// Records `S::default()` at the callee path `callee`, `own` the type `S` names (H.8 rule 4), as the read of `Default`'s
    /// `default` through `own`: the instance runs the one default every path to it runs, the written `impl` first, else the
    /// default built from the parts.
    pub(in crate::types) fn record_default_read(&mut self, callee: BodyExpressionId, own: &CheckedType) {
        let Some(item) = self.state.design.language_items().declaration(crate::pom::LanguageItem::DefaultFunction) else { return };
        self.record_read(callee, AssociatedRead { item, receiver: own.clone(), arguments: TraitArguments::default(), implementation: None });
    }

    /// `E0187` for the call `expr` whose callee path `callee` names a trait's function through a type that does not implement
    /// the trait (§3.7.8); the arguments are still checked.
    fn unimplemented_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) {
        let design = self.state.design;
        let (file, span) = (self.file_of_expression(expr), design.expression_node(expr).span);
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return };
        let segments = &design.path_node(*path).segments;
        let [.., owner, member] = segments.as_slice() else { return };
        let message = format!("`{}` does not implement the trait that gives `{}` (§3.7.8)", owner.name.text, member.name.text);
        self.checker.coded(file, "E0187", span, message, "a type that does not implement the trait");
        for argument in args {
            self.infer(argument.value);
        }
    }

    /// The lookup of the item `item` (a constant, or a function with no `self`) the path `expr` reaches through a type, `arguments`
    /// a call's arguments, which narrow the candidates, and `call` the call the path is the callee of (`None` for a constant).
    fn associated_item(&mut self, expr: BodyExpressionId, call: Option<BodyExpressionId>, item: DeclarationId, arguments: &[BodyArgument]) -> AssociatedLookup {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(expr).kind else { return AssociatedLookup::AsNamed };
        let segments = design.path_node(*path).segments.clone();
        let ([.., owner, member], true) = (segments.as_slice(), self.of_a_trait(item)) else { return AssociatedLookup::AsNamed };
        let name = match design.declaration_data(item).kind {
            DeclarationKind::Fn(_) => AssociatedName::function(&member.name.text),
            _ => AssociatedName::constant(&member.name.text),
        };
        let lookup = match owner.resolution {
            _ if segments.len() == 2 && owner.name.text == PathWord::SELF_TYPE => self.item_through_self(expr, name, arguments),
            PomResolution::Declaration(parameter) if matches!(design.declaration_data(parameter).kind, DeclarationKind::GenericParam(GenericParamData::Type { .. })) => {
                self.item_through_bounds(expr, parameter, name, arguments)
            }
            _ => match self.path_owner_type(expr) {
                Some(owner_type) => {
                    let owner_type = self.with_expected_arguments(call, item, owner_type);
                    self.item_through_type(expr, &owner_type, name, arguments)
                }
                None => self.item_through_no_type(expr, call, item, name, arguments),
            },
        };
        lookup
    }

    /// `written`, the type the callee path names, with the generic arguments the type expected of the call `call` gives `Self`
    /// when the path writes none (§1.4.4): `G::decode(..)` where an `Option<G<u8>>` is expected is `G::<u8>::decode(..)`.
    fn with_expected_arguments(&mut self, call: Option<BodyExpressionId>, item: DeclarationId, written: CheckedType) -> CheckedType {
        let (CheckedType::Struct(named) | CheckedType::Enum(named)) = &written else { return written };
        if !named.arguments.is_empty() {
            return written;
        }
        match call.and_then(|call| self.self_of_expected_type(call, item)) {
            Some(expected) if matches!(&expected, CheckedType::Struct(own) | CheckedType::Enum(own) if own.declaration == named.declaration) => expected,
            _ => written,
        }
    }

    /// Whether `item` is declared in a trait or in an `impl` of one.
    fn of_a_trait(&self, item: DeclarationId) -> bool {
        let design = self.state.design;
        design.declaration_data(item).parent.is_some_and(|parent| match &design.declaration_data(parent).kind {
            DeclarationKind::Trait(_) => true,
            DeclarationKind::Impl(data) => data.trait_.is_some(),
            _ => false,
        })
    }

    /// `Self::NAME` at `expr`: in a trait, read through the trait's own `Self` as through a bound; in an `impl` of a trait,
    /// through the type the `impl` is written for, the inherent `impl`s of that type first, then the trait the `impl`
    /// implements with the arguments its header gives it, as a bound `Self: Tr<..>` gives them; in an inherent `impl`, through
    /// its type.
    fn item_through_self(&mut self, expr: BodyExpressionId, name: AssociatedName<'_>, arguments: &[BodyArgument]) -> AssociatedLookup {
        let design = self.state.design;
        let Some(owner) = self.enclosing_impl_or_trait(expr) else { return AssociatedLookup::AsNamed };
        let DeclarationKind::Impl(data) = &design.declaration_data(owner).kind else { return self.item_through_bounds(expr, owner, name, arguments) };
        let (written, self_value_type) = (data.trait_, data.self_value_type);
        let Some(receiver) = self.lower_type_quietly(self_value_type) else { return AssociatedLookup::AsNamed };
        let implemented = written.and_then(|path| design.path_node(path).segments.last().map(|segment| segment.resolution));
        let Some(PomResolution::Declaration(trait_declaration)) = implemented else {
            // `Self::k` in `impl<T> G<T>`, `k` written by trait `impl`s for `G<f32>` and `G<f64>`: each instance's `Self` chooses
            if receiver.has_param()
                && let Some(lookup) = self.inherent_item_by_instance(expr, &receiver, name)
            {
                return lookup;
            }
            return self.item_through_type(expr, &receiver, name, arguments);
        };
        // the `impl`'s own item first, then the inherent items of the type, then the trait's (§3.7.2)
        let writes_it = self.own_item(owner, name).is_some();
        if !writes_it && !matches!(receiver, CheckedType::Param(_)) && let Some(item) = self.inherent_item(&receiver, expr, name) {
            return AssociatedLookup::Inherent(item);
        }
        let Some((_, header)) = BoundCheck::new(self).impl_header(owner, trait_declaration, &receiver) else { return AssociatedLookup::AsNamed };
        let candidates = self.generics().seeded_candidates(vec![(trait_declaration, Some(TraitArguments { values: header, through: Substitution::new() }))], &receiver, name);
        if candidates.is_empty() {
            return self.item_through_type(expr, &receiver, name, arguments);
        }
        match self.one_bound_candidate(expr, &receiver, name, arguments, candidates) {
            // the `impl`'s own trait is the `impl` itself; a supertrait's is chosen by its clause's arguments in the instance
            AssociatedLookup::Read(read) => {
                let own = self.trait_declaring(read.item) == Some(trait_declaration);
                AssociatedLookup::Read(AssociatedRead { implementation: own.then_some(owner), ..read })
            }
            other => other,
        }
    }

    /// `G::<f32>::k`, `Self::k` or `G::k` at the path `expr`, whose last segment names `item`, an item of an inherent `impl`: the
    /// name finds the item of the first `impl` written, so the owner chooses it by the lookup of §3.7.8, never the order written.
    /// The arguments written on the owner, or those of the `impl` `Self` is written in, give the type, whose inherent `impl`s are
    /// rank 1 and the traits implemented for it rank 2 (`arguments` a call's, which narrow them); nothing found is `E0161`. An
    /// owner written with no arguments, whose type two inherent `impl`s write the item for, is `E0181`: nothing says which.
    /// The lookup, with the type it went through; `None` when `expr` is no such path, or names the one `impl` that writes it.
    fn inherent_item_by_owner(&mut self, expr: BodyExpressionId, item: DeclarationId, arguments: &[BodyArgument]) -> Option<(AssociatedLookup, CheckedType)> {
        let design = self.state.design;
        let parent = design.declaration_data(item).parent?;
        let DeclarationKind::Impl(data) = &design.declaration_data(parent).kind else { return None };
        if data.trait_.is_some() {
            return None;
        }
        let BodyExpressionKind::Path(path) = &design.expression_node(expr).kind else { return None };
        let segments = design.path_node(*path).segments.clone();
        let [.., owner, member] = segments.as_slice() else { return None };
        let name = match design.declaration_data(item).kind {
            DeclarationKind::Fn(_) => AssociatedName::function(&member.name.text),
            _ => AssociatedName::constant(&member.name.text),
        };
        if segments.len() == 2 && owner.name.text == PathWord::SELF_TYPE {
            return self.inherent_item_through_self(expr, name, arguments);
        }
        let owner_type = self.path_owner_type(expr)?;
        if owner.arguments.is_none() {
            return self.inherent_item_with_no_arguments(expr, &owner_type, name).map(|lookup| (lookup, owner_type));
        }
        let lookup = match self.item_through_type(expr, &owner_type, name, arguments) {
            AssociatedLookup::AsNamed => {
                let (file, span) = (self.file_of_expression(expr), design.expression_node(expr).span);
                let message = format!("{} has no `impl` that writes `{}` (§3.7.8)", owner_type.name(design), name.text);
                self.coded(file, "E0161", span, message, "no such item for these arguments");
                AssociatedLookup::Refused
            }
            found => found,
        };
        Some((lookup, owner_type))
    }

    /// `G::<f32>::k(g, ..)`, `G::k(g, ..)` or `Self::k(g, ..)` at the call `expr`, `function` a method with `self` that the
    /// callee path `callee` names through its owner (§3.7.8): the name finds the method of the first `impl` written, so the owner
    /// chooses, never the order written. `Self` in an `impl` is the type that `impl` is written for (§3.7.9), so its own method
    /// is the one called. The arguments written on an owner choose by the lookup of §3.7.8: the inherent `impl` for them, else
    /// the trait `impl` for the type, called as the dot form `g.k(..)` calls it. With none written and several `impl`s writing
    /// the method, the type of the receiver argument chooses, as the dot form does. `Continue` with a function typed as any call
    /// of it, `Break` with the type of a call typed as that method call; `None` when the owner is no struct or enum, or one
    /// `impl` writes the method and no arguments are written.
    fn method_by_path(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, args: &[BodyArgument]) -> Option<ControlFlow<Option<CheckedType>, DeclarationId>> {
        let design = self.state.design;
        let parent = design.declaration_data(function).parent?;
        let DeclarationKind::Impl(data) = &design.declaration_data(parent).kind else { return None };
        let of_a_trait = data.trait_.is_some();
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return None };
        let segments = &design.path_node(*path).segments;
        let [.., owner, member] = segments.as_slice() else { return None };
        let name = AssociatedName::function(&member.name.text);
        if segments.len() == 2 && owner.name.text == PathWord::SELF_TYPE {
            return self.method_through_self(callee, name).map(ControlFlow::Continue);
        }
        let written = owner.arguments.is_some();
        let owner_type = self.path_owner_type(callee)?;
        if !matches!(owner_type, CheckedType::Struct(_) | CheckedType::Enum(_)) {
            return None;
        }
        if written {
            let lookup = match of_a_trait {
                false => self.inherent_item_by_owner(callee, function, args)?.0,
                true => self.item_through_type(callee, &owner_type, name, args),
            };
            return match lookup {
                AssociatedLookup::Inherent(item) => Some(ControlFlow::Continue(item)),
                AssociatedLookup::Refused => Some(ControlFlow::Break(None)),
                AssociatedLookup::Read(_) => {
                    let (first, rest) = args.split_first()?;
                    Some(ControlFlow::Break(self.method_by_receiver(expr, &owner_type, true, name, first.value, rest)))
                }
                AssociatedLookup::AsNamed => None,
            };
        }
        // a derive writes the method too, with no `impl` to name it by (H.8)
        let derived = self.trait_of_function(function).and_then(|declared| design.language_items().item(declared)).and_then(DerivedTrait::of_item).is_some_and(|which| self.trait_typing().has_by_parts(&owner_type, which));
        if self.method_writers(callee, &owner_type, name) < 2 && !derived {
            return None;
        }
        let (first, rest) = args.split_first()?;
        Some(ControlFlow::Break(self.method_by_receiver(expr, &owner_type, false, name, first.value, rest)))
    }

    /// The method `name` the path `Self::name` calls in an `impl` written for a type with no parameter left open: the `impl`'s
    /// own, else the one the lookup of §3.7.8 gives that type. `None` outside such an `impl`, where the name stands as found.
    fn method_through_self(&mut self, callee: BodyExpressionId, name: AssociatedName<'_>) -> Option<DeclarationId> {
        let design = self.state.design;
        let owner = self.enclosing_impl_or_trait(callee)?;
        let DeclarationKind::Impl(data) = &design.declaration_data(owner).kind else { return None };
        if let Some(own) = self.own_item(owner, name) {
            return Some(own);
        }
        let receiver = self.lower_type_quietly(data.self_value_type).filter(|receiver| !receiver.has_param())?;
        self.method_of(callee, &receiver, name.text).map(|(function, _)| function)
    }

    /// The call `expr` of the method `name` by a path through `owner_type`, typed as the method call of the receiver argument
    /// `receiver` with the arguments `rest`, by the `impl` the receiver's type chooses. A receiver of another type (of another
    /// declaration; with `exact`, arguments written on the owner, of other arguments too), or one no `impl` writes `name` for,
    /// is `E0180` against the owner type.
    fn method_by_receiver(&mut self, expr: BodyExpressionId, owner_type: &CheckedType, exact: bool, name: AssociatedName<'_>, receiver: BodyExpressionId, rest: &[BodyArgument]) -> Option<CheckedType> {
        // an open float width in the receiver is chosen as the dot form chooses it (`method_of_open_float`, §1.4.2)
        let inferred = self.infer(receiver)?;
        let received = self.method_of_open_float(expr, &inferred, name.text, rest).ok()?;
        let same_owner = match (owner_type, &received) {
            _ if exact => owner_type == &received,
            (CheckedType::Struct(owner) | CheckedType::Enum(owner), CheckedType::Struct(own) | CheckedType::Enum(own)) => owner.declaration == own.declaration,
            _ => false,
        };
        match self.method_of(receiver, &received, name.text).filter(|_| same_owner) {
            Some((item, own)) => match self.function_by_parts(item, &own, rest) {
                Some(function) => self.structural_method_call(expr, (receiver, &received), function, rest)?,
                None => self.found_method_call(expr, (receiver, &received), item, rest),
            },
            None => {
                let (file, span) = (self.file_of_expression(receiver), self.state.design.expression_node(receiver).span);
                self.mismatch(file, span, owner_type, &received);
                for argument in rest {
                    self.infer(argument.value);
                }
                None
            }
        }
    }

    /// `Self::k` at `expr` in an `impl`, `k` named in an inherent `impl`: looked up through the type the enclosing `impl` is
    /// written for, by its own arguments. `None` when `Self` is no `impl`'s, or the lookup finds nothing (the item as named).
    fn inherent_item_through_self(&mut self, expr: BodyExpressionId, name: AssociatedName<'_>, arguments: &[BodyArgument]) -> Option<(AssociatedLookup, CheckedType)> {
        let design = self.state.design;
        let owner = self.enclosing_impl_or_trait(expr)?;
        let DeclarationKind::Impl(data) = &design.declaration_data(owner).kind else { return None };
        let receiver = self.lower_type_quietly(data.self_value_type)?;
        if receiver.has_param()
            && self.own_item(owner, name).is_none()
            && let Some(lookup) = self.inherent_item_by_instance(expr, &receiver, name)
        {
            return Some((lookup, receiver));
        }
        match self.item_through_self(expr, name, arguments) {
            AssociatedLookup::AsNamed => None,
            found => Some((found, receiver)),
        }
    }

    /// `Self::k` at `expr` in an `impl` written for `receiver`, whose arguments are parameters, when every inherent `impl` that
    /// writes `k` is written for arguments of its own (`impl G<f32>`, `impl G<f64>`): no one of them is chosen here, so each
    /// instance's `Self` chooses the one whose self type it fits, recorded for the instance (§3.7.8), and a `Self` none fits
    /// reads `k` through a trait `impl` for the type, rank 2; a trait `impl` for a type an inherent `impl` writes `k` for is
    /// never reached, so it is no candidate. The use of `k` is typed by the first item; one whose
    /// signature another candidate does not share is refused here, as each instance would refuse it (`candidates_agree`).
    /// Each candidate is reached. With no inherent `impl` writing `k`, the trait `impl`s written for arguments of their own
    /// choose alone, per instance, and a `Self` none fits is `E0161` there. `None` when an inherent `impl` written over
    /// parameters writes `k` and serves every instance, or neither rank gives `k` for arguments of its own.
    fn inherent_item_by_instance(&mut self, expr: BodyExpressionId, receiver: &CheckedType, name: AssociatedName<'_>) -> Option<AssociatedLookup> {
        let (CheckedType::Struct(own) | CheckedType::Enum(own)) = receiver else { return None };
        let owner = own.declaration;
        let candidates: Vec<InherentCandidate> = self.implementations_of(owner, false).into_iter().filter_map(|(entry, self_type)| Some(InherentCandidate { entry, item: self.own_item(entry, name)?, self_type })).collect();
        if candidates.iter().any(|candidate| candidate.self_type.has_param()) {
            return None;
        }
        let mut trait_reads = self.trait_reads_of(owner, receiver, name);
        // a trait `impl` for a type an inherent `impl` writes `k` for is never reached: rank 1 serves that instance
        trait_reads.retain(|(_, self_type)| !candidates.iter().any(|candidate| &candidate.self_type == self_type));
        // with no inherent `impl` writing `k`, the trait `impl`s alone choose per instance, when each is written for arguments of
        // its own; one written over parameters serves every instance as a read through the type does
        if candidates.is_empty() && (trait_reads.is_empty() || trait_reads.iter().any(|(_, self_type)| self_type.has_param())) {
            return None;
        }
        let mut items: Vec<(DeclarationId, CheckedType)> = candidates.iter().map(|candidate| (candidate.item, candidate.self_type.clone())).collect();
        items.extend(trait_reads.iter().filter_map(|(read, self_type)| Some((read.implementation.and_then(|entry| self.own_item(entry, name)).unwrap_or(read.item), self_type.clone()))));
        if !self.candidates_agree(expr, receiver, name, &items) {
            return Some(AssociatedLookup::Refused);
        }
        for (item, _) in &items {
            self.reach(*item);
        }
        let first = items.first()?.0;
        let trait_reads = trait_reads.into_iter().map(|(read, _)| read).collect();
        self.state.result.inherent_dispatches.insert(expr, InherentDispatch { receiver: receiver.clone(), name: name.text.to_string(), candidates, trait_reads });
        Some(AssociatedLookup::Inherent(first))
    }

    /// The `impl`s written for the struct or enum `owner`, trait `impl`s when `traits`, else inherent ones, each with the type
    /// it is written for.
    fn implementations_of(&mut self, owner: DeclarationId, traits: bool) -> Vec<(DeclarationId, CheckedType)> {
        let design = self.state.design;
        let mut found = Vec::new();
        for index in 0..design.declaration_count() {
            let entry = DeclarationId(index as u32);
            let DeclarationKind::Impl(data) = &design.declaration_data(entry).kind else { continue };
            if data.trait_.is_some() != traits {
                continue;
            }
            let Some(self_type) = self.lower_type_quietly(data.self_value_type) else { continue };
            if matches!(&self_type, CheckedType::Struct(written) | CheckedType::Enum(written) if written.declaration == owner) {
                found.push((entry, self_type));
            }
        }
        found
    }

    /// Rank 2 of `Self::k` read through `receiver`, a type of `owner` (§3.7.8): each trait `impl` for the type whose trait
    /// declares `k`, as the read through it, with the type the `impl` is written for.
    fn trait_reads_of(&mut self, owner: DeclarationId, receiver: &CheckedType, name: AssociatedName<'_>) -> Vec<(AssociatedRead, CheckedType)> {
        self.implementations_of(owner, true)
            .into_iter()
            .filter_map(|(entry, self_type)| {
                let trait_declaration = self.state.traits.trait_of_impl(entry)?;
                let item = self.state.traits.item(trait_declaration, name.text)?;
                Some((AssociatedRead { item, receiver: receiver.clone(), arguments: TraitArguments::default(), implementation: Some(entry) }, self_type))
            })
            .collect()
    }

    /// Whether every item of `items` (each with the type its `impl` is written for) has the signature of the first, by which
    /// the use `Self::k` at `expr` was typed: as many parameters (else `E0141`), and the same parameter and
    /// result types, `Self` read as `receiver` (else `E0180`). A type written over an `impl`'s own parameters is compared by
    /// the instance that chooses it, never here.
    fn candidates_agree(&mut self, expr: BodyExpressionId, receiver: &CheckedType, name: AssociatedName<'_>, items: &[(DeclarationId, CheckedType)]) -> bool {
        let Some(((first, first_self), rest)) = items.split_first() else { return true };
        let Some(typed) = self.candidate_signature(*first, first_self, receiver) else { return true };
        for (item, self_type) in rest {
            let Some(other) = self.candidate_signature(*item, self_type, receiver) else { continue };
            let (code, message) = if other.0.len() != typed.0.len() {
                ("E0141", format!("the `{}` of the `impl` for {} takes {} parameters, and `Self::{}` is typed by the one of the `impl` for {}, which takes {} (§3.2.4)", name.text, self_type.name(self.state.design), other.0.len(), name.text, first_self.name(self.state.design), typed.0.len()))
            } else if typed.0.iter().chain([&typed.1]).zip(other.0.iter().chain([&other.1])).any(|(wanted, found)| !wanted.has_param() && !found.has_param() && wanted != found) {
                ("E0180", format!("the `{}` of the `impl` for {} has another signature than the one of the `impl` for {} that `Self::{}` is typed by (§3.7.8)", name.text, self_type.name(self.state.design), first_self.name(self.state.design), name.text))
            } else {
                continue;
            };
            let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
            self.coded(file, code, span, message, "an instance of `Self` reaches an item of another signature");
            return false;
        }
        true
    }

    /// The parameter types and the result of the function `item`, or the type of the constant `item`, written in an `impl` for
    /// `self_type`, that type read as `receiver`; `None` for one whose signature the check refused.
    fn candidate_signature(&mut self, item: DeclarationId, self_type: &CheckedType, receiver: &CheckedType) -> Option<(Vec<CheckedType>, CheckedType)> {
        let (params, result) = match &self.state.design.declaration_data(item).kind {
            DeclarationKind::Const(data) => (Vec::new(), self.lower_type_quietly(data.value_type)?),
            _ => self.declared_signature(item)?,
        };
        let as_receiver = |ty: CheckedType| if &ty == self_type { receiver.clone() } else { ty };
        Some((params.into_iter().map(as_receiver).collect(), as_receiver(result)))
    }

    /// `G::k` at `expr`, the owner `G` written with no arguments though its type has parameters: `E0181` when two inherent
    /// `impl`s write `k` (their arguments tell them apart, and none are written), else `None`, the one `impl` as named.
    fn inherent_item_with_no_arguments(&mut self, expr: BodyExpressionId, owner_type: &CheckedType, name: AssociatedName<'_>) -> Option<AssociatedLookup> {
        let design = self.state.design;
        let (CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) = owner_type else { return None };
        if !nominal.arguments.is_empty() || GenericSignature::of(design, nominal.declaration).parameters().is_empty() {
            return None;
        }
        let inherent = self.inherent_writers(expr, owner_type, name);
        if inherent < 2 {
            return None;
        }
        let (file, span) = (self.file_of_expression(expr), design.expression_node(expr).span);
        let message = format!("{} inherent `impl`s of {} write `{}`, and no arguments written on it choose one (§3.7.8)", inherent, owner_type.name(design), name.text);
        self.coded(file, "E0181", span, message, "write the type's arguments on its name");
        Some(AssociatedLookup::Refused)
    }

    /// How many `impl`s of `owner_type`, inherent and of traits, give the item `name`, as the path `expr` sees them.
    fn method_writers(&mut self, expr: BodyExpressionId, owner_type: &CheckedType, name: AssociatedName<'_>) -> usize {
        let design = self.state.design;
        let calling_crate = self.state.lookup.crate_of(design.expression_node(expr).owner);
        let entries = BoundCheck::new(self).member_entries(owner_type, name, calling_crate);
        entries.iter().filter(|(entry, _)| matches!(design.declaration_data(*entry).kind, DeclarationKind::Impl(_))).count()
    }

    /// How many inherent `impl`s of `owner_type` write the item `name`, as the path `expr` sees them.
    fn inherent_writers(&mut self, expr: BodyExpressionId, owner_type: &CheckedType, name: AssociatedName<'_>) -> usize {
        let design = self.state.design;
        let calling_crate = self.state.lookup.crate_of(design.expression_node(expr).owner);
        let entries = BoundCheck::new(self).member_entries(owner_type, name, calling_crate);
        entries.iter().filter(|(entry, _)| self.state.traits.trait_of_impl(*entry).is_none() && matches!(design.declaration_data(*entry).kind, DeclarationKind::Impl(_))).count()
    }

    /// The item `name` the inherent `impl`s of `receiver` give, when they give one: rank 1 of the lookup.
    fn inherent_item(&mut self, receiver: &CheckedType, expr: BodyExpressionId, name: AssociatedName<'_>) -> Option<DeclarationId> {
        let calling_crate = self.state.lookup.crate_of(self.state.design.expression_node(expr).owner);
        let entries = BoundCheck::new(self).member_entries(receiver, name, calling_crate);
        entries.first().filter(|(entry, _)| self.state.traits.trait_of_impl(*entry).is_none() && matches!(self.state.design.declaration_data(*entry).kind, DeclarationKind::Impl(_))).map(|(_, item)| *item)
    }

    /// `W::NAME` at `expr`, `parameter` a type parameter or a trait's own `Self`: the item of the trait that bounds it, or of a
    /// supertrait with the arguments its clause gives under the bound's, as a method through the bound is found.
    fn item_through_bounds(&mut self, expr: BodyExpressionId, parameter: DeclarationId, name: AssociatedName<'_>, arguments: &[BodyArgument]) -> AssociatedLookup {
        let candidates = self.generics().trait_member_candidates(parameter, name);
        self.one_bound_candidate(expr, &CheckedType::Param(parameter), name, arguments, candidates)
    }

    /// The one of the candidates `candidates` (each the item of a trait with the arguments its bound gives it) that `expr` reaches
    /// through `receiver`, dispatched by those arguments in the instance, once a call's arguments `arguments` narrowed them; two are
    /// `E0164` naming each trait with its arguments, none is no item of a trait.
    fn one_bound_candidate(&mut self, expr: BodyExpressionId, receiver: &CheckedType, name: AssociatedName<'_>, arguments: &[BodyArgument], candidates: Vec<(DeclarationId, Option<TraitArguments>)>) -> AssociatedLookup {
        let reads: Vec<AssociatedRead> = candidates.into_iter().map(|(item, arguments)| AssociatedRead { item, receiver: receiver.clone(), arguments: arguments.unwrap_or_default(), implementation: None }).collect();
        let (mut reads, taken) = self.narrowed(reads, name, arguments);
        if reads.len() > 1 {
            let design = self.state.design;
            let named: Vec<String> = reads.iter().map(|read| {
                let owner = design.declaration_data(read.item).parent.and_then(|parent| design.declaration_data(parent).name.as_ref()).map_or_else(|| "a trait".to_string(), |written| written.text.clone());
                match read.arguments.values.as_slice() {
                    [] => owner,
                    values => format!("{owner}<{}>", values.iter().map(|value| value.name(design)).collect::<Vec<_>>().join(", ")),
                }
            }).collect();
            let help = format!("bound the type by one use of each trait that gives the {}", Self::noun(name));
            self.report_not_narrowed(expr, receiver, name.text, &named, taken, &help);
            return AssociatedLookup::Refused;
        }
        reads.pop().into()
    }

    /// `S::NAME` at `expr` through the named type `owner_type`: the ranks of the lookup on that type. Rank 1 is read as it is
    /// named; one `impl` of a trait in rank 2, once a call's arguments `arguments` narrowed them, is the read's; two are `E0164`,
    /// naming each `impl` by its trait's arguments.
    pub(super) fn item_through_type(&mut self, expr: BodyExpressionId, owner_type: &CheckedType, name: AssociatedName<'_>, arguments: &[BodyArgument]) -> AssociatedLookup {
        if let Some(item) = self.inherent_item(owner_type, expr, name) {
            return AssociatedLookup::Inherent(item);
        }
        let calling_crate = self.state.lookup.crate_of(self.state.design.expression_node(expr).owner);
        let entries = BoundCheck::new(self).member_entries(owner_type, name, calling_crate);
        let reads: Vec<AssociatedRead> = entries.iter().filter_map(|(entry, item)| {
            let trait_declaration = self.state.traits.trait_of_impl(*entry)?;
            let declared = self.state.traits.item(trait_declaration, name.text).unwrap_or(*item);
            Some(AssociatedRead { item: declared, receiver: owner_type.clone(), arguments: TraitArguments::default(), implementation: Some(*entry) })
        }).collect();
        let (mut reads, taken) = self.narrowed(reads, name, arguments);
        if reads.len() > 1 {
            let named: Vec<String> = reads.iter().filter_map(|read| Some((read.implementation?, self.trait_declaring(read.item)?))).collect::<Vec<_>>().into_iter().map(|(entry, trait_declaration)| self.implementation_name(entry, trait_declaration, owner_type)).collect();
            let help = format!("{} it through a bound that writes the trait's arguments (`X: Tr<..>`) to select one", Self::action(name));
            self.report_not_narrowed(expr, owner_type, name.text, &named, taken, &help);
            return AssociatedLookup::Refused;
        }
        reads.pop().into()
    }

    /// `Tr::NAME` or `Tr::f(..)` at `expr`, a trait's item reached through the trait: no type is written for `Self`. A call
    /// `call` of the function `item` takes its `Self` from the type its position expects of the call's result (§1.4.4: `Q` of
    /// `let q: Q = Default::default()`, `u8` of `Repr::decode(l)` where an `Option<u8>` is expected, `T` where a `T: Default`
    /// is wanted), and is then looked up through that type as `Q::f(..)` or `T::f(..)` is. A constant, or a call no expected
    /// type fixes `Self` for, names no type for `Self` (`E0181`): it is reached through a type, `T::NAME`, `T::f(..)`.
    fn item_through_no_type(&mut self, expr: BodyExpressionId, call: Option<BodyExpressionId>, item: DeclarationId, name: AssociatedName<'_>, arguments: &[BodyArgument]) -> AssociatedLookup {
        if name.kind == AssociatedKind::Function
            && let Some(call) = call
            && let Some(own) = self.self_of_expected_type(call, item)
        {
            return match own {
                CheckedType::Param(parameter) => self.item_through_bounds(expr, parameter, name, arguments),
                own => match self.item_through_type(expr, &own, name, arguments) {
                    AssociatedLookup::AsNamed => match self.derived_read(item, &own) {
                        Some(read) => AssociatedLookup::Read(read),
                        None => self.unimplemented_for_expected(call, &own, item),
                    },
                    found => found,
                },
            };
        }
        // the type written for this position was refused already: its call has no `Self` to read, and says nothing more
        if call.is_some_and(|call| self.state.values.refused_positions.contains(&call)) {
            return AssociatedLookup::Refused;
        }
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let written = match name.kind {
            AssociatedKind::Constant => format!("T::{}", name.text),
            AssociatedKind::Function => format!("T::{}(..)", name.text),
        };
        let message = format!("`{}` is {} through a trait, which names no type for `Self`: {} it through a type that implements the trait, `{written}` (§3.7.1)", name.text, Self::action_done(name), Self::action(name));
        self.coded(file, "E0181", span, message, "no type for `Self`");
        AssociatedLookup::Refused
    }

    /// `E0187` at the call `call` of the trait function `item` through its trait, whose `Self` the type expected of it gives as
    /// `own`, which does not implement the trait (`let x: f64 = Default::default()`, H.8 rule 4): named by that type and the trait.
    fn unimplemented_for_expected(&mut self, call: BodyExpressionId, own: &CheckedType, item: DeclarationId) -> AssociatedLookup {
        let design = self.state.design;
        let (file, span) = (self.file_of_expression(call), design.expression_node(call).span);
        let trait_name = self.trait_declaring(item).and_then(|declaration| design.declaration_data(declaration).name.as_ref()).map_or_else(|| "its trait".to_string(), |name| format!("`{}`", name.text));
        let message = format!("`{}` does not implement {trait_name}, which the type expected here gives `Self` (§1.4.4, §3.7.8)", own.name(design));
        self.coded(file, "E0187", span, message, "a type that does not implement the trait");
        AssociatedLookup::Refused
    }

    /// The `Self` the type the position expects of the call `call` gives the trait function `function`'s declared result, by
    /// inference over the trait's `Self` alone; `None` when no type is expected or the result does not fix `Self`. The expected
    /// type stays recorded for the call, so a generic `impl` chosen through `Self` reads its own parameters from it.
    fn self_of_expected_type(&mut self, call: BodyExpressionId, function: DeclarationId) -> Option<CheckedType> {
        let trait_declaration = self.trait_declaring(function)?;
        let (_, result) = self.declared_signature(function)?;
        let expected = self.state.values.take_expected_call_type(call)?;
        let signature = GenericSignature::trait_self(self.state.design, trait_declaration);
        let mut inference = Inference::new(&signature);
        inference.unify(&result, &expected);
        let found = inference.found().get(trait_declaration).cloned();
        self.state.values.restore_expected_call_type(call, expected);
        match found {
            Some(GenericValue::Type(own)) => Some(own),
            _ => None,
        }
    }

    /// Of the candidates `reads`, those whose parameters take a call's arguments `arguments` (as an operator's right operand picks
    /// among the `impl`s of one trait, §3.7.8), with `true` when one does, or several and which does turns on a width nothing
    /// fixes; all of them with `false` otherwise, and always for a constant or a call without arguments.
    fn narrowed(&mut self, reads: Vec<AssociatedRead>, name: AssociatedName<'_>, arguments: &[BodyArgument]) -> (Vec<AssociatedRead>, bool) {
        if reads.len() < 2 || name.kind != AssociatedKind::Function || arguments.is_empty() {
            return (reads, false);
        }
        let given: Option<Vec<CheckedType>> = arguments.iter().map(|argument| self.infer(argument.value)).collect();
        let Some(given) = given else { return (reads, false) };
        let taking: Vec<bool> = reads.iter().map(|read| self.takes_arguments(read, &given)).collect();
        let taken: Vec<AssociatedRead> = reads.iter().zip(&taking).filter(|(_, taken)| **taken).map(|(read, _)| read.clone()).collect();
        match taken.len() {
            0 => (reads, false),
            1 => (taken, true),
            count => {
                let open = self.turns_on_open_widths(&given, count, |this, reading| taken.iter().filter(|read| this.takes_arguments(read, reading)).count());
                if open { (taken, true) } else { (reads, false) }
            }
        }
    }

    /// Two or more candidates `named` of `name` on `receiver` that the call `expr` did not narrow to one: `E0181` when each takes
    /// the call's arguments (`taken`: nothing fixes the type the choice turns on, §1.4.4), else `E0164` with `help` (§3.7.8).
    fn report_not_narrowed(&mut self, expr: BodyExpressionId, receiver: &CheckedType, name: &str, named: &[String], taken: bool, help: &str) {
        if taken {
            self.report_taken_by_several(expr, receiver, name, named);
        } else {
            self.report_ambiguous(expr, receiver, name, named, help);
        }
    }

    /// Whether the function the candidate `read` calls takes arguments of the types `given`: the function its `impl` writes, or
    /// the trait's as `read` reads it, with the parameters of a generic `impl` read from the arguments (`impl<const N: usize>
    /// From<UInt<N>> for Logic<N>` takes a `u4`).
    fn takes_arguments(&mut self, read: &AssociatedRead, given: &[CheckedType]) -> bool {
        let name = self.state.design.declaration_data(read.item).name.as_ref().map(|written| written.text.clone()).unwrap_or_default();
        let own = read.implementation.and_then(|entry| self.own_item(entry, AssociatedName::function(&name)));
        let params = match own {
            Some(function) => self.declared_signature(function).map(|(params, _)| params),
            None => self.associated_signature(read).map(|(params, _)| params),
        };
        let Some(params) = params.filter(|params| params.len() >= given.len()) else { return false };
        let Some(entry) = read.implementation.filter(|entry| self.state.design.declaration_data(*entry).generics_span.is_some()) else {
            return given.iter().zip(&params).all(|(given, wanted)| given.fits(wanted));
        };
        let signature = self.generics().generic_signature(entry);
        let mut inference = Inference::new(&signature);
        given.iter().zip(&params).for_each(|(given, wanted)| inference.unify(wanted, given));
        given.iter().zip(&params).all(|(given, wanted)| given.fits(&inference.found().apply(wanted)))
    }

    /// The parameters and the result of the function `read` names, as its trait declares them with `Self` the type it is read
    /// through and the trait's parameters the arguments the read gives it (the `impl`'s header, for a read that names its
    /// `impl`). `None` after a diagnostic of the declaration.
    fn associated_signature(&mut self, read: &AssociatedRead) -> Option<(Vec<CheckedType>, CheckedType)> {
        let trait_declaration = self.trait_declaring(read.item)?;
        let values = match read.implementation {
            Some(entry) => BoundCheck::new(self).impl_header(entry, trait_declaration, &read.receiver).map_or_else(Vec::new, |(_, header)| header),
            None => read.arguments.values.clone(),
        };
        let (params, ret) = self.declared_signature(read.item)?;
        let mut substitution = Substitution::of(&self.generics().generic_signature(trait_declaration), &values);
        substitution.bind(trait_declaration, GenericValue::Type(read.receiver.clone()));
        let params = params.iter().map(|param| {
            let param = self.generics().substitute(&substitution, param);
            self.settle_repr_width(trait_declaration, &read.receiver, param)
        }).collect();
        let ret = self.generics().substitute(&substitution, &ret);
        let ret = self.settle_repr_width(trait_declaration, &read.receiver, ret);
        Some((params, ret))
    }

    /// The signature `params` and `ret` of a read through an `impl` with parameters of its own (`impl<T> A<T> for S`), those the
    /// call's arguments give read from them (`S::q(2.0)` makes `T` an `f64`): each argument's type against its parameter by the one
    /// comparison, as a generic function's are (§3.8.5). The read then carries the `impl`'s header under what was found, for the
    /// instance to choose by. A signature the `impl` leaves no parameter free in is unchanged.
    fn settle_implementation_parameters(&mut self, mut read: AssociatedRead, params: Vec<CheckedType>, ret: CheckedType, args: &[BodyArgument]) -> (Vec<CheckedType>, CheckedType, AssociatedRead) {
        let Some(entry) = read.implementation else { return (params, ret, read) };
        let signature = self.generics().generic_signature(entry);
        if signature.parameters().is_empty() || args.len() != params.len() {
            return (params, ret, read);
        }
        let mut inference = Inference::new(&signature);
        for (parameter, argument) in params.iter().zip(args) {
            if let Some(given) = self.generics().argument_type(parameter, argument.value) {
                inference.unify(parameter, &given);
            }
        }
        let found = inference.found().clone();
        if let Some(header) = self.state.result.impl_headers.get(&entry) {
            read.arguments.values = header.trait_arguments.iter().map(|value| found.apply_value(value)).collect();
        }
        (params.iter().map(|parameter| self.generics().substitute(&found, parameter)).collect(), self.generics().substitute(&found, &ret), read)
    }

    /// What the item `name` names, in a diagnostic: `constant` or `function`.
    fn noun(name: AssociatedName<'_>) -> &'static str {
        match name.kind {
            AssociatedKind::Constant => "constant",
            AssociatedKind::Function => "function",
        }
    }

    /// How the item `name` is used, in a diagnostic: `read` or `call`.
    fn action(name: AssociatedName<'_>) -> &'static str {
        match name.kind {
            AssociatedKind::Constant => "read",
            AssociatedKind::Function => "call",
        }
    }

    /// How the item `name` was used, in a diagnostic: `read` or `called`.
    fn action_done(name: AssociatedName<'_>) -> &'static str {
        match name.kind {
            AssociatedKind::Constant => "read",
            AssociatedKind::Function => "called",
        }
    }

    /// The `impl` `entry` of the trait `trait_declaration` for `owner_type`, named by the trait and the arguments its header gives
    /// it (`A<2, u8>`).
    fn implementation_name(&mut self, entry: DeclarationId, trait_declaration: DeclarationId, owner_type: &CheckedType) -> String {
        let design = self.state.design;
        let named = design.declaration_data(trait_declaration).name.as_ref().map_or_else(|| "a trait".to_string(), |written| written.text.clone());
        match BoundCheck::new(self).impl_header(entry, trait_declaration, owner_type).map(|(_, arguments)| arguments.iter().map(|value| value.name(design)).collect::<Vec<_>>()) {
            Some(arguments) if !arguments.is_empty() => format!("{named}<{}>", arguments.join(", ")),
            _ => named,
        }
    }

    /// The trait that declares the item `item`, when a trait does.
    fn trait_declaring(&self, item: DeclarationId) -> Option<DeclarationId> {
        let design = self.state.design;
        design.declaration_data(item).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, DeclarationKind::Trait(_)))
    }

    /// The `impl` or the trait the expression `expr` is written in, through the items around it.
    pub(super) fn enclosing_impl_or_trait(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let design = self.state.design;
        let mut at = Some(design.expression_node(expr).owner);
        while let Some(declaration) = at {
            if matches!(design.declaration_data(declaration).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)) {
                return Some(declaration);
            }
            at = design.declaration_data(declaration).parent;
        }
        None
    }
}
