//! What a type parameter's bounds give (part I §3 rule 9, §3.8.9): a generic body is
//! checked once at its definition with each parameter opaque, so a value of type `T` offers exactly
//! what the bounds of `T` offer. `T: PartialEq` gives `==`, `T: PartialOrd` gives `<`, `T: Repr`
//! gives `T::WIDTH`, `x.encode()` and `T::decode(levels)`, `T: Default` gives `T::default()`, and
//! `F: Fn(A) -> R` gives a call. Anything else is refused at the definition naming the bound that
//! would give it; the errors that depend on the arguments (a `where`, a length) wait for an
//! instantiation.

use crate::msl::Span;
use crate::pom::{GenericArgumentNode, GenericArgumentsNode, BodyArgument, BundleView, CrateId, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, GenericParamData, LanguageItem, PomResolution, BodyTypeId, BodyTypeKind};

use crate::types::check::Checker;
use crate::types::value::literal_variables::LiteralVariables;
use super::GenericsSolver;
use super::inference::Inference;
use crate::types::traits::derives::DerivedTrait;
use super::generics::{GenericBound, GenericSignature, ParameterDefault};
use crate::types::{ArgumentMatch, AssociatedName, BoundValues, TraitArguments, Capture, IntrinsicBinding, MatchVerdict, ConstTerm, GenericValue, ImplHeader, ImplTarget, Length, MatchContext, MethodCandidates, MethodRank, Nominal, Substitution, CheckedType, Types};

/// Whether a type satisfies a bound (§3.8.7).
pub(in crate::types) struct BoundCheck<'c, 'd> {
    checker: &'c mut Checker<'d>,
    /// What the parameters a bound's arguments name stand for at the check (the `T` of `U: Conv<T>` in a method of
    /// `impl<T> W<T>`, given by the receiver); empty where they stand for themselves.
    under: Substitution,
    /// The type of the param whose name is what the check is of: the name has the `Changes<V>` of that type, which the engine gives
    /// (§3.7.7), and the type has not.
    param_name: Option<CheckedType>,
}

/// A comparison of arguments made while the design is checked: a parameter admits what the bounds it is declared with accept.
struct CheckedMatch<'c, 'd> {
    /// The checker that judges the bounds.
    checker: &'c mut Checker<'d>,
}

impl MatchContext for CheckedMatch<'_, '_> {
    /// What the check knows so far.
    fn types(&self) -> &Types<'_> {
        &self.checker.state.result
    }

    /// Whether every bound of `parameter` holds for a type; a constant is always admitted.
    fn admits(&mut self, parameter: DeclarationId, argument: &GenericValue) -> bool {
        let GenericValue::Type(ty) = argument else { return true };
        let bounds = self.checker.generics().bounds_of(parameter);
        bounds.iter().all(|bound| BoundCheck::new(&mut *self.checker).satisfies(ty, bound))
    }
}

impl<'c, 'd> BoundCheck<'c, 'd> {
    /// A check of bounds with the checker's tables.
    pub(in crate::types) fn new(checker: &'c mut Checker<'d>) -> Self {
        BoundCheck { checker, under: Substitution::new(), param_name: None }
    }

    /// A check of bounds whose arguments are read under `under`: the arguments of the item the bounds are written on, and of
    /// the `impl` around it.
    pub(in crate::types) fn under(checker: &'c mut Checker<'d>, under: Substitution) -> Self {
        BoundCheck { checker, under, param_name: None }
    }

    /// A check of what the name of a param of the type `held` satisfies, as a reference and not as the value it reads.
    fn of_param_name(checker: &'c mut Checker<'d>, held: CheckedType) -> Self {
        BoundCheck { checker, under: Substitution::new(), param_name: Some(held) }
    }

    /// The methods `name` that the traits implemented for a reference with a history, `impl<N: Changes<V>> Tr for N`, give the name of a param
    /// of the type `held` in a call from the crate `calling_crate`: the ranks of the reference, before those of its value (§3.7.8).
    /// Each comes with its `impl`.
    pub(in crate::types) fn param_name_entries(checker: &'c mut Checker<'d>, held: &CheckedType, name: &str, calling_crate: CrateId) -> Vec<(DeclarationId, DeclarationId)> {
        let lookup = std::rc::Rc::clone(&checker.state.lookup);
        let entries = lookup.rank_entries(MethodRank::Trait, held, AssociatedName::function(name), calling_crate, &mut |ty, bound| BoundCheck::of_param_name(&mut *checker, held.clone()).satisfies(ty, bound));
        entries.into_iter().filter(|(entry, _)| BoundCheck::new(&mut *checker).is_for_a_history(*entry)).collect()
    }

    /// Whether the `impl` `entry` is written for a type parameter bounded by `Changes<V>`.
    fn is_for_a_history(&mut self, entry: DeclarationId) -> bool {
        let DeclarationKind::Impl(data) = &self.checker.state.design.declaration_data(entry).kind else { return false };
        let declared = self.checker.expressions().lower_type_quietly(data.self_value_type);
        declared.is_some_and(|declared| self.checker.carriers().history_of_parameter(&declared).is_some())
    }

    /// Whether `ty` is the type of the param the check is of the name of, and the trait `declaration` with the arguments `wanted` the
    /// `Changes<V>` the engine gives that name.
    fn is_history_of_the_param(&mut self, ty: &CheckedType, declaration: DeclarationId, wanted: &[GenericValue]) -> bool {
        if self.param_name.as_ref() != Some(ty) || self.checker.carriers().trait_of_method(LanguageItem::ChangesChanged) != Some(declaration) {
            return false;
        }
        self.arguments_fit(Vec::new(), None, &[GenericValue::Type(ty.clone())], wanted)
    }

    /// Whether `ty` satisfies `bound`: an H.8 trait through the derive table, `Repr` through the
    /// type's layout, `Nature` for a nature, a project trait where the type names it as a bound, and
    /// `Fn(A) -> R` for a function type of that signature. A type parameter satisfies what its own
    /// bounds give.
    pub(in crate::types) fn satisfies(&mut self, ty: &CheckedType, bound: &GenericBound) -> bool {
        // a carrier or a node of a nature parameter is that parameter: what it satisfies is what the parameter's bounds give
        if let Some(parameter) = self.nature_parameter_of(ty) {
            return self.satisfies(&CheckedType::Param(parameter), bound);
        }
        match bound {
            GenericBound::Library(item) => DerivedTrait::of_item(*item).is_some_and(|which| self.checker.trait_typing().implements(ty, which)),
            GenericBound::Repr => self.checker.trait_typing().has_repr(ty),
            GenericBound::Nature => match ty {
                CheckedType::Param(param) => self.checker.generics().bounds_of(*param).contains(&GenericBound::Nature),
                other => matches!(other, CheckedType::Node(_) | CheckedType::Carrier { .. }),
            },
            GenericBound::Resolve { arguments } => {
                let nature = match ty {
                    CheckedType::Param(nature) | CheckedType::Node(nature) | CheckedType::Carrier { nature, .. } => *nature,
                    _ => return false,
                };
                let wanted: Option<Vec<CheckedType>> = arguments.iter().map(|argument| self.bound_argument(*argument)).collect();
                let Some(wanted) = wanted else { return false };
                if wanted.is_empty() {
                    return false;
                }
                let resolve = self.checker.state.design.language_items().declaration(LanguageItem::Resolve);
                let asked: Vec<GenericValue> = wanted.iter().cloned().map(GenericValue::Type).collect();
                if let (CheckedType::Param(parameter), Some(resolve)) = (ty, resolve)
                    && self.supertrait_met(*parameter, resolve, &asked)
                {
                    return true;
                }
                // a carrier satisfies the bound by the `impl`s written for what it holds (§4 rule 8), a nature named alone by its own
                let mut impls = crate::types::analog::nature::ResolveImpls::new(self.checker);
                let entries = match ty {
                    CheckedType::Carrier { value, .. } => impls.of_carrier(nature, value),
                    _ => impls.of(nature),
                };
                entries.iter().any(|entry| {
                    let given: Vec<GenericValue> = [entry.driven.clone(), entry.value.clone()].into_iter().take(asked.len()).map(GenericValue::Type).collect();
                    self.arguments_fit(Vec::new(), None, &given, &asked)
                })
            }
            GenericBound::Trait { declaration, arguments } => self.satisfies_trait(ty, bound, *declaration, arguments),
            GenericBound::Callable { inputs, output } => {
                // the bound's own parameters stand for what the item it is written on is given (`under`), so a parameter `F: Fn(T) -> U`
                // of a caller that forwards its callable meets the `Fn(T) -> U` the callee writes over its own parameters
                let wanted = self.checker.generics().callable_type(inputs, *output).map(|wanted| self.under.apply(&wanted));
                match (ty, wanted) {
                    (CheckedType::Param(param), Some(wanted)) => self.checker.generics().bounds_of(*param).iter().any(|own| matches!(own, GenericBound::Callable { inputs, output } if self.checker.generics().callable_type(inputs, *output).as_ref() == Some(&wanted))),
                    (CheckedType::Module(module), Some(_)) => self.checker.generics().first_differing_port(module, inputs, &Substitution::new()).is_none(),
                    // a literal the call fixed stands for its type: `fold(0.0, g)` with `g: fn(f64, f64) -> f64` asks `Fn(Float<_>, f64)`
                    // of a literal that `g` made an `f64` (§1.4.4)
                    (found, Some(wanted)) => *found == wanted || self.checker.state.literals.resolved(found) == self.checker.state.literals.resolved(&wanted),
                    (_, None) => false,
                }
            }
        }
    }

