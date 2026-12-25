//! Static dispatch through a bound in the constant evaluator (§3.7.8, §3.1.4): `n.vth()` of a parameter `N: Mosfet` runs
//! the `impl` of the concrete type the instance being evaluated names, or the trait's own default body; a trait's constant
//! read through a type (`W::GIVEN`) is dispatched the same way.

use super::{ConstEval, ConstFault};
use piperine_ir::TypeConstant;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem};
use super::CompositeKind;
use crate::types::{AnyArgument, ArgumentMatch, AssociatedRead, Callee, CalleeMethod, ConstTerm, GenericBound, GenericSignature, GenericValue, InherentDispatch, IntrinsicBinding, Length, MatchContext, Substitution, CheckedType, Types};

impl ConstEval<'_, '_> {
    /// The type whose default the call `expr` reads in this instance, when it calls `Default::default` through a type
    /// (`S::default()`, `T::default()`, or `Default::default()` where an `S` or a `T` is expected): the type the check recorded,
    /// read under the instance's substitution, whose default `default_of_type` builds (H.8 rule 4). `None` for any other call,
    /// and while the type is still a parameter.
    pub(in crate::elaboration) fn default_read(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        let BodyExpressionKind::Call { callee, .. } = &self.design.expression_node(expr).kind else { return None };
        let read = self.types.associated_read(*callee)?;
        if self.design.language_items().item(read.item) != Some(LanguageItem::DefaultFunction) {
            return None;
        }
        match self.substitution.folded_value(self.types, &GenericValue::Type(read.receiver.clone())) {
            GenericValue::Type(CheckedType::Param(_)) => None,
            GenericValue::Type(own) => Some(own),
            _ => None,
        }
    }

    /// The `default` the written `impl Default` of `own` gives, dispatched as every trait item through a type is (`chosen_impl`),
    /// with what its body reads its parameters as. `None` when no `impl` of `Default` is written for `own`: its default is then
    /// built from its parts.
    pub(in crate::elaboration) fn written_default(&self, own: &CheckedType) -> Option<AssociatedItem> {
        self.written_item(LanguageItem::DefaultFunction, own)
    }

    /// The `omitted` the `impl Omittable` of `own` gives (§3.2.2), dispatched as [`Self::written_default`]. `None` when `own` does not
    /// implement `Omittable`: a param or a parameter of it is required.
    pub(in crate::elaboration) fn omitted(&self, own: &CheckedType) -> Option<AssociatedItem> {
        self.written_item(LanguageItem::OmittableOmitted, own)
    }

    /// What a `sum` of elements of type `own` runs where `own` is no number (H.7 rule 9): the written `add` and the written
    /// `ZERO` it starts from. `None` when either is not written.
    pub(in crate::elaboration) fn written_sum(&self, own: &CheckedType) -> Option<(AssociatedItem, AssociatedItem)> {
        let add = self.written_item(LanguageItem::AddFunction, own).filter(|add| !self.is_intrinsic_function(add.item))?;
        Some((add, self.written_item(LanguageItem::ZeroConstant, own)?))
    }

    /// The function of the library trait function `function` (`default`, `eq`) that a written `impl` of the trait gives `own`,
    /// dispatched as every trait item through a type is (`chosen_impl`), with what its body reads its parameters as. `None` when no
    /// `impl` is written for `own`, or the one that is leaves the function to the trait's own default. The `impl` is the plain one the
    /// bound `T: Tr` asks: `impl PartialEq<u8> for S` compares no two `S`.
    pub(in crate::elaboration) fn written_item(&self, function: LanguageItem, own: &CheckedType) -> Option<AssociatedItem> {
        let item = self.design.language_items().declaration(function)?;
        let trait_decl = self.design.declaration_data(item).parent?;
        let of_itself = || GenericValue::Type(own.clone());
        let wanted = match function {
            LanguageItem::EqualFunction => vec![of_itself(), GenericValue::Type(CheckedType::Bool)],
            LanguageItem::AddFunction => vec![of_itself(), of_itself()],
            _ => Vec::new(),
        };
        let (chosen, found) = self.chosen_impl(trait_decl, own, &wanted, None)?;
        let found = self.completed_bindings(chosen, found);
        let name = self.design.declaration_data(item).name.as_ref()?.text.clone();
        let written = self.item_of(chosen, item, &name).filter(|written| *written != item)?;
        Some(AssociatedItem { item: written, substitution: found })
    }