    /// Whether `ty` satisfies the trait bound `bound`, the trait `decl` written with `arguments`: a type parameter by its
    /// own bounds, the record traits by their shape, the core's operators, else an `impl` written for `ty`.
    fn satisfies_trait(&mut self, ty: &CheckedType, bound: &GenericBound, decl: DeclarationId, arguments: &[GenericArgumentNode]) -> bool {
        if matches!(ty, CheckedType::Param(param) if self.checker.generics().bounds_of(*param).contains(bound)) {
            return true;
        }
        let wanted: Option<Vec<GenericValue>> = arguments.iter().map(|argument| self.bound_value(argument)).collect();
        let Some(wanted) = wanted else { return false };
        self.is_history_of_the_param(ty, decl, &wanted) || self.implements_trait(ty, decl, wanted)
    }

    /// Whether `ty` has the trait `decl` with the arguments `wanted`, read: a type parameter by its bounds and the traits they
    /// reach through their supertraits, the record traits by their shape, any type by the `impl`s that give it the trait, a
    /// blanket one included (`T: EnumWithoutFields` has `As<u8>` by `impl<T: EnumWithoutFields, const M: usize> As<UInt<M>> for T`).
    pub(in crate::types) fn implements_trait(&mut self, ty: &CheckedType, decl: DeclarationId, wanted: Vec<GenericValue>) -> bool {
        // a type parameter has the traits its bounds reach through their supertraits, with the arguments the clauses give
        if matches!(ty, CheckedType::Param(param) if self.supertrait_met(*param, decl, &wanted)) {
            return true;
        }
        // the two record traits are the core's: no `impl` of them is written (§3.2.13)
        match self.checker.state.design.language_items().item(decl) {
            Some(LanguageItem::RecordValue) => return self.carries_record_value(ty),
            Some(LanguageItem::RecordFields) => return self.is_record_fields(ty),
            Some(LanguageItem::EnumWithoutFields) => return self.is_enum_without_fields(ty),
            Some(LanguageItem::TableRow) => return self.carries_table_row(ty),
            _ => {}
        }
        // a type parameter has the trait its own bound names, with the arguments the bound writes (`N: Potential<Voltage>`
        // meets the `Potential<Q>` of a blanket impl)
        if let CheckedType::Param(param) = ty
            && self.own_bound_fits(*param, decl, &wanted)
        {
            return true;
        }
        !self.fitting_impls(ty, decl, wanted).is_empty()
    }

    /// The self type an `impl` of the trait of `bound` reads `ty` as (`G<f32>` for a `G` whose field is open), when that type
    /// satisfies `bound`: what a refusal names as the type a use would need. `None` for a bound no `impl` of a trait meets.
    pub(in crate::types) fn self_type_meeting(&mut self, ty: &CheckedType, bound: &GenericBound) -> Option<CheckedType> {
        let declaration = match bound {
            GenericBound::Trait { declaration, .. } => *declaration,
            GenericBound::Library(item) => self.checker.state.design.language_items().declaration(*item)?,
            _ => return None,
        };
        let table = std::rc::Rc::clone(&self.checker.state.traits);
        let entries: Vec<DeclarationId> = table.impls().iter().filter(|entry| entry.trait_declaration == Some(declaration) && table.targets(entry, ty)).map(|entry| entry.declaration).collect();
        let readings: Vec<CheckedType> = entries.into_iter().filter_map(|entry| self.impl_takes(entry, ty).map(|(own, _)| own)).collect();
        readings.into_iter().find(|own| self.satisfies(own, bound))
    }

    /// The `impl`s of the trait `decl` that give `ty` the arguments `wanted` (§3.8.7): those a bound on `ty` is met by.
    fn fitting_impls(&mut self, ty: &CheckedType, decl: DeclarationId, wanted: Vec<GenericValue>) -> Vec<DeclarationId> {
        let table = std::rc::Rc::clone(&self.checker.state.traits);
        let entries: Vec<DeclarationId> = {
            let checker = &mut *self.checker;
            table.implementing(ty, decl, &mut |candidate, bound| BoundCheck::new(&mut *checker).satisfies(candidate, bound)).iter().map(|entry| entry.declaration).collect()
        };
        let asked = self.asked(decl, wanted, ty);
        entries.into_iter().filter(|entry| self.engine_admits(*entry, ty) && self.impl_fits(*entry, decl, ty, &asked)).collect()
    }

    /// Whether every method the `impl` `entry` leaves to the engine applies to `ty`: `impl<T> Reversible<T> for Iterator<T>` gives
    /// the trait to the iterators `rev` runs on alone, so a filtered one does not meet `T: Reversible<u8>` (H.7 rule 3), and a range
    /// without both bounds, or over floats, is no source of elements (H.6 rule 3). `Range<T>` and `Iterator<T>` write neither.
    fn engine_admits(&self, entry: DeclarationId, ty: &CheckedType) -> bool {
        let design = self.checker.state.design;
        let gives_elements = self.checker.state.traits.trait_of_impl(entry).is_some_and(|given| design.language_items().item(given) == Some(LanguageItem::IntoIterator));
        if gives_elements && matches!(ty, CheckedType::Range { iterable: false, .. }) {
            return false;
        }
        design.declaration_data(entry).children.iter().filter_map(|item| design.language_items().item(*item).and_then(IntrinsicBinding::method)).all(|row| ty.admits_row(row))
    }

    /// The `impl`s of the trait `bound` names that give it to any of `readings` (`LiteralVariables::lookup_readings`), the bound's
    /// arguments read alike: the candidates of a choice of a float width at a bound, each once. Empty for any other bound.
    pub(in crate::types) fn trait_impls(&mut self, readings: &[(CheckedType, Substitution)], bound: &GenericBound) -> Vec<DeclarationId> {
        // a trait of Appendix H.8 (`T: PartialEq`) chooses by its `impl`s as any trait does, its arguments the defaults
        let (declaration, wanted) = match bound {
            GenericBound::Trait { declaration, arguments } => {
                let wanted: Option<Vec<GenericValue>> = arguments.iter().map(|argument| self.bound_value(argument)).collect();
                let Some(wanted) = wanted else { return Vec::new() };
                (*declaration, wanted)
            }
            GenericBound::Library(item) => match self.checker.state.design.language_items().declaration(*item) {
                Some(declaration) => (declaration, Vec::new()),
                None => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        let declaration = &declaration;
        let mut found: Vec<DeclarationId> = Vec::new();
        for (ty, reading) in readings {
            // the arguments the bound asks hold the same open widths as `ty` (`T: PartialEq` asks `PartialEq<T>`): read alike
            let asked: Vec<GenericValue> = wanted.iter().map(|value| reading.apply_value(value)).collect();
            for entry in self.fitting_impls(ty, *declaration, asked) {
                if !found.contains(&entry) {
                    found.push(entry);
                }
            }
        }
        found
    }

    /// The choice a bound's arguments make among the `impl`s of its trait for `ty` when they hold an open literal (`T: Tk<N>`,
    /// `N` the type of an unsuffixed literal argument): the arguments the bound asks, as a tuple, and the arguments each `impl`
    /// that gives `ty` the trait and takes them writes, as a tuple. `None` when the bound is no trait's, its arguments hold no
    /// open literal. An `impl` that writes a parameter there (`impl<const M: usize> Tk<UInt<M>>`) takes part as any other.
    pub(in crate::types) fn arguments_choice(&mut self, ty: &CheckedType, bound: &GenericBound) -> Option<(CheckedType, Vec<CheckedType>)> {
        let GenericBound::Trait { declaration, arguments } = bound else { return None };
        let written: Vec<GenericValue> = arguments.iter().map(|argument| self.bound_value(argument)).collect::<Option<_>>()?;
        let asked = Self::argument_types(&self.asked(*declaration, written, ty));
        self.checker.state.literals.lookups(&asked)?;
        let mut given: Vec<CheckedType> = Vec::new();
        for entry in self.trait_impls(&[(ty.clone(), Substitution::new())], bound) {
            let Some((_, arguments)) = self.impl_header(entry, *declaration, ty) else { continue };
            given.push(Self::argument_types(&arguments));
        }
        let taking_by = |literals: &mut LiteralVariables| given.iter().filter(|own| literals.takes_as(&asked, own)).cloned().collect::<Vec<CheckedType>>();
        let taking = LiteralVariables::weighed_by_type_when_untaken(&mut self.checker.state.literals, std::slice::from_ref(&asked), taking_by, |taking| !taking.is_empty());
        Some((asked, taking))
    }

    /// The types among a trait's arguments `values`, as one tuple, a constant read as `()`: what a choice compares by position.
    fn argument_types(values: &[GenericValue]) -> CheckedType {
        CheckedType::Tuple(values.iter().map(|value| match value {
            GenericValue::Type(ty) => ty.clone(),
            _ => CheckedType::Unit,
        }).collect())
    }

    /// Whether the `impl` `entry` takes `ty`, whose float literals' open widths are inference variables: its parameters
    /// learned from `ty`, its self type unified with `ty` (`LiteralVariables::takes_as`). The self type it reads `ty` as and its
    /// parameters' values when it does; anything that is no `impl` (a derive) takes `ty` as it is.
    pub(in crate::types) fn impl_takes(&mut self, entry: DeclarationId, ty: &CheckedType) -> Option<(CheckedType, Substitution)> {
        let design = self.checker.state.design;
        let read = self.checker.state.literals.read_for_choice(ty);
        let DeclarationKind::Impl(data) = &design.declaration_data(entry).kind else { return Some((read, Substitution::new())) };
        let declared = self.checker.expressions().lower_type_quietly(data.self_value_type)?;
        let signature = GenericSignature::of(design, entry);
        let mut inference = Inference::new(&signature);
        inference.unify(&declared, &read);
        let arguments_of = inference.found().clone();
        let own = arguments_of.apply(&declared);
        self.checker.state.literals.takes_as(ty, &own).then_some((own, arguments_of))
    }

    /// Whether the `impl` `entry` of the trait `decl` gives `ty` the arguments `asked`: its self type fits `ty` (`impl A for W<2>`
    /// does not give `W<3>` anything), its own parameters are free, those its self type fixes bound first to what `ty` gives them (`N` of `impl<const N: usize> A<N> for W<N>` met by `W<2>`), and
    /// one it leaves free matches any argument its bounds admit (`impl<T> A<T> for S` meets `A<u8>`).
    fn impl_fits(&mut self, entry: DeclarationId, decl: DeclarationId, ty: &CheckedType, asked: &[GenericValue]) -> bool {
        let Some((declared, given)) = self.impl_header(entry, decl, ty) else { return false };
        let signature = GenericSignature::of(self.checker.state.design, entry);
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).collect();
        let learn = declared.as_ref().map(|declared| (&signature, declared, ty));
        self.arguments_fit(free, learn, &given, asked) && self.impl_bounds_hold(entry, ty)
    }

    /// Whether what `ty` gives the parameters of the `impl` `entry` satisfies their bounds (§3.8.7): `impl<T: A> A for Option<T>` gives an
    /// `Option<U>` nothing where `U` has no `A`. A parameter of a definition has what its own bounds give, so the answer is the one every
    /// instance has. A blanket `impl`'s bounds are asked where the table chooses it, and a derive has none.
    pub(in crate::types) fn impl_bounds_hold(&mut self, entry: DeclarationId, ty: &CheckedType) -> bool {
        let table = std::rc::Rc::clone(&self.checker.state.traits);
        if table.impls().iter().any(|written| written.declaration == entry && matches!(written.target, ImplTarget::Blanket(_))) {
            return true;
        }
        // a type the header is not told apart by is the comparison's to judge
        let Some((_, given)) = self.impl_takes(entry, ty) else { return true };
        given.entries().all(|(parameter, value)| {
            let GenericValue::Type(argument) = value else { return true };
            let bounds = self.checker.generics().bounds_of(parameter);
            // an open literal is what some type it may still be has
            let readings = self.checker.state.literals.lookup_readings(argument).map_or_else(|| vec![argument.clone()], |readings| readings.into_iter().map(|(reading, _)| reading).collect());
            readings.iter().any(|reading| bounds.iter().all(|bound| BoundCheck::under(&mut *self.checker, given.clone()).satisfies(reading, bound)))
        })
    }

    /// Whether the bounds of the type parameter `param` give the trait `item` of the library: one names it, one names a trait that
    /// requires it (`Ord` gives `Eq`, H.8 rules 2 and 3), or a supertrait of one reaches it (§3.7.3).
    pub(in crate::types) fn parameter_has(&mut self, param: DeclarationId, item: LanguageItem) -> bool {
        let written = self.checker.generics().bounds_of(param).iter().any(|bound| match bound {
            GenericBound::Library(given) => DerivedTrait::of_item(*given).zip(DerivedTrait::of_item(item)).is_some_and(|(given, wanted)| given.gives(wanted)),
            GenericBound::Repr => item == LanguageItem::Repr,
            _ => false,
        });
        written || self.checker.state.design.language_items().declaration(item).is_some_and(|declaration| self.supertrait_met(param, declaration, &[]))
    }

    /// Whether an `impl` written for `ty` gives it the trait `item`, the bounds of its parameters asked.
    pub(in crate::types) fn has_fitting_impl(&mut self, item: LanguageItem, ty: &CheckedType) -> bool {
        let Some(declaration) = self.checker.state.design.language_items().declaration(item) else { return false };
        !self.fitting_impls(ty, declaration, Vec::new()).is_empty()
    }

    /// The arguments a bound asks of the trait `decl` for `ty`, completed by the trait's defaults with `Self` as `ty`: a bound
    /// left short of its defaults is the bound written in full (`T: Add` is `T: Add<T, T>`).
    fn asked(&mut self, decl: DeclarationId, wanted: Vec<GenericValue>, ty: &CheckedType) -> Vec<GenericValue> {
        self.with_defaults(decl, wanted, ty)
    }

    /// The header of the `impl` `entry` of the trait `decl`: the type it is written for (`None` for a derive, which has no
    /// header) and its trait's arguments, types and constants by position, read as written and completed by the trait's
    /// defaults with `Self` as that type (as `fallback` for a derive). `None` when an argument does not read.
    pub(in crate::types) fn impl_header(&mut self, entry: DeclarationId, decl: DeclarationId, fallback: &CheckedType) -> Option<(Option<CheckedType>, Vec<GenericValue>)> {
        let design = self.checker.state.design;
        let DeclarationKind::Impl(data) = &design.declaration_data(entry).kind else { return Some((None, self.with_defaults(decl, Vec::new(), fallback))) };
        let written: Vec<GenericArgumentNode> = data.trait_.and_then(|path| design.path_node(path).segments.last().and_then(|segment| segment.arguments.clone())).map_or_else(Vec::new, |arguments| match arguments {
            GenericArgumentsNode::Angle { arguments, .. } => arguments,
            GenericArgumentsNode::Parenthesized { .. } => Vec::new(),
        });
        let declared = self.checker.expressions().lower_type_quietly(data.self_value_type);
        let given: Option<Vec<GenericValue>> = written.iter().map(|argument| BoundCheck::new(&mut *self.checker).bound_value(argument)).collect();
        let this = declared.clone().unwrap_or_else(|| fallback.clone());
        let given = self.with_defaults(decl, given?, &this);
        // every header the check reads is the elaborator's to choose by (`dispatch.rs`), reached or not
        if let Some(self_type) = &declared {
            self.checker.state.result.impl_headers.insert(entry, ImplHeader { self_type: self_type.clone(), trait_arguments: given.clone() });
        }
        Some((declared, given))
    }

    /// Whether the `impl`s `earlier` and `current` of the trait `decl` write arguments that some type could be given by both
    /// (§3.7.6): the one comparison with the parameters of both free; `first_only` compares the first argument alone (the `Rhs`
    /// of a library trait, H.10 rule 2). A derive's arguments are the trait's defaults.
    pub(in crate::types) fn impl_arguments_overlap(&mut self, (earlier, current): (DeclarationId, DeclarationId), decl: DeclarationId, first_only: bool) -> bool {
        let fallback = CheckedType::Param(decl);
        // a derive is the type's own `impl`: the trait's defaults it leaves are read with `Self` the type it is on
        let derived_for = match self.checker.state.design.declaration_data(earlier).kind {
            DeclarationKind::Struct(_) => CheckedType::structure(earlier),
            DeclarationKind::Enum(_) => CheckedType::enumeration(earlier),
            _ => fallback.clone(),
        };
        let (Some((earlier_type, before)), Some((current_type, given))) = (self.impl_header(earlier, decl, &derived_for), self.impl_header(current, decl, &fallback)) else { return false };
        let kept = |values: Vec<GenericValue>| -> Vec<GenericValue> { if first_only { values.into_iter().take(1).collect() } else { values } };
        let (before, given) = (kept(before), kept(given));
        let design = self.checker.state.design;
        let free: Vec<DeclarationId> = [earlier, current].into_iter().flat_map(|owner| GenericSignature::of(design, owner).parameters().iter().map(|parameter| parameter.declaration).collect::<Vec<_>>()).collect();
        // the self types are compared by the same comparison: `impl A for W<2>` and `impl A for W<3>` give no type the trait twice
        let typed = |own: Option<CheckedType>, arguments: Vec<GenericValue>| -> Vec<GenericValue> { own.map(GenericValue::Type).into_iter().chain(arguments).collect() };
        let both = earlier_type.is_some() && current_type.is_some();
        let (given, before) = if both { (typed(current_type, given), typed(earlier_type, before)) } else { (given, before) };
        // a constant still pending may be equal for some argument: coherence counts it as an overlap
        given.len() == before.len() && self.arguments_verdict(free, None, &given, &before).may_fit()
    }

    /// Records the header of the trait `impl` `decl` for the elaborator's choice of the `impl` a call through a bound runs.
    pub(in crate::types) fn record_impl_header(&mut self, decl: DeclarationId) {
        let design = self.checker.state.design;
        let DeclarationKind::Impl(data) = &design.declaration_data(decl).kind else { return };
        let Some(PomResolution::Declaration(trait_declaration)) = data.trait_.and_then(|path| design.path_node(path).segments.last().map(|segment| segment.resolution)) else { return };
        // a bundle is a handle, never a value type: an `impl` for one has no header a value is chosen by
        if let BodyTypeKind::Path(path) = &design.type_node(data.self_value_type).kind
            && let Some(PomResolution::Declaration(written)) = design.path_node(*path).segments.last().map(|segment| segment.resolution)
            && (matches!(&design.declaration_data(written).kind, DeclarationKind::Struct(own) if own.bundle == Some(true)) || self.checker.expressions().holds_carriers(written))
        {
            return;
        }
        if let Some((Some(self_type), trait_arguments)) = self.impl_header(decl, trait_declaration, &CheckedType::Param(trait_declaration)) {
            self.checker.state.result.impl_headers.insert(decl, ImplHeader { self_type, trait_arguments });
        }
        // the bounds of its parameters, which decide whether a blanket `impl` applies to a type
        for parameter in GenericSignature::of(design, decl).parameters() {
            for bound in &parameter.bounds {
                if let GenericBound::Trait { declaration, arguments } = bound {
                    self.record_bound(parameter.declaration, *declaration, arguments);
                }
            }
        }
    }

    /// The candidates of the method `name` on a receiver of type `receiver`, called from code of the crate `calling_crate`
    /// (§3.7.8): rank by rank, each `impl`'s candidate kept when the `impl`'s self type fits the receiver, the first rank
    /// with a candidate deciding.
    pub(in crate::types) fn method_candidates(&mut self, receiver: &CheckedType, name: &str, calling_crate: CrateId) -> MethodCandidates {
        MethodCandidates::of(self.member_entries(receiver, AssociatedName::function(name), calling_crate).into_iter().map(|(_, function)| function).collect())
    }

    /// The candidates of the item `name` (a function or a constant) on a receiver of type `receiver`, read from code of the
    /// crate `calling_crate`, each with the `impl` that gives it (§3.7.8): rank by rank, each kept when the `impl`'s self type
    /// fits the receiver, the first rank with a candidate deciding. Empty when no rank has one.
    pub(in crate::types) fn member_entries(&mut self, receiver: &CheckedType, name: AssociatedName<'_>, calling_crate: CrateId) -> Vec<(DeclarationId, DeclarationId)> {
        let lookup = std::rc::Rc::clone(&self.checker.state.lookup);
        for rank in MethodRank::ORDER {
            let entries = lookup.rank_entries(rank, receiver, name, calling_crate, &mut |ty, bound| BoundCheck::new(&mut *self.checker).satisfies(ty, bound));
            let kept: Vec<(DeclarationId, DeclarationId)> = entries.into_iter().filter(|(entry, _)| self.self_type_admits(*entry, receiver)).collect();
            if !kept.is_empty() {
                return kept;
            }
        }
        Vec::new()
    }

    /// Whether the `impl` `entry` is written for a type that `ty` fits by its arguments, by the one comparison (§3.7.6):
    /// `impl A<u8> for W<2>` is not written for `W<3>`, `impl<const N: usize> A<u8> for W<N>` is. Anything that is no `impl`
    /// (a derive) is the table's to judge.
    pub(in crate::types) fn self_type_admits(&mut self, entry: DeclarationId, ty: &CheckedType) -> bool {
        // a receiver with no arguments has nothing for a self type to differ by
        let design = self.checker.state.design;
        // a number of a width, and a tuple or an array, whose item types an `impl` is written for (`(f64, f64)`, `(u8, u8)`),
        // are told apart by the self type as a generic struct's arguments are
        if ty.is_number_width_type() || matches!(ty, CheckedType::Tuple(_) | CheckedType::Array(..)) {
            return self.self_type_fits(entry, ty);
        }
        // no trait of the iterators applies to a range without both bounds (H.6 rule 3)
        if matches!(ty, CheckedType::Range { iterable: false, .. }) && self.checker.state.traits.trait_of_impl(entry).is_some() {
            return self.engine_admits(entry, ty);
        }
        let (CheckedType::Struct(nominal) | CheckedType::Enum(nominal) | CheckedType::Module(nominal)) = ty else { return true };
        if nominal.arguments.is_empty() {
            return true;
        }
        // a bundle is a handle, never a value type: its `impl`s are told apart by the bundle check, not lowered here
        let bundle = matches!(&design.declaration_data(nominal.declaration).kind, DeclarationKind::Struct(data) if data.bundle == Some(true));
        if bundle || self.checker.expressions().holds_carriers(nominal.declaration) {
            return true;
        }
        self.self_type_fits(entry, ty)
    }

    /// Whether the type the `impl` `entry` is written for fits `ty` by the one comparison (`impl Float<16>` is not written for
    /// `f64`, `impl<const N: usize> UInt<N>` is written for `u8`); an `entry` that is no `impl` is the table's to judge.
    fn self_type_fits(&mut self, entry: DeclarationId, ty: &CheckedType) -> bool {
        let design = self.checker.state.design;
        let DeclarationKind::Impl(data) = &design.declaration_data(entry).kind else { return true };
        let Some(declared) = self.checker.expressions().lower_type_quietly(data.self_value_type) else { return true };
        let signature = GenericSignature::of(design, entry);
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).collect();
        self.arguments_verdict(free, Some((&signature, &declared, ty)), &[], &[]).fits()
    }