    /// The default of `own` (H.8 rule 4): the `default` of its written `impl Default` (std's for an `Option`); else `()`
    /// for the unit type, and the default of each part, through the part's own `impl`, for a tuple, an array and a struct that
    /// derives `Default`. `None` for a type that has no default. This is the one place that builds the value: the call of
    /// `default` a constant reads gives `at`, where its faults are said, and what a carrier starts at (`default_tree`) none,
    /// so a written `default` says them at the value its body returns.
    pub(super) fn default_of_type(&mut self, at: Option<BodyExpressionId>, own: &CheckedType) -> Result<Option<TypeConstant>, ConstFault> {
        if let Some(written) = self.written_default(own) {
            let Some(expr) = at.or_else(|| self.returned_expression(written.item)) else { return Err(ConstFault::NoValue { declaration: written.item }) };
            let outer = self.set_substitution(written.substitution);
            let result = self.apply_function(expr, written.item, Vec::new());
            self.set_substitution(outer);
            return result.map(Some);
        }
        match own {
            // `()` is a tuple of no item, as its value is written (H.8 rule 4)
            CheckedType::Unit => Ok(Some(self.make(CompositeKind::Tuple, Vec::new()))),
            CheckedType::Tuple(items) => Ok(self.default_of_types(at, items)?.map(|parts| self.make(CompositeKind::Tuple, parts))),
            CheckedType::Array(element, Length::Fixed(count)) => {
                let count = match at {
                    Some(expr) => Self::array_count(expr, u128::from(*count))?,
                    None => match usize::try_from(*count) {
                        Ok(count) => count,
                        Err(_) => return Ok(None),
                    },
                };
                Ok(self.default_of_type(at, element)?.map(|part| self.make(CompositeKind::Array, vec![part; count])))
            }
            CheckedType::Struct(nominal) if self.types.derives(nominal.declaration, LanguageItem::Default) => {
                let fields: Vec<CheckedType> = self.types.instance_fields(nominal.declaration, nominal).into_iter().map(|field| field.value_type).collect();
                Ok(self.default_of_types(at, &fields)?.map(|parts| self.make(CompositeKind::Struct, parts)))
            }
            _ => Ok(None),
        }
    }

    /// The default of each of `types`, in order; `None` when one of them has none.
    fn default_of_types(&mut self, at: Option<BodyExpressionId>, types: &[CheckedType]) -> Result<Option<Vec<TypeConstant>>, ConstFault> {
        let mut parts = Vec::with_capacity(types.len());
        for own in types {
            let Some(part) = self.default_of_type(at, own)? else { return Ok(None) };
            parts.push(part);
        }
        Ok(Some(parts))
    }

    /// The expression the last statement of the function `function` writes, its value.
    fn returned_expression(&self, function: DeclarationId) -> Option<BodyExpressionId> {
        let DeclarationKind::Fn(written) = &self.design.declaration_data(function).kind else { return None };
        let last = *written.body.as_ref()?.statements.last()?;
        match self.design.statement_node(last).kind {
            crate::pom::BodyStatementKind::Expression { expression, .. } => Some(expression),
            _ => None,
        }
    }

    /// The item that runs for the call `expr` of the trait function `item` through a bound, on a receiver of type `receiver`:
    /// of the `impl`s of the trait that apply to the type, the first whose arguments fit those the bound gives the trait, by
    /// the one comparison of generic arguments (`C: Convert<f64>` picks `impl Convert<f64> for Cell`, not `impl Convert<u8>
    /// for Cell`; `X: A<3, u8>` picks `impl<T> A<3, T> for S`, not `impl A<2, u8> for S`); the trait's own body when that
    /// `impl` leaves the function out and the trait gives one.
    pub(in crate::elaboration) fn bound_implementation(&mut self, expr: BodyExpressionId, item: DeclarationId, receiver: &CheckedType) -> Option<DeclarationId> {
        let wanted: Vec<GenericValue> = self.types.bound_arguments(expr).to_vec();
        let trait_decl = self.design.declaration_data(item).parent?;
        let name = self.design.declaration_data(item).name.as_ref()?.text.clone();
        let (chosen, _) = self.chosen_impl(trait_decl, receiver, &wanted, self.types.bound_supertraits(expr))?;
        self.item_of(chosen, item, &name)
    }

    /// The row of the engine the call `expr` runs in this instance: the one the check recorded, or, for a call through a bound
    /// (`r.rev()` with `T: Reversible<u8>`), the one the function of the chosen `impl` is. `None` for a call of a function with
    /// a body, an operator and a built-in read.
    pub(in crate::elaboration) fn called_row(&mut self, expr: BodyExpressionId) -> Option<CalleeMethod> {
        if let Some(row) = self.types.method(expr) {
            return Some(row);
        }
        let Some(Callee::Bound { item }) = self.types.callee(expr) else { return None };
        let receiver = self.typed(*self.design.called_operands(expr).first()?)?;
        let function = self.bound_implementation(expr, item, &receiver)?;
        self.design.language_items().item(function).and_then(IntrinsicBinding::method)
    }

    /// The arguments of the generic `impl` the call `expr` through a bound runs on a receiver of type `receiver`, by its
    /// parameters in order: what the receiver fixes and what the comparison with the bound's arguments bound (`T = u8` of
    /// `impl<T> A<3, T> for S` met through `X: A<3, u8>`). `None` for any other call, or when one parameter is left open.
    pub(in crate::elaboration) fn bound_impl_arguments(&self, expr: BodyExpressionId, receiver: &CheckedType) -> Option<Vec<GenericValue>> {
        let Some(Callee::Bound { item }) = self.types.callee(expr) else { return None };
        let trait_decl = self.design.declaration_data(item).parent?;
        let (chosen, found) = self.chosen_impl(trait_decl, receiver, self.types.bound_arguments(expr), self.types.bound_supertraits(expr))?;
        GenericSignature::of(self.design, chosen).parameters().iter().map(|parameter| found.get(parameter.declaration).cloned()).collect()
    }

    /// The arguments of the trait `trait_decl` that the `impl` the call `expr` runs on `receiver` gives it, read under what the
    /// comparison bound its parameters to: the trait's own parameters in a default body that call runs (`impl A<3, u8>` gives
    /// `[3, u8]`). Empty when no `impl` is chosen or the check read no header for it.
    pub(in crate::elaboration) fn trait_arguments_of_call(&self, expr: BodyExpressionId, trait_decl: DeclarationId, receiver: &CheckedType) -> Vec<GenericValue> {
        let Some((chosen, found)) = self.chosen_impl(trait_decl, receiver, self.types.bound_arguments(expr), self.types.bound_supertraits(expr)) else { return Vec::new() };
        self.types.impl_header(chosen).map_or_else(Vec::new, |header| header.trait_arguments.iter().map(|value| found.folded_value(self.types, value)).collect())
    }

    /// The item the path `expr` reaches through a type runs in this instance: the constant a read of a trait's constant reads,
    /// or the function a call of a trait's function with no `self` calls, the two dispatched alike (§3.7.1, §3.7.8). The
    /// receiver and the trait's arguments the check recorded, read under the instance's substitution, choose the one `impl` of
    /// the trait whose header fits them (or the `impl` the check chose); its own item runs with its parameters bound, else the
    /// trait's default with `Self` the receiver and the trait's parameters the `impl`'s arguments. `Ok(None)` when `expr` is no
    /// such path. The check proved one `impl` fits by the same comparison, so none, or a receiver still a parameter, is an
    /// internal error (`P0004`), never another `impl`'s item.
    pub(in crate::elaboration) fn associated_item(&self, expr: BodyExpressionId) -> Result<Option<AssociatedItem>, ConstFault> {
        if let Some(dispatch) = self.types.inherent_dispatch(expr) {
            return self.inherent_item_of_instance(expr, dispatch).map(Some);
        }
        // `u8::MAX`: the constant of an inherent `impl`, with what the primitive type gives the `impl`'s parameters
        // what the read gives the `impl`'s parameters is read in this instance: `N` of `UInt::<N>::MAX` in a function generic over `N`
        if let Some(inherent) = self.types.inherent_constant(expr) {
            let mut substitution = Substitution::new();
            for (parameter, value) in inherent.bindings.entries() {
                substitution.bind(parameter, self.substitution.folded_value(self.types, value));
            }
            return Ok(Some(AssociatedItem { item: inherent.item, substitution }));
        }
        let Some(read) = self.types.associated_read(expr) else { return Ok(None) };
        self.item_of_read(expr, read).map(Some)
    }