    /// Records what the bound `decl<arguments>` written on the type parameter `parameter` of an `impl` gives its trait: what the
    /// elaborator asks of a type the blanket `impl` is met by. A bound is recorded once, however often the rules of its list run.
    pub(in crate::types) fn record_bound(&mut self, parameter: DeclarationId, decl: DeclarationId, arguments: &[GenericArgumentNode]) {
        let Some(values) = self.written_values(decl, arguments, &CheckedType::Param(parameter)) else { return };
        let design = self.checker.state.design;
        if arguments.is_empty() {
            return;
        }
        let owner = design.declaration_data(parameter).parent;
        let parameters = owner.map_or_else(Vec::new, |owner| GenericSignature::of(design, owner).parameters().iter().map(|own| own.declaration).collect());
        let written = BoundValues { bound: GenericBound::Trait { declaration: decl, arguments: arguments.to_vec() }, values, parameters };
        if !self.checker.state.result.bound_values.contains(&written) {
            self.checker.state.result.bound_values.push(written);
        }
    }

    /// The arguments a bound written on `this` gives the trait `decl` (`arguments` as written), each read and completed by the
    /// trait's defaults with `Self` as `this`; `None` when an argument does not read.
    pub(in crate::types) fn written_values(&mut self, decl: DeclarationId, arguments: &[GenericArgumentNode], this: &CheckedType) -> Option<Vec<GenericValue>> {
        let read: Option<Vec<GenericValue>> = arguments.iter().map(|argument| self.bound_value(argument)).collect();
        Some(self.with_defaults(decl, read?, this))
    }

    /// The parameters of every blanket `impl` (`Q` of `impl<Q, N: Potential<Q>> Continuous for N`): in a bound of that `impl`
    /// each stands for whatever its own bounds admit. The parameter of any other `impl` is one type in the bodies of its
    /// functions, never a free one.
    fn blanket_parameters(&self) -> Vec<DeclarationId> {
        let design = self.checker.state.design;
        let blankets = self.checker.state.traits.impls().iter().filter(|entry| matches!(entry.target, ImplTarget::Blanket(_)));
        blankets.flat_map(|entry| GenericSignature::of(design, entry.declaration).parameters().iter().map(|parameter| parameter.declaration).collect::<Vec<_>>()).collect()
    }

    /// Whether the arguments `given` fit the arguments `wanted` by the one comparison ([`ArgumentMatch`]): `free` and the
    /// parameters of every blanket `impl` match any argument their bounds admit, after `learn` (an `impl`'s parameters, its
    /// self type and the type it is met by) has bound those the self type fixes and found that self type fits the type.
    fn arguments_fit(&mut self, free: Vec<DeclarationId>, learn: Option<(&GenericSignature, &CheckedType, &CheckedType)>, given: &[GenericValue], wanted: &[GenericValue]) -> bool {
        self.arguments_verdict(free, learn, given, wanted).fits()
    }

    /// What the one comparison ([`ArgumentMatch`]) concludes of the arguments `given` against `wanted`, as
    /// [`BoundCheck::arguments_fit`] reads them: a constant that still reads a free parameter no argument gives is pending.
    fn arguments_verdict(&mut self, mut free: Vec<DeclarationId>, learn: Option<(&GenericSignature, &CheckedType, &CheckedType)>, given: &[GenericValue], wanted: &[GenericValue]) -> MatchVerdict {
        free.extend(self.blanket_parameters());
        let mut context = CheckedMatch { checker: &mut *self.checker };
        let mut matching = ArgumentMatch::new(free, &mut context);
        if let Some((signature, declared, ty)) = learn {
            matching.learn(signature, declared, ty);
            matching.self_types(declared, ty);
        }
        matching.arguments(given, wanted);
        matching.verdict()
    }

    /// Whether a bound written on the type parameter `param` is the trait `decl` with arguments that fit `wanted`, both
    /// completed by the trait's defaults.
    fn own_bound_fits(&mut self, param: DeclarationId, decl: DeclarationId, wanted: &[GenericValue]) -> bool {
        let this = CheckedType::Param(param);
        let asked = self.asked(decl, wanted.to_vec(), &this);
        let bounds = self.checker.generics().bounds_of(param);
        bounds.iter().any(|bound| {
            let GenericBound::Trait { declaration, arguments } = bound else { return false };
            if *declaration != decl {
                return false;
            }
            self.written_values(decl, arguments, &this).is_some_and(|given| self.arguments_fit(Vec::new(), None, &given, &asked))
        })
    }

    /// One argument a bound or an `impl` writes for a trait, read: a constant when it is one (a literal, a block, or a single
    /// name of a const parameter or a `const` item, §3.8.5), else a type ([`BoundCheck::bound_argument`]); either is read
    /// under the arguments the check is made under.
    fn bound_value(&mut self, argument: &GenericArgumentNode) -> Option<GenericValue> {
        let term = match argument {
            GenericArgumentNode::Type(ty) if GenericSignature::constant_named_by(self.checker.state.design, *ty).is_some() => self.checker.generics().constant_term_named_by(*ty)?,
            GenericArgumentNode::Type(ty) => return self.bound_argument(*ty).map(GenericValue::Type),
            GenericArgumentNode::Const(expression) => {
                let file = self.checker.file_of_expression(*expression);
                self.checker.generics().const_term(*expression, file)?
            }
        };
        Some(GenericValue::Const(self.under.folded_term(&self.checker.state.result, &term)))
    }

    /// The type a bound or an `impl` writes as a trait argument, read: a struct or an enum with no generic parameter is
    /// named by its declaration (a primitive, an `extern "intrinsic"` struct of `std`, is the primitive's own type, as
    /// `lower_type` reads the same path), without typing its fields, since a bound names a type and holds no value of it (the
    /// `Voltage` of `Potential<Voltage>` adds no type to the design); any other type is lowered.
    fn bound_argument(&mut self, argument: BodyTypeId) -> Option<CheckedType> {
        let design = self.checker.state.design;
        let node = design.type_node(argument);
        let written_plain = matches!(&node.kind, BodyTypeKind::Path(path) if design.path_node(*path).segments.last().is_some_and(|segment| segment.arguments.is_none()));
        if let PomResolution::Declaration(declaration) = design.type_resolution(argument)
            && written_plain
            && design.declaration_data(declaration).generics_span.is_none()
        {
            let nominal = Nominal { declaration, arguments: Vec::new() };
            match &design.declaration_data(declaration).kind {
                DeclarationKind::Struct(data) if !data.is_intrinsic() && data.bundle != Some(true) && !design.declaration_data(declaration).children.iter().any(|child| matches!(&design.declaration_data(*child).kind, DeclarationKind::Field(field) if field.direction.is_some())) => return Some(CheckedType::Struct(nominal)),
                DeclarationKind::Enum(_) => return Some(CheckedType::Enum(nominal)),
                _ => {}
            }
        }
        let lowered = self.checker.expressions().lower_type(argument)?;
        Some(if self.under.is_empty() { lowered } else { self.under.apply(&lowered) })
    }
}

impl BoundCheck<'_, '_> {
    /// Whether an impl of the library trait `item` applies to `ty`: the leaf impls of `RecordValue`, `TableRow` and
    /// `Integer` in `std/records.msl` and `std/io.msl`, those of the traits of H.8 for the primitives in `std/numbers.msl`
    /// (H.8 rule 7), or a project's own.
    pub(in crate::types) fn impl_exists(&mut self, item: LanguageItem, ty: &CheckedType) -> bool {
        let Some(declaration) = self.checker.state.design.language_items().declaration(item) else { return false };
        let table = std::rc::Rc::clone(&self.checker.state.traits);
        let checker = &mut *self.checker;
        !table.implementing(ty, declaration, &mut |candidate, bound| BoundCheck::new(&mut *checker).satisfies(candidate, bound)).is_empty()
    }

    /// Whether `ty` implements `TableRow` (§22.6.4): the leaves by the impls of `std/io.msl`, and structurally (P1.12) a
    /// tuple, an array and a struct whose every part has it. An enum over a type argument of no leaf (`Option<[f64; 0]>`)
    /// is none: its `None`, `none` in each of its columns, could never be written.
    pub(in crate::types) fn carries_table_row(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Param(param) => self.parameter_bounded_by(*param, LanguageItem::TableRow),
            CheckedType::Enum(_) if !self.has_table_leaf(ty) => false,
            other => self.holds_in_every_part(other, Self::carries_table_row).unwrap_or_else(|| self.impl_exists(LanguageItem::TableRow, other)),
        }
    }

    /// Whether every part of the composite `ty` (a tuple, an array, a struct) has the trait `carries` asks for: the one rule of
    /// the structural traits (P1.12). `None` for a type that has no parts, where each trait has its own rule.
    fn holds_in_every_part(&mut self, ty: &CheckedType, carries: fn(&mut Self, &CheckedType) -> bool) -> Option<bool> {
        match ty {
            CheckedType::Tuple(parts) if !parts.is_empty() => Some(parts.iter().all(|part| carries(self, part))),
            CheckedType::Array(element, _) => Some(carries(self, element)),
            CheckedType::Struct(Nominal { declaration, .. }) => {
                let fields = self.checker.generics().instance_layout(*declaration, ty);
                Some(fields.is_some_and(|fields| fields.iter().all(|field| carries(self, &field.value_type))))
            }
            _ => None,
        }
    }

    /// Whether a row part of type `ty` has at least one leaf, one column of the text: a tuple, a struct or an enum when a
    /// part or an argument has one, an array when it is not empty and its element has one, every other type (a leaf, a parameter) itself.
    fn has_table_leaf(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Unit => false,
            CheckedType::Tuple(parts) => parts.iter().any(|part| self.has_table_leaf(part)),
            CheckedType::Array(_, Length::Fixed(0)) => false,
            CheckedType::Array(element, _) => self.has_table_leaf(element),
            CheckedType::Enum(nominal) => nominal.arguments.is_empty() || nominal.arguments.iter().any(|argument| matches!(argument, GenericValue::Type(held) if self.has_table_leaf(held))),
            CheckedType::Struct(Nominal { declaration: decl, .. }) => match self.checker.generics().instance_layout(*decl, ty) {
                Some(fields) => fields.iter().any(|field| self.has_table_leaf(&field.value_type)),
                None => false,
            },
            _ => true,
        }
    }

    /// Whether `ty` implements `RecordValue` (§3.2.13): the leaves by the impls of `std/records.msl`, and structurally
    /// (P1.12) a tuple, an array, a struct and an enum whose every part has it, or a type parameter
    /// bounded by it. `()` has it, with a `Repr` of width 0 (H.8 rule 7).
    pub(in crate::types) fn carries_record_value(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Param(param) => self.parameter_bounded_by(*param, LanguageItem::RecordValue),
            // H.8 rule 7: `()` has every derivable trait
            CheckedType::Unit => true,
            CheckedType::Enum(_) => self.checker.trait_typing().has_repr(ty) || self.checker.expressions().is_plain_composite(ty),
            other => self.holds_in_every_part(other, Self::carries_record_value).unwrap_or_else(|| self.impl_exists(LanguageItem::RecordValue, other)),
        }
    }

    /// Whether `ty` implements `EnumWithoutFields` (§1.3.7): an enum none of whose variants has fields, or a type parameter bounded by it.
    pub(in crate::types) fn is_enum_without_fields(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Param(param) => self.parameter_bounded_by(*param, LanguageItem::EnumWithoutFields),
            CheckedType::Enum(Nominal { declaration, .. }) => !self.checker.expressions().has_payload(*declaration),
            _ => false,
        }
    }

    /// Whether `ty` implements `RecordFields` (§3.2.13): an anonymous record type whose every field carries a
    /// `RecordValue` and whose forwarded named variadic is bounded by `RecordFields`, or a type parameter bounded by it.
    pub(in crate::types) fn is_record_fields(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Param(param) => self.parameter_bounded_by(*param, LanguageItem::RecordFields),
            CheckedType::Record(record) => {
                record.fields.iter().all(|field| self.carries_record_value(&field.value_type)) && record.forward.is_none_or(|parameter| self.parameter_bounded_by(parameter, LanguageItem::RecordFields))
            }
            _ => false,
        }
    }

    /// Whether a trait that bounds the type parameter `param` has `wanted` among its supertraits, however far (`N: Flow<Q>` gives
    /// `N: Continuous` when `Flow` is declared with the supertrait `Continuous`, §3.7.3).
    pub(in crate::types) fn supertrait_of_a_bound(&mut self, param: DeclarationId, wanted: DeclarationId) -> bool {
        let table = std::rc::Rc::clone(&self.checker.state.traits);
        // a bound that is a trait of the language (`Resolve`) is that trait, with its supertraits like any other's
        let resolve = self.checker.state.design.language_items().declaration(LanguageItem::Resolve);
        let mut pending: Vec<DeclarationId> = self.checker.generics().bounds_of(param).into_iter().filter_map(|bound| match bound {
            GenericBound::Trait { declaration, .. } => Some(declaration),
            GenericBound::Resolve { .. } => resolve,
            _ => None,
        }).collect();
        let mut seen = Vec::new();
        while let Some(declaration) = pending.pop() {
            if seen.contains(&declaration) {
                continue;
            }
            seen.push(declaration);
            let supertraits = table.supertraits(declaration);
            if supertraits.contains(&wanted) {
                return true;
            }
            pending.extend(supertraits);
        }
        false
    }

    /// Whether a bound of `param` reaches the trait `wanted` through its supertraits with arguments that fit `arguments`
    /// (§3.7.3): the walk gives each supertrait clause the arguments of the trait that names it, types and constants by
    /// position, a default included (`Resolve<u16>` has `V = u16`, so its clause `Discrete<V>` is `Discrete<u16>`), and reads
    /// `Self` as `param`. The arguments asked are completed the same way, so a bound left short of its defaults is the bound
    /// written in full. No arguments asked fits any.
    pub(in crate::types) fn supertrait_met(&mut self, param: DeclarationId, wanted: DeclarationId, arguments: &[GenericValue]) -> bool {
        let this = CheckedType::Param(param);
        let resolve = self.checker.state.design.language_items().declaration(LanguageItem::Resolve);
        let asked = self.asked(wanted, arguments.to_vec(), &this);
        let mut pending: Vec<(DeclarationId, Vec<GenericValue>)> = Vec::new();
        for bound in self.checker.generics().bounds_of(param) {
            let (declaration, read) = match bound {
                GenericBound::Trait { declaration, arguments } => (declaration, arguments.iter().map(|argument| self.bound_value(argument)).collect::<Option<Vec<_>>>()),
                GenericBound::Resolve { arguments } => match resolve {
                    Some(declaration) => (declaration, arguments.iter().map(|argument| self.bound_argument(*argument).map(GenericValue::Type)).collect()),
                    None => continue,
                },
                _ => continue,
            };
            if let Some(read) = read {
                pending.push((declaration, self.with_defaults(declaration, read, &this)));
            }
        }
        let mut seen: Vec<(DeclarationId, Vec<GenericValue>)> = Vec::new();
        while let Some((declaration, given)) = pending.pop() {
            if seen.contains(&(declaration, given.clone())) {
                continue;
            }
            seen.push((declaration, given.clone()));
            if declaration != wanted {
                pending.extend(self.required_supertraits(declaration, &given, &this));
            } else if self.arguments_fit(Vec::new(), None, &given, &asked) {
                return true;
            }
        }
        false
    }

    /// The argument `written` in the trait `trait_declaration` stands for: `Self` is `this`, any other argument is read and
    /// given the arguments `under` of the trait.
    fn read_in_trait(&mut self, written: &GenericArgumentNode, trait_declaration: DeclarationId, this: &CheckedType, under: &Substitution) -> Option<GenericValue> {
        let design = self.checker.state.design;
        let is_self = matches!(written, GenericArgumentNode::Type(ty) if matches!(&design.type_node(*ty).kind, BodyTypeKind::Path(path) if design.path_node(*path).segments.len() == 1 && design.path_node(*path).segments[0].name.text == crate::msl::words::PathWord::SELF_TYPE)
            && design.type_resolution(*ty) == PomResolution::Declaration(trait_declaration));
        if is_self {
            return Some(GenericValue::Type(this.clone()));
        }
        self.bound_value(written).map(|value| under.folded_value(&self.checker.state.result, &value))
    }

    /// The arguments of `trait_declaration` written as `given`, completed by the defaults of the parameters left out, types
    /// and constants alike, each default read under the arguments before it (`V = X`) with `Self` as `this`.
    fn with_defaults(&mut self, trait_declaration: DeclarationId, mut given: Vec<GenericValue>, this: &CheckedType) -> Vec<GenericValue> {
        let signature = GenericSignature::of(self.checker.state.design, trait_declaration);
        let defaults: Vec<Option<GenericArgumentNode>> = signature.parameters().iter().map(|parameter| match parameter.default {
            Some(ParameterDefault::Type(default)) => Some(GenericArgumentNode::Type(default)),
            Some(ParameterDefault::Const(default)) => Some(GenericArgumentNode::Const(default)),
            None => None,
        }).collect();
        for default in defaults.into_iter().skip(given.len()) {
            let under = Substitution::of(&signature, &given);
            let Some(read) = default.and_then(|default| self.read_in_trait(&default, trait_declaration, this, &under)) else { break };
            given.push(read);
        }
        given
    }

    /// The supertraits `trait_declaration` requires when written with `given` as its arguments: each clause's trait with the
    /// arguments the clause writes, types and constants by position, read under `given`, with `Self` as `this`.
    fn required_supertraits(&mut self, trait_declaration: DeclarationId, given: &[GenericValue], this: &CheckedType) -> Vec<(DeclarationId, Vec<GenericValue>)> {
        let design = self.checker.state.design;
        let DeclarationKind::Trait(data) = &design.declaration_data(trait_declaration).kind else { return Vec::new() };
        let under = Substitution::of(&GenericSignature::of(design, trait_declaration), given);
        let mut clauses = Vec::new();
        for path in &data.supertraits {
            let Some(segment) = design.path_node(*path).segments.last() else { continue };
            let PomResolution::Declaration(supertrait) = segment.resolution else { continue };
            if !matches!(design.declaration_data(supertrait).kind, DeclarationKind::Trait(_)) {
                continue;
            }
            let written: Vec<GenericArgumentNode> = match &segment.arguments {
                Some(GenericArgumentsNode::Angle { arguments, .. }) => arguments.clone(),
                _ => Vec::new(),
            };
            let read: Option<Vec<GenericValue>> = written.iter().map(|argument| self.read_in_trait(argument, trait_declaration, this, &under)).collect();
            if let Some(read) = read {
                clauses.push((supertrait, self.with_defaults(supertrait, read, this)));
            }
        }
        clauses
    }

    /// The nature parameter a carrier or a node of `ty` is of (`w: W` with `W: Nature + Resolve<Driven>`), `None` for any
    /// other type.
    fn nature_parameter_of(&self, ty: &CheckedType) -> Option<DeclarationId> {
        let (CheckedType::Carrier { nature, .. } | CheckedType::Node(nature)) = ty else { return None };
        matches!(self.checker.state.design.declaration_data(*nature).kind, DeclarationKind::GenericParam(_)).then_some(*nature)
    }

    /// Whether the type parameter `param` is bounded by the `std` trait `item`.
    fn parameter_bounded_by(&mut self, param: DeclarationId, item: LanguageItem) -> bool {
        let wanted = self.checker.state.design.language_items().declaration(item);
        self.checker.generics().bounds_of(param).iter().any(|bound| matches!(bound, GenericBound::Trait { declaration: decl, .. } if Some(*decl) == wanted))
    }
}