    /// The item the trait item read `read` at `expr` reaches in this instance (`associated_item`).
    fn item_of_read(&self, expr: BodyExpressionId, read: &AssociatedRead) -> Result<AssociatedItem, ConstFault> {
        let missed = |what: &str| ConstFault::Internal { expression: expr, what: format!("the trait item reached here {what}") };
        let receiver = match self.substitution.folded_value(self.types, &GenericValue::Type(read.receiver.clone())) {
            GenericValue::Type(CheckedType::Param(_)) => return Err(missed("has no type for `Self` in this instance")),
            GenericValue::Type(receiver) => receiver,
            _ => return Err(missed("is read through no type")),
        };
        let trait_decl = self.design.declaration_data(read.item).parent.filter(|parent| matches!(self.design.declaration_data(*parent).kind, DeclarationKind::Trait(_))).ok_or_else(|| missed("is of no trait"))?;
        let (chosen, found) = match read.implementation {
            // a read through an `impl` with parameters of its own carries its header as the call's arguments gave them
            Some(entry) if !read.arguments.values.is_empty() => {
                let wanted: Vec<GenericValue> = read.arguments.values.iter().map(|value| self.substitution.folded_value(self.types, value)).collect();
                (entry, self.header_fits(entry, &receiver, &wanted, &[]).unwrap_or_else(|| self.self_type_bindings(entry, &receiver)))
            }
            Some(entry) => (entry, self.self_type_bindings(entry, &receiver)),
            None => self.chosen_impl(trait_decl, &receiver, &read.arguments.values, Some(&read.arguments.through)).ok_or_else(|| missed("is given by no single `impl` of the type the check proved has one"))?,
        };
        let found = self.completed_bindings(chosen, found);
        let name = self.design.declaration_data(read.item).name.as_ref().map(|name| name.text.clone()).ok_or_else(|| missed("has no name"))?;
        let item = self.item_of(chosen, read.item, &name).ok_or_else(|| missed("has no body in its `impl` nor in its trait"))?;
        if item != read.item {
            return Ok(AssociatedItem { item, substitution: found });
        }
        // the trait's default, instantiated for the `impl` chosen
        let arguments: Vec<GenericValue> = self.types.impl_header(chosen).map_or_else(Vec::new, |header| header.trait_arguments.iter().map(|value| found.folded_value(self.types, value)).collect());
        let mut substitution = Substitution::of(&GenericSignature::of(self.design, trait_decl), &arguments);
        substitution.bind(trait_decl, GenericValue::Type(receiver));
        Ok(AssociatedItem { item, substitution })
    }

    /// The item of an inherent `impl` the path `expr` through `Self` reads in this instance (`Self::k()` in `impl<T> G<T>`): the
    /// one `impl` of `dispatch` whose self type the instance's `Self` fits (§3.7.8). None is `E0161`, `Self` having no item of
    /// that name for these arguments; the self types of two inherent `impl`s never overlap, so two is an internal error.
    fn inherent_item_of_instance(&self, expr: BodyExpressionId, dispatch: &InherentDispatch) -> Result<AssociatedItem, ConstFault> {
        let receiver = match self.substitution.folded_value(self.types, &GenericValue::Type(dispatch.receiver.clone())) {
            GenericValue::Type(receiver) if !receiver.has_param() => receiver,
            _ => return Err(ConstFault::internal(expr, "the inherent item read through `Self` has no type for `Self` in this instance")),
        };
        let mut fitting = dispatch.candidates.iter().filter_map(|candidate| self.self_type_fits(candidate.entry, &candidate.self_type, &receiver).map(|found| (candidate, found)));
        let Some((chosen, found)) = fitting.next() else { return self.trait_item_of_instance(expr, dispatch, &receiver) };
        if fitting.next().is_some() {
            return Err(ConstFault::internal(expr, "two inherent `impl`s fit the instance's `Self`"));
        }
        Ok(AssociatedItem { item: chosen.item, substitution: self.completed_bindings(chosen.entry, found) })
    }