impl GenericsSolver<'_, '_> {
    /// The bounds written on the type parameter `param`, in order.
    pub(in crate::types) fn bounds_of(&self, param: DeclarationId) -> Vec<GenericBound> {
        let mut found: Vec<GenericBound> = match &self.state.design.declaration_data(param).kind {
            DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) => GenericSignature::written_bounds(self.state.design, bounds),
            _ => Vec::new(),
        };
        // §3.1.2: the parameters of an `impl` take their bounds from the declaration of the type it is written for
        found.extend(self.inherited_bounds(param));
        found
    }

    /// Whether the type parameter `param` is bounded by `Probe`, the bound of a reference to a branch (§14.2.2).
    pub(in crate::types) fn is_probe_bounded(&self, param: DeclarationId) -> bool {
        self.bounds_of(param).iter().any(|bound| matches!(bound, GenericBound::Trait { declaration, .. } if self.state.design.language_items().item(*declaration) == Some(LanguageItem::Probe)))
    }

    /// The bounds the declaration gives the parameter `param` of an `impl` (`impl<T> Window<T>` with
    /// `struct Window<T: PartialOrd>`): those of the declaration's parameter written at the same place.
    fn inherited_bounds(&self, param: DeclarationId) -> Vec<GenericBound> {
        let Some(owner) = self.state.design.declaration_data(param).parent else { return Vec::new() };
        let DeclarationKind::Impl(data) = &self.state.design.declaration_data(owner).kind else { return Vec::new() };
        let crate::pom::BodyTypeKind::Path(path) = &self.state.design.type_node(data.self_value_type).kind else { return Vec::new() };
        let Some(segment) = self.state.design.path_node(*path).segments.last() else { return Vec::new() };
        let (PomResolution::Declaration(target), Some(crate::pom::GenericArgumentsNode::Angle { arguments: args, .. })) = (segment.resolution, &segment.arguments) else { return Vec::new() };
        let written = args.iter().position(|arg| matches!(arg, crate::pom::GenericArgumentNode::Type(ty) if matches!(self.state.design.type_resolution(*ty), PomResolution::Declaration(decl) if decl == param)));
        let declared = GenericSignature::of(self.state.design, target);
        written.and_then(|at| declared.parameters().get(at)).map_or_else(Vec::new, |parameter| parameter.bounds.clone())
    }

    /// The type of one input of an `Fn` bound: a bundle input (`Fn(Cell)`, `Fn(flip Cell)`) is named by its `struct`, as a port of that
    /// bundle is; the view is the bound's own, read with [`GenericsSolver::callable_views`].
    pub(super) fn bound_input_type(&mut self, input: BodyTypeId) -> Option<CheckedType> {
        if matches!(self.state.design.type_node(input).kind, BodyTypeKind::Flip(_)) {
            return self.modules().bundle_type(input);
        }
        let outer = self.state.modules.replace_naming_bundle(true);
        let lowered = self.expressions().lower_type(input);
        self.state.modules.replace_naming_bundle(outer);
        lowered
    }

    /// The function type `Fn(inputs) -> output` a callable bound writes, `None` when a type in it
    /// is refused (the refusal is reported where the bound is read).
    pub(super) fn callable_type(&mut self, inputs: &[BodyTypeId], output: Option<BodyTypeId>) -> Option<CheckedType> {
        let inputs: Option<Vec<CheckedType>> = inputs.iter().map(|input| self.bound_input_type(*input)).collect();
        let output = match output {
            Some(output) => self.expressions().lower_type(output)?,
            None => CheckedType::Unit,
        };
        Some(CheckedType::Fn(inputs?, Box::new(output), Capture::nothing()))
    }

    /// The function parameter or binding `callee` names when its type is a type parameter bound by `Fn`.
    pub(in crate::types) fn callable_parameter(&mut self, callee: BodyExpressionId) -> Option<DeclarationId> {
        let Some(PomResolution::Declaration(decl)) = self.expressions().callee_resolution(callee) else { return None };
        if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Param(_)) {
            return self.module_param_callable(decl).map(|_| decl);
        }
        let Some(CheckedType::Param(param)) = self.modules().binding_type(decl) else { return None };
        self.callable_of(param).map(|_| decl)
    }

    /// Whether `callee` is a param whose type is a type parameter with an `Fn(..)` bound, though the bound did not type (an input
    /// that failed to lower): the failure is already reported.
    pub(in crate::types) fn fn_bound_failed(&mut self, callee: BodyExpressionId) -> bool {
        let Some(PomResolution::Declaration(decl)) = self.expressions().callee_resolution(callee) else { return false };
        let DeclarationKind::Param(data) = &self.state.design.declaration_data(decl).kind else { return false };
        matches!(self.expressions().lower_type(data.value_type), Some(CheckedType::Param(parameter)) if crate::types::GenericSignature::is_callable(self.state.design, parameter))
    }

    /// The function type the `Fn(P)` bound of a param's type gives it: a param `cell: C` of a generic module whose `C` is bound by
    /// `Fn(P)` holds a template of a module, called with the connections of `P` (§8.4.1, §8.4.4).
    pub(in crate::types) fn module_param_callable(&mut self, param: DeclarationId) -> Option<CheckedType> {
        let DeclarationKind::Param(data) = &self.state.design.declaration_data(param).kind else { return None };
        match self.expressions().lower_type(data.value_type)? {
            CheckedType::Param(parameter) => self.callable_of(parameter),
            _ => None,
        }
    }

    /// A call of a value of a type parameter bounded by `Fn(A) -> R`: a function value, whose arguments the one binder binds
    /// by position (§3.2.16, `E0140` for a named one), checked against the bound's inputs.
    pub(in crate::types) fn call_through_bound(&mut self, expr: BodyExpressionId, parameter: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        if matches!(self.state.design.declaration_data(parameter).kind, DeclarationKind::Param(_)) {
            let Some(CheckedType::Fn(params, result, _)) = self.module_param_callable(parameter) else { return None };
            let name = self.state.design.declaration_data(parameter).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            self.expressions().function_value_arguments_fit(expr, name, params.len(), args)?;
            let views = self.callable_views(parameter);
            self.connect_through_bound(expr, &params, &views, args)?;
            return Some(*result);
        }
        self.expressions().local_call(expr, parameter, args)
    }

    /// The connections of a placement through a template param bounded by `Fn(P)` (§8.4.5): a node input takes what a port of
    /// that nature takes at a placement, a node of a compatible nature or `gnd` (§8.1.10, `connect`); any other input is an
    /// argument of its type, and a carrier given to one may be the instance's to drive. `None` after an arity mismatch.
    fn connect_through_bound(&mut self, expr: BodyExpressionId, params: &[CheckedType], views: &[BundleView], args: &[BodyArgument]) -> Option<()> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        if args.len() != params.len() {
            self.expressions().arity_mismatch(file, span, params.len(), args);
            return None;
        }
        for (position, (arg, ty)) in args.iter().zip(params).enumerate() {
            match ty {
                CheckedType::Node(_) => {
                    let Some(found) = self.expressions().infer(arg.value) else { continue };
                    self.modules().connect(arg.value, &format!("the node input {} of the `Fn` bound", position + 1), ty, &found);
                }
                // an expression at a carrier input is the anonymous definition of an `in` port (§8.2.9); elaboration refuses it where the
                // module placed has the port `out`
                _ if ty.is_carrier_element() && self.modules().carrier_named(arg.value).is_none() => self.modules().connect_reference(arg.value, None, ty),
                _ if self.modules().is_bundle_type(ty) => self.modules().connect_bundle_input(arg.value, ty, views.get(position).copied().unwrap_or(BundleView::Producer), position),
                _ => {
                    self.expressions().check_argument(arg.value, ty);
                    self.modules().hand_over_by_instance(arg.value);
                }
            }
        }
        Some(())
    }

    /// The function type a type parameter's `Fn(A) -> R` bound gives its values, `None` without one.
    pub(in crate::types) fn callable_of(&mut self, param: DeclarationId) -> Option<CheckedType> {
        let (inputs, output) = self.callable_bound(param)?;
        self.callable_type(&inputs, output)
    }

    /// The inputs and the result an `Fn(A) -> R` bound of the type parameter `param` writes.
    fn callable_bound(&self, param: DeclarationId) -> Option<(Vec<BodyTypeId>, Option<BodyTypeId>)> {
        self.bounds_of(param).into_iter().find_map(|bound| match bound {
            GenericBound::Callable { inputs, output } => Some((inputs, output)),
            _ => None,
        })
    }

    /// The view each input of the `Fn` bound of the template param `param` takes a bundle in (`Fn(Pipe)` a producer, `Fn(flip Pipe)`
    /// a consumer, §7 rules 3 to 5), in order.
    fn callable_views(&mut self, param: DeclarationId) -> Vec<BundleView> {
        let DeclarationKind::Param(data) = &self.state.design.declaration_data(param).kind else { return Vec::new() };
        let Some(CheckedType::Param(parameter)) = self.expressions().lower_type(data.value_type) else { return Vec::new() };
        let inputs = self.callable_bound(parameter).map(|(inputs, _)| inputs).unwrap_or_default();
        inputs.iter().map(|input| BundleView::of_port(self.state.design, None, *input)).collect()
    }

    /// The type parameter a path owner names (`T` of `T::WIDTH`), when it is one.
    pub(in crate::types) fn parameter_owner(&self, owner: PomResolution) -> Option<DeclarationId> {
        match owner {
            PomResolution::Declaration(decl) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::GenericParam(GenericParamData::Type { .. })) => Some(decl),
            _ => None,
        }
    }

    /// `T::WIDTH` of a type parameter bound by `Repr`: a `u32`, known when `T` is (§2); without the
    /// bound it is `E0161` naming it.
    pub(in crate::types) fn parameter_width(&mut self, param: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        self.require_bound(param, &GenericBound::Repr, "WIDTH", file, span)?;
        Some(CheckedType::UnsignedInteger(32))
    }

    /// `x.encode()` on a value of a type parameter bound by `Repr`: the `[bool; T::WIDTH]` of its
    /// levels (§2); `E0161` without the bound.
    pub(super) fn parameter_encode(&mut self, param: DeclarationId, args: &[BodyArgument], file: FileId, span: Span) -> Option<CheckedType> {
        self.require_bound(param, &GenericBound::Repr, "encode", file, span)?;
        if !args.is_empty() {
            self.expressions().arity_mismatch(file, span, 0, args);
            return None;
        }
        Some(CheckedType::Array(Box::new(CheckedType::Bool), Length::Generic(ConstTerm::Width(Box::new(CheckedType::Param(param))))))
    }

    /// `T::decode(levels)` on a type parameter bound by `Repr`: an `Option<T>` from `[bool; T::WIDTH]`
    /// (§2); `E0161` without the bound. `None` when `callee` is not such a path.
    pub(in crate::types) fn parameter_decode(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<Option<CheckedType>> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let segments = self.state.design.path_node(*path).segments.clone();
        let [owner, member] = segments.as_slice() else { return None };
        let param = self.parameter_owner(owner.resolution).filter(|_| self.state.design.language_items().names(member.resolution, LanguageItem::ReprDecode))?;
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        if self.require_bound(param, &GenericBound::Repr, "decode", file, span).is_none() {
            return Some(None);
        }
        let levels = CheckedType::Array(Box::new(CheckedType::Bool), Length::Generic(ConstTerm::Width(Box::new(CheckedType::Param(param)))));
        if args.len() != 1 {
            self.expressions().arity_mismatch(file, span, 1, args);
            return Some(None);
        }
        self.expressions().check_argument(args[0].value, &levels);
        Some(CheckedType::optional(self.state.design, CheckedType::Param(param)))
    }

    /// The call `call` (the expression, its receiver) of the method `name` a bound gives the type parameter `param`, one of
    /// `candidates` (`trait_member_candidates`): `E0164` naming them when they are several. The result of the call, `None` in it after
    /// a diagnostic; `None` when there is no candidate.
    pub(in crate::types) fn bound_method_call(&mut self, param: DeclarationId, name: &str, candidates: Vec<(DeclarationId, Option<TraitArguments>)>, args: &[BodyArgument], call: (BodyExpressionId, BodyExpressionId)) -> Option<Option<CheckedType>> {
        let functions: Vec<DeclarationId> = candidates.iter().map(|(function, _)| *function).collect();
        let chosen = match MethodCandidates::of(functions) {
            MethodCandidates::Ambiguous(functions) => {
                // each candidate is named by its trait with the arguments its bound gives it (`A<3, u8>`, `A<2, u8>`)
                let design = self.state.design;
                let named: Vec<String> = functions.iter().zip(&candidates).map(|(function, (_, given))| {
                    let owner = design.declaration_data(*function).parent.and_then(|parent| design.declaration_data(parent).name.as_ref()).map_or_else(|| "a trait".to_string(), |written| written.text.clone());
                    match given.as_ref().filter(|given| !given.values.is_empty()) {
                        Some(given) => format!("{owner}<{}>", given.values.iter().map(|value| value.name(design)).collect::<Vec<_>>().join(", ")),
                        None => owner,
                    }
                }).collect();
                self.expressions().report_ambiguous(call.0, &CheckedType::Param(param), name, &named, "bound the parameter by one use of each trait that gives the method");
                candidates.into_iter().next()
            }
            _ => candidates.into_iter().next(),
        };
        let (function, trait_arguments) = chosen?;
        // the arguments the bound gives the trait's own parameters (`C: Convert<f64>`, `X: A<3, u8>`), types and constants
        // by position, replace them in the signature, and the elaborator picks the `impl` whose arguments fit them (GN-04)
        if let (Some(wanted), Some(trait_decl)) = (trait_arguments.filter(|wanted| !wanted.values.is_empty()), self.state.design.declaration_data(function).parent) {
            let signature = self.generic_signature(trait_decl);
            self.state.generics.bound_substitution = Some(Substitution::of(&signature, &wanted.values));
            self.state.result.bound_arguments.insert(call.0, wanted);
        }
        Some(self.expressions().method_call_of(call.0, call.1, &CheckedType::Param(param), function, args))
    }

    /// A method call on a value of the type parameter `param`: what its bounds give, else `E0161`
    /// naming the method, the parameter and the bound that would give it. The arguments are still
    /// typed, so the one mistake is one diagnostic.
    pub(in crate::types) fn parameter_method(&mut self, param: DeclarationId, name: &str, method_span: Span, args: &[BodyArgument], file: FileId, call: (BodyExpressionId, BodyExpressionId)) -> Option<CheckedType> {
        // a method a project trait gives: through a bound of the parameter, or the trait itself for its `Self`
        let candidates = self.trait_member_candidates(param, AssociatedName::function(name));
        if let Some(called) = self.bound_method_call(param, name, candidates, args, call) {
            return called;
        }
        if self.state.design.is_library_name(name, LanguageItem::ReprEncode) && BoundCheck::new(self).parameter_has(param, LanguageItem::Repr) {
            return self.parameter_encode(param, args, file, method_span);
        }
        let parameter = CheckedType::Param(param).name(self.state.design);
        let hint = if crate::msl::diagnostic::RemovedNames::is_copy_method(name) {
            "; every value is copied; delete the name".to_string()
        } else if let Some(bound) = self.bound_giving(name) {
            format!("; `{name}` comes from `{bound}`: add `{parameter}: {bound}`")
        } else {
            String::new()
        };
        self.method_no_bound_gives(param, (name, &hint), (file, method_span), args)
    }

    /// The call `call` (the expression, its receiver) of the trait's own function `function`, which a path names, on a value of the type
    /// parameter `param`: through the bound that gives the trait, with the arguments the bound gives it, as by the dot
    /// (`T: Add` alone is `Add<T, T>`). A parameter with no bound that gives the trait has no such function by either
    /// spelling (§3 rule 9), whatever `impl` its arguments may meet: `E0161`.
    pub(in crate::types) fn parameter_trait_path_call(&mut self, param: DeclarationId, function: DeclarationId, args: &[BodyArgument], call: (BodyExpressionId, BodyExpressionId)) -> Option<CheckedType> {
        let design = self.state.design;
        let named = |declaration: DeclarationId| design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let name = named(function);
        let mut candidates = self.trait_member_candidates(param, AssociatedName::function(&name));
        candidates.retain(|(candidate, _)| *candidate == function);
        if let Some(called) = self.bound_method_call(param, &name, candidates, args, call) {
            return called;
        }
        // the bound `Repr` is no trait bound of the lookup: its `encode` is the trait's own function
        if design.language_items().item(function) == Some(LanguageItem::ReprEncode) && BoundCheck::new(self).parameter_has(param, LanguageItem::Repr) {
            return self.expressions().method_call_of(call.0, call.1, &CheckedType::Param(param), function, args);
        }
        let parameter = CheckedType::Param(param).name(design);
        let hint = design.declaration_data(function).parent.map_or_else(String::new, |declaring| format!("; `{name}` comes from `{0}`: add `{parameter}: {0}`", named(declaring)));
        let at = (self.expressions().file_of_expression(call.0), design.expression_node(call.0).span);
        self.method_no_bound_gives(param, (&name, &hint), at, args)
    }

    /// `E0161` at `at` for the method `name` of a value of the type parameter `param` that no bound gives, `hint` what would give it.
    /// The arguments are still typed, so the one mistake is one diagnostic. Always `None`.
    fn method_no_bound_gives(&mut self, param: DeclarationId, (name, hint): (&str, &str), (file, span): (FileId, Span), args: &[BodyArgument]) -> Option<CheckedType> {
        let given: Vec<String> = self.bounds_of(param).iter().map(|bound| self.bound_name(bound)).collect();
        let parameter = CheckedType::Param(param).name(self.state.design);
        let reason = if given.is_empty() { format!("`{parameter}` has no bound that gives it") } else { format!("the bounds {} of `{parameter}` do not give it", given.join(" + ")) };
        let message = format!("no method `{name}` on `{parameter}`: {reason} (§3 rule 9){hint}");
        self.coded(file, "E0161", span, message, "a method no bound gives");
        for arg in args {
            self.expressions().infer(arg.value);
        }
        None
    }

    /// The items `name` (functions, or constants) the traits give a value of the type parameter `param`, one per trait and
    /// arguments: the rank-2 candidates of §3.7.8 for a parameter, collected by the one lookup from the traits that bound it, or
    /// from the trait itself when `param` is a trait's own `Self`. Two of them are `E0164` at the caller. Each comes with the
    /// arguments the bound gives the trait, types and constants, the defaults filled; a supertrait's are those its clause writes
    /// under them (`X: B<2, u8>` with `B<const M: usize, T>: A<{ M + 1 }, T>` gives `A` the arguments `3, u8`). A trait's own
    /// `Self` has the trait's own parameters.
    pub(in crate::types) fn trait_member_candidates(&mut self, param: DeclarationId, name: AssociatedName<'_>) -> Vec<(DeclarationId, Option<TraitArguments>)> {
        let this = CheckedType::Param(param);
        // inside a trait, `Self` has the trait with the trait's own parameters (`Self: A<N, T>`): the instance of a default body
        // gives them the arguments of the `impl` it runs for
        let own = matches!(self.state.design.declaration_data(param).kind, DeclarationKind::Trait(_)).then(|| {
            let parameters = GenericSignature::of(self.state.design, param).parameters().to_vec();
            let values = parameters.iter().map(|parameter| match parameter.kind {
                super::generics::ParameterKind::Const(_) => GenericValue::Const(ConstTerm::Param(parameter.declaration)),
                super::generics::ParameterKind::Type | super::generics::ParameterKind::Nature => GenericValue::Type(CheckedType::Param(parameter.declaration)),
            }).collect();
            (param, Some(TraitArguments { values, through: Substitution::new() }))
        });
        let mut seeds: Vec<(DeclarationId, Option<TraitArguments>)> = own.into_iter().collect();
        for bound in self.bounds_of(param) {
            // a trait of the language written as a bound (`T: Default`) is that trait, with no argument written
            let (declaration, arguments) = match bound {
                GenericBound::Trait { declaration, arguments } => (declaration, arguments),
                GenericBound::Library(item) => match self.state.design.language_items().declaration(item) {
                    Some(declaration) => (declaration, Vec::new()),
                    None => continue,
                },
                _ => continue,
            };
            let values = BoundCheck::new(self).written_values(declaration, &arguments, &this);
            seeds.push((declaration, values.map(|values| TraitArguments { values, through: Substitution::new() })));
        }
        self.seeded_candidates(seeds, &this, name)
    }

    /// The items `name` of the traits `seeds` and of the traits they require, one per trait and arguments, each with the
    /// arguments its seed or its supertrait clause gives it, read for the type `this` (§3.7.3, §3.7.8): what a bound, or the
    /// trait of an `impl` its `Self` is read through, gives.
    pub(in crate::types) fn seeded_candidates(&mut self, seeds: Vec<(DeclarationId, Option<TraitArguments>)>, this: &CheckedType, name: AssociatedName<'_>) -> Vec<(DeclarationId, Option<TraitArguments>)> {
        let (lookup, table) = (std::rc::Rc::clone(&self.state.lookup), std::rc::Rc::clone(&self.state.traits));
        let design = self.state.design;
        lookup.bound_candidates(seeds, name, &mut |trait_declaration, given| {
            // each clause is its own requirement: `A<{ M + 1 }, u8> + A<M, u8>` gives `A` twice
            let mut reached: Vec<(DeclarationId, Option<TraitArguments>)> = match given {
                Some(given) => {
                    let mut through = given.through.clone();
                    for (parameter, value) in Substitution::of(&GenericSignature::of(design, trait_declaration), &given.values).entries() {
                        through.bind(parameter, value.clone());
                    }
                    let read = BoundCheck::new(self).required_supertraits(trait_declaration, &given.values, this);
                    read.into_iter().map(|(supertrait, values)| (supertrait, Some(TraitArguments { values, through: through.clone() }))).collect()
                }
                None => Vec::new(),
            };
            for supertrait in table.supertraits(trait_declaration) {
                if !reached.iter().any(|(read, _)| *read == supertrait) {
                    reached.push((supertrait, None));
                }
            }
            reached
        })
    }

    /// `E0161` unless the bounds of `param` include `bound`; `Some(())` when they do.
    fn require_bound(&mut self, param: DeclarationId, bound: &GenericBound, member: &str, file: FileId, span: Span) -> Option<()> {
        if BoundCheck::new(self).satisfies(&CheckedType::Param(param), bound) {
            return Some(());
        }
        let parameter = CheckedType::Param(param).name(self.state.design);
        let needed = self.bound_name(bound);
        let message = format!("`{parameter}::{member}` needs the bound `{needed}`, which the bounds of `{parameter}` do not give (§3 rule 9): add `{parameter}: {needed}`");
        self.coded(file, "E0161", span, message, "a member no bound gives");
        None
    }

    /// The bound as it is written, for messages.
    pub(in crate::types) fn bound_name(&self, bound: &GenericBound) -> String {
        match bound {
            GenericBound::Trait { declaration: decl, .. } => self.state.design.declaration_data(*decl).name.as_ref().map_or_else(|| "a trait".to_string(), |n| n.text.clone()),
            GenericBound::Library(item) => self.library_trait_name(*item),
            GenericBound::Repr => self.library_trait_name(LanguageItem::Repr),
            GenericBound::Nature => "Nature".to_string(),
            GenericBound::Resolve { arguments } => {
                let written: Vec<String> = arguments.iter().map(|argument| self.written_type_name(*argument)).collect();
                let name = self.library_trait_name(LanguageItem::Resolve);
                if written.is_empty() { name } else { format!("{name}<{}>", written.join(", ")) }
            }
            GenericBound::Callable { .. } => "Fn".to_string(),
        }
    }

    /// The name a type is written with: the last segment of its path, `_` for any other form.
    fn written_type_name(&self, ty: BodyTypeId) -> String {
        match &self.state.design.type_node(ty).kind {
            crate::pom::BodyTypeKind::Path(path) => self.state.design.path_node(*path).segments.last().map_or_else(|| "_".to_string(), |segment| segment.name.text.clone()),
            _ => "_".to_string(),
        }
    }

    /// The library bound whose trait has a function `name` the parameter's values reach through it (`encode` and
    /// `decode` of `Repr`, `default` of `Default`), when one does.
    fn bound_giving(&self, name: &str) -> Option<String> {
        [LanguageItem::Repr, LanguageItem::Default].into_iter().find(|item| self.library_item_named(*item, name).is_some_and(|found| matches!(self.state.design.declaration_data(found).kind, DeclarationKind::Fn(_)))).map(|item| self.library_trait_name(item))
    }

    /// The item `name` of the library trait `item`, `None` when `std` declares no such trait or it has no such item.
    fn library_item_named(&self, item: LanguageItem, name: &str) -> Option<DeclarationId> {
        self.state.traits.item(self.state.design.language_items().declaration(item)?, name)
    }

    /// The name of the library trait `item` as its declaration writes it.
    fn library_trait_name(&self, item: LanguageItem) -> String {
        self.state.design.language_items().declaration(item).and_then(|decl| self.state.design.declaration_data(decl).name.as_ref()).map_or_else(|| format!("{item:?}"), |name| name.text.clone())
    }
}