    /// Rank 2 of `Self::k` for an instance whose `Self`, `receiver`, no inherent `impl` of `dispatch` fits (§3.7.8): the item of
    /// the one trait `impl` for the type that `receiver` fits. None is `E0161`; two, of two traits, are `E0164`.
    fn trait_item_of_instance(&self, expr: BodyExpressionId, dispatch: &InherentDispatch, receiver: &CheckedType) -> Result<AssociatedItem, ConstFault> {
        let fitting: Vec<&AssociatedRead> = dispatch
            .trait_reads
            .iter()
            .filter(|read| read.implementation.and_then(|entry| Some((entry, self.types.impl_header(entry)?))).is_some_and(|(entry, header)| self.self_type_fits(entry, &header.self_type, receiver).is_some()))
            .collect();
        match fitting.as_slice() {
            [read] => self.item_of_read(expr, read),
            [] => {
                let message = format!("{} has no `impl` that writes `{}` (§3.7.8)", receiver.name(self.design), dispatch.name);
                Err(ConstFault::Coded { expression: expr, code: "E0161", message, label: "no such item for these arguments" })
            }
            _ => {
                let message = format!("`{}` on `{}` is given by {} trait `impl`s, all of one rank (§3.7.8)", dispatch.name, receiver.name(self.design), fitting.len());
                Err(ConstFault::Coded { expression: expr, code: "E0164", message, label: "read it through a bound that names the trait" })
            }
        }
    }

    /// What the parameters of the `impl` `entry`, written for `self_type`, are bound to when `receiver` fits that type by the
    /// one comparison (§3.7.6); `None` when it does not fit.
    fn self_type_fits(&self, entry: DeclarationId, self_type: &CheckedType, receiver: &CheckedType) -> Option<Substitution> {
        let signature = GenericSignature::of(self.design, entry);
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).collect();
        let mut context = AnyArgument::over(self.types);
        let mut matching = ArgumentMatch::new(free, &mut context);
        matching.learn(&signature, self_type, receiver);
        (matching.self_types(self_type, receiver) && matching.verdict().fits()).then(|| matching.found().clone())
    }

    /// What the `impl` `entry` binds its parameters to when its self type is met by `receiver`: those its self type fixes.
    /// Empty for anything with no header (a derive).
    pub(super) fn self_type_bindings(&self, entry: DeclarationId, receiver: &CheckedType) -> Substitution {
        let Some(header) = self.types.impl_header(entry) else { return Substitution::new() };
        let signature = GenericSignature::of(self.design, entry);
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).collect();
        let mut context = AnyArgument::over(self.types);
        let mut matching = ArgumentMatch::new(free, &mut context);
        matching.learn(&signature, &header.self_type, receiver);
        matching.found().clone()
    }

    /// The level count of `ty`, whose layout the `impl Repr` `entry` writes by hand (§2 rule 2): its `WIDTH`, what `ty` gives the
    /// parameters of the `impl` bound. `None` while the check did not type the constant.
    pub(crate) fn written_levels(&self, entry: DeclarationId, ty: &CheckedType) -> Option<u32> {
        let width = self.impls.library_item(entry, LanguageItem::ReprWidth)?;
        let DeclarationKind::Const(data) = &self.design.declaration_data(width).kind else { return None };
        u32::try_from(self.types.fold_with(data.value?, self.self_type_bindings(entry, ty).fold_values())?).ok()
    }

    /// `found` with each parameter of the `impl` `entry` it leaves open bound as the instance being evaluated binds it: a read
    /// written inside that `impl` sees the parameters the instance gives (`T` of `impl<T> A<3, T> for S`).
    fn completed_bindings(&self, entry: DeclarationId, mut found: Substitution) -> Substitution {
        for parameter in GenericSignature::of(self.design, entry).parameters() {
            if found.get(parameter.declaration).is_none()
                && let Some(value) = self.substitution.get(parameter.declaration)
            {
                found.bind(parameter.declaration, value.clone());
            }
        }
        found
    }

    /// Of the `impl`s of the trait `trait_decl` that apply to `receiver`, the one whose header fits the arguments `wanted` (read
    /// under the instance's substitution and the parameters of the supertrait clauses they were read through, `supertraits`,
    /// constants folded), with what the comparison bound its parameters to; a derive, which has no header, when none are wanted.
    fn chosen_impl(&self, trait_decl: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue], supertraits: Option<&Substitution>) -> Option<(DeclarationId, Substitution)> {
        let under = supertraits.map_or_else(|| self.substitution.clone(), |supertraits| self.under_supertraits(supertraits));
        let wanted: Vec<GenericValue> = wanted.iter().map(|value| under.folded_value(self.types, value)).collect();
        self.matching_impl(trait_decl, receiver, &wanted, &[])
    }

    /// The instance's substitution with each parameter of a trait whose supertrait clause was read (`supertraits`) bound to what it
    /// stands for there, folded under the instance: `M` read as `K` is `2` where the instance has `K = 2`, a chain of clauses
    /// settled one link at a time. A clause's own reading of a parameter wins over the instance's.
    fn under_supertraits(&self, supertraits: &Substitution) -> Substitution {
        let renamed: Vec<DeclarationId> = supertraits.entries().filter(|(parameter, value)| !Self::names_itself(*parameter, value)).map(|(parameter, _)| parameter).collect();
        let mut under = Substitution::new();
        for (parameter, value) in self.substitution.entries().filter(|(parameter, _)| !renamed.contains(parameter)) {
            under.bind(parameter, value.clone());
        }
        for _ in 0..renamed.len() {
            for (parameter, value) in supertraits.entries().filter(|(parameter, _)| renamed.contains(parameter)) {
                let folded = under.folded_value(self.types, value);
                let settled = matches!(&folded, GenericValue::Const(ConstTerm::Value(_) | ConstTerm::Bool(_))) || matches!(&folded, GenericValue::Type(ty) if !ty.has_param());
                if under.get(parameter).is_none() && settled {
                    under.bind(parameter, folded);
                }
            }
        }
        under
    }

    /// Whether `value` is the parameter `parameter` itself: a trait's own `Self` reads its parameters as they are.
    fn names_itself(parameter: DeclarationId, value: &GenericValue) -> bool {
        matches!(value, GenericValue::Const(ConstTerm::Param(named)) | GenericValue::Type(CheckedType::Param(named)) if *named == parameter)
    }

    /// The one `impl` of the trait `trait_decl` that applies to `receiver` and whose header fits `wanted`: none chosen when two
    /// fit (an empty `wanted` never picks among several headed `impl`s), whatever their order.
    fn matching_impl(&self, trait_decl: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue], open: &[DeclarationId]) -> Option<(DeclarationId, Substitution)> {
        let mut fitting = self.impls_that_fit(trait_decl, receiver, wanted, open);
        (fitting.len() == 1).then(|| fitting.remove(0))
    }

    /// Every `impl` of the trait `trait_decl` that applies to `receiver` and whose header fits `wanted`, the parameters `open`
    /// (those of the item a bound is written in) matching any argument, with what the comparison bound; a derive, which has no
    /// header, when none are wanted. An `impl` the check read no header for is never one.
    fn impls_that_fit(&self, trait_decl: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue], open: &[DeclarationId]) -> Vec<(DeclarationId, Substitution)> {
        let entries: Vec<DeclarationId> = self.impls.implementing(receiver, trait_decl, &mut |ty, bound| self.bound_holds(ty, bound)).into_iter().map(|entry| entry.declaration).collect();
        entries.into_iter().filter_map(|entry| match self.types.impl_header(entry) {
            Some(_) => self.header_fits(entry, receiver, wanted, open).map(|found| (entry, found)),
            None => (wanted.is_empty() && !matches!(self.design.declaration_data(entry).kind, DeclarationKind::Impl(_))).then(|| (entry, Substitution::new())),
        }).collect()
    }

    /// What the `impl` `entry` binds its parameters to when its self type fits `receiver` and it gives it the trait arguments
    /// `wanted`: its own parameters free, those its self type fixes bound first to what `receiver` gives them, each admitting what its bounds admit. `None`
    /// when the arguments do not fit, or the check read no header for it.
    fn header_fits(&self, entry: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue], open: &[DeclarationId]) -> Option<Substitution> {
        let header = self.types.impl_header(entry)?;
        let signature = GenericSignature::of(self.design, entry);
        let mut context = HeaderMatch { evaluator: self, signature: &signature };
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).chain(open.iter().copied()).collect();
        let mut matching = ArgumentMatch::new(free, &mut context);
        matching.learn(&signature, &header.self_type, receiver);
        // every argument is compared before any is judged, and a constant still pending never chooses an `impl`
        let fits = matching.self_types(&header.self_type, receiver) && matching.arguments(&header.trait_arguments, wanted);
        (fits && matching.verdict().fits()).then(|| matching.found().clone())
    }

    /// The item `name` that runs for the trait item `item` in the `impl` `chosen`: the `impl`'s own, else the trait's default; for
    /// a derive, which writes no header and no function, the trait's own, whose body is the engine's (`levels.rs` for `Repr`).
    fn item_of(&self, chosen: DeclarationId, item: DeclarationId, name: &str) -> Option<DeclarationId> {
        match self.impls.item(chosen, name) {
            Some(own) => Some(own),
            None if self.impls.has_default(item) => Some(item),
            None if self.types.impl_header(chosen).is_none() => Some(item),
            None => None,
        }
    }

    /// Whether `ty` satisfies `bound` for choosing among the `impl`s of the design: a trait bound is met by an `impl` (blanket
    /// ones included) whose header fits the arguments the bound writes, by the one comparison (`T: P<u8>` is not met by
    /// `impl P<u16> for X`); a parameter of the item the bound is written in matches any argument. The checker has judged
    /// every other bound before the instance exists.
    fn bound_holds(&self, ty: &CheckedType, bound: &GenericBound) -> bool {
        let GenericBound::Trait { declaration, .. } = bound else { return true };
        match self.types.bound_values(bound) {
            Some(written) => !self.impls_that_fit(*declaration, ty, &written.values, &written.parameters).is_empty(),
            None => !self.impls_that_fit(*declaration, ty, &[], &[]).is_empty(),
        }
    }
}

/// The item a path through a type reaches in one instance, and what its body reads its generic parameters as: the parameters
/// of its `impl`, or for a trait's default `Self` and the trait's parameters (§3.7.1).
pub(in crate::elaboration) struct AssociatedItem {
    /// The `const` whose value is read or the `fn` that is called: the `impl`'s own, or the trait's default.
    pub(in crate::elaboration) item: DeclarationId,
    /// What its body reads the generic parameters in scope as.
    pub(in crate::elaboration) substitution: Substitution,
}

/// The comparison of the header of an `impl` with what an instance gives: a parameter of the `impl` admits what its bounds accept.
struct HeaderMatch<'e, 'd, 't> {
    /// The evaluator of the instance.
    evaluator: &'e ConstEval<'d, 't>,
    /// The parameters of the `impl`.
    signature: &'e GenericSignature,
}

impl MatchContext for HeaderMatch<'_, '_, '_> {
    /// The types the evaluator reads.
    fn types(&self) -> &Types<'_> {
        self.evaluator.types
    }

    /// Whether every bound of `parameter` holds for a type; a constant is always admitted.
    fn admits(&mut self, parameter: DeclarationId, argument: &GenericValue) -> bool {
        let GenericValue::Type(ty) = argument else { return true };
        self.signature.parameters().iter().filter(|own| own.declaration == parameter).flat_map(|own| own.bounds.iter()).all(|bound| self.evaluator.bound_holds(ty, bound))
    }
}

impl AssociatedItem {
    /// The arguments the instance of the function `item` takes, in the order of its owner's parameters: for a trait's default,
    /// `Self` then the trait's parameters; for an item of a generic `impl`, the `impl`'s parameters; nothing otherwise. `None`
    /// when the substitution leaves one open.
    pub(in crate::elaboration) fn instance_arguments(&self, design: &crate::pom::Design) -> Option<Vec<GenericValue>> {
        let Some(owner) = design.declaration_data(self.item).parent else { return Some(Vec::new()) };
        let parameters = GenericSignature::of(design, owner).parameters().iter().map(|parameter| self.substitution.get(parameter.declaration).cloned()).collect::<Option<Vec<_>>>()?;
        match design.declaration_data(owner).kind {
            DeclarationKind::Trait(_) => {
                let own = self.substitution.get(owner).cloned()?;
                Some(std::iter::once(own).chain(parameters).collect())
            }
            _ => Some(parameters),
        }
    }
}
