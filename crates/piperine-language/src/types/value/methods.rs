//! `self`, methods, `Self` and associated items (part I §3.1, §3.7): a `self` parameter of
//! an `impl` is the type the `impl` is written for, `Self` names that type, a method call on a value
//! resolves through the inherent `impl` of its type and then through the traits that give the name
//! (§3.7.8), and `Type::f` and `Type::NAME` name an associated function and a constant.

use crate::msl::Span;
use crate::pom::{LanguageItem, BodyArgument, BodyExpressionKind, DeclarationId, DeclarationKind, BodyExpressionId, FileId, FnParamData};

use crate::types::generics::bounds::BoundCheck;
use super::visibility::MemberVisibility;
use super::ExpressionTyping;
use super::literal_variables::WidthChoice;
use super::call::CallParameters;
use crate::types::generics::inference::{BoundedCall, Inference};
use crate::types::generics::GenericsSolver;
use crate::types::traits::derives::DerivedTrait;
use crate::types::traits::reference_ranks::ReferenceRanks;
use crate::types::{TraitArguments, GenericSignature};
use crate::types::{Builtin, Callee, CalleeMethod, CheckedType, ConstTerm, GenericBound, GenericValue, Instantiation, IntrinsicBinding, Length, MethodCandidates, Nominal, Substitution};

/// How `open_receiver_choice` words the `E0181` of a call whose receiver two impls take: what is given the open float
/// (`the method \`f\` is given to`, `the trait function \`eq\` is given`) and the label at the call.
pub(super) struct OpenReceiverRefusal {
    /// The subject of the message, up to the float literal it is given.
    pub(super) named: String,
    /// The label at the call's span.
    pub(super) label: &'static str,
}

/// One alternative of a call that chooses among `impl`s (§1.4.2): the `impl` (`None` for a function whose owner is no
/// `impl`), the function it gives the call (its own or the trait's default) and the self type it reads the receiver as. The
/// candidate is the `impl`, never the function: a default method is the method of each `impl` that does not write it.
#[derive(Clone)]
pub(super) struct ImplCandidate {
    /// The `impl` that gives the function.
    pub(super) entry: Option<DeclarationId>,
    /// The function the `impl` gives the call.
    pub(super) function: DeclarationId,
    /// The self type the `impl` reads the receiver as.
    pub(super) own: CheckedType,
}

impl ExpressionTyping<'_, '_> {
    /// The type of the `self` parameter `param` of the function `function`: the type of its `impl`, or
    /// the trait for a function declared in a trait (`Self` there is opaque until an `impl` gives
    /// it). `self` outside an `impl` and a trait, or not the first parameter, is `E0187`.
    pub(in crate::types) fn self_parameter(&mut self, function: DeclarationId, param: DeclarationId) -> Option<CheckedType> {
        let data = self.state.design.declaration_data(param);
        let (file, span) = (data.file, data.span);
        let first = self.state.design.declaration_data(function).children.iter().find(|child| matches!(self.state.design.declaration_data(**child).kind, DeclarationKind::FnParam(_))) == Some(&param);
        let owner = self.state.design.declaration_data(function).parent;
        let Some(owner) = owner.filter(|owner| matches!(self.state.design.declaration_data(*owner).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_))) else {
            self.coded(file, "E0187", span, "`self` is the first parameter of a function in an `impl` or a trait, and this one is in neither (§3.7)".to_string(), "`self` outside an `impl`");
            return None;
        };
        if !first {
            self.coded(file, "E0187", span, "`self` must be the first parameter of its function (§3.1)".to_string(), "`self` is not first");
            return None;
        }
        self.self_type(owner, file, span)
    }

    /// `Self` in an `impl` or a trait: the type the `impl` is written for; for a trait, the trait's
    /// own opaque type. `None` after a refusal.
    pub(super) fn self_type(&mut self, owner: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        match &self.state.design.declaration_data(owner).kind {
            DeclarationKind::Impl(data) => {
                let self_ty = data.self_value_type;
                // `impl Diff { fn vd(self) }`: `self` is a handle to the bundle (§7 rule 13)
                if self.state.design.bundle_struct_of_type(self_ty).is_some() {
                    return self.modules().bundle_type(self_ty);
                }
                self.lower_type(self_ty)
            }
            DeclarationKind::Trait(_) => Some(CheckedType::Param(owner)),
            _ => {
                // `Self` names nothing outside an `impl` or a trait (§3.7.1)
                self.coded(file, "E0161", span, "cannot find `Self` in this scope: it names a type only inside an `impl` or a trait (§3.7.1)".to_string(), "not found in this scope");
                None
            }
        }
    }

    /// What the generic parameters of the `impl` of `function` are replaced by for a receiver of type `recv_ty`:
    /// the receiver's type is unified with the `impl`'s self type (`Window<T>` against `Window<f64>`), with the instantiation
    /// of the `impl` a call of the method is, and a parameter the receiver leaves open is given by the arguments `args` passed
    /// for `rest`. Empty and no instantiation for a function of an `impl` with no parameter; `E0181` naming one neither gives.
    fn impl_substitution(&mut self, function: DeclarationId, (own, rest): (&CheckedType, &[CheckedType]), (recv, recv_ty, args): (BodyExpressionId, &CheckedType, &[BodyArgument]), (file, span): (FileId, Span)) -> Option<(Substitution, Option<Instantiation>)> {
        let Some(owner) = self.state.design.declaration_data(function).parent.filter(|owner| matches!(self.state.design.declaration_data(*owner).kind, DeclarationKind::Impl(_)) && self.state.design.declaration_data(*owner).generics_span.is_some()) else { return Some((Substitution::new(), None)) };
        let signature = self.generics().generic_signature(owner);
        let mut inference = Inference::new(&signature);
        let (aligned, given) = CallParameters::declared(self, function, 1, rest).aligned(rest, args);
        if recv_ty.is_open_integer() {
            // a literal receiver has no width to give (`3 & l`): an argument with a type of its own gives it first, and the literal
            // takes the self type that makes (§1.4.9)
            let (declared, typed): (Vec<CheckedType>, Vec<BodyArgument>) = aligned.iter().cloned().zip(given.iter().cloned()).filter(|(_, argument)| self.waiting_form(argument.value).is_none()).unzip();
            self.generics().open_argument_types(&mut inference, &declared, &typed);
        }
        inference.unify(own, recv_ty);
        // a parameter of the `impl` the receiver leaves open is given by the arguments (`k` of `a.shl(k)`, §3.8.5)
        self.generics().open_argument_types(&mut inference, &aligned, &given);
        // and one a bound writes by what the receiver holds (`T` of `impl<T: Repr, N: Discrete<T>> Read<T> for N`)
        self.generics().learn_through_bounds(&mut inference, &signature);
        // the name of a param has the history of its type, which the type itself has not (§3.7.7)
        let history = self.generics().history_of_a_param(own, recv);
        if let Some((wanted, held)) = &history {
            inference.unify(wanted, held);
        }
        // an argument no type of its parameter holds (`7` for a `Float<M>`) is refused at the argument, before a parameter it
        // leaves open is (§1.4.9)
        let (owned, owned_arguments): (Vec<CheckedType>, Vec<BodyArgument>) = aligned.iter().zip(&given).filter(|(declared, _)| inference.owns_every_parameter_of(declared)).map(|(declared, argument)| (declared.clone(), argument.clone())).unzip();
        self.generics().refuse_misfit_argument(&inference, &owned, &owned_arguments)?;
        let substitution = self.generics().complete_arguments(&mut inference, &signature, owner, function, file, span)?;
        let arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        // §3.8.7: the receiver's types satisfy the bounds of the `impl` (`impl<T: PartialEq, const N: usize> [T; N]`), checked
        // once the receiver and every argument have met their parameters
        let no_impl = Substitution::new();
        let is_met = history.is_some_and(|(wanted, held)| self.generics().substitute(&substitution, &wanted) == held);
        let judged = if is_met { self.generics().without_history_of(&signature, own) } else { signature };
        let call = BoundedCall { signature: &judged, item: function, outer: &no_impl, receiver: Some((recv_ty, own)), params: &aligned, arguments: &given, substitution: &substitution, at: (file, span) };
        self.generics().call_bounds_hold(&call, &arguments)?;
        Some((substitution, Some(Instantiation { item: owner, arguments })))
    }

    /// The one function the candidates `functions` all are: a trait's default that several of its `impl`s give is one
    /// candidate, whose `impl` the call's arguments choose (`default_trait_arguments`). `None` when they differ.
    fn one_default(functions: &[DeclarationId]) -> Option<DeclarationId> {
        let (first, rest) = functions.split_first()?;
        rest.iter().all(|function| function == first).then_some(*first)
    }

    /// `Tr::f(x, ..)` and `T::f(x, ..)`: a trait's function called by its path (§3.7.8). The first
    /// argument is the `self`; the implementation is the one of its type, or, for a value of a type
    /// parameter, the trait's own function. `E0187` when the type does not implement the trait. `callee` is the path: the type it
    /// names is the receiver's.
    pub(super) fn trait_path_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        // the first argument is the `self`, so a call with none misses it (a function with no `self` is called through a type,
        // `associated_items.rs`)
        let Some((first, rest)) = args.split_first() else {
            self.arity_mismatch(file, span, self.parameter_count(function), args);
            return None;
        };
        if let Some(read) = self.carrier_trait_call(expr, function, first.value, rest).or_else(|| self.param_name_trait_call(expr, function, first.value, rest)) {
            return read;
        }
        let read_ty = self.infer(first.value)?;
        if !self.receiver_is_of_the_owner(callee, first.value, &read_ty) {
            for arg in rest {
                self.infer_refused_argument(arg.value);
            }
            return None;
        }
        // an open literal is of the type the path names, once held to it
        let read_ty = self.resolved(&read_ty);
        if let CheckedType::Param(parameter) = read_ty {
            return self.generics().parameter_trait_path_call(parameter, function, rest, (expr, first.value));
        }
        // §3.7.8: the path form chooses among the trait's impls the nature's first, then the value's
        let declared = self.modules().carrier_named(first.value).unwrap_or_else(|| read_ty.clone());
        let Ok(declared) = self.trait_path_receiver(expr, function, &declared, rest) else {
            for arg in rest {
                self.infer_refused_argument(arg.value);
            }
            return None;
        };
        let found = self.trait_path_items(function, &declared).map(|(items, receiver)| self.trait_path_choice(items, receiver, rest));
        let found = match found {
            Some((_, receiver, ArgumentChoice::Chosen(one) | ArgumentChoice::Untaken(one))) => Some((vec![one], receiver)),
            Some((items, receiver, choice)) if items.len() > 1 => {
                let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                self.unsettled_call(expr, &receiver, &name, &items, choice);
                for arg in rest {
                    self.infer_refused_argument(arg.value);
                }
                return None;
            }
            other => other.map(|(items, receiver, _)| (items, receiver)),
        };
        // the derive, or the parts, of the type is a candidate too, and the argument chooses (H.8)
        let found = found.map(|(items, receiver)| (items[0], receiver)).filter(|(item, receiver)| self.function_by_parts(*item, receiver, rest).is_none());
        let Some((item, recv_ty)) = found else {
            if let Some(called) = self.structural_method_call(expr, (first.value, &declared), function, rest) {
                return called;
            }
            let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
            self.checker.coded(file, "E0187", span, format!("`{}` does not implement the trait that gives `{name}` (§3.7.8)", read_ty.name(self.checker.state.design)), "a type that does not implement the trait");
            for arg in rest {
                self.infer_refused_argument(arg.value);
            }
            return None;
        };
        self.found_method_call(expr, (first.value, &recv_ty), item, rest)
    }

    /// Whether `receiver`, of type `read`, is of the type the callee path `callee` names: `S::f(x)` and `T::f(x)` call the function on
    /// an `S` or a `T` (§3.7.8), so an `x` of another type is `E0180`, through a parameter `E0187`, never the call of that type's own `impl`. A path through the
    /// trait names no type and takes any; `G::f(x)` with no arguments written takes any `G`.
    fn receiver_is_of_the_owner(&mut self, callee: BodyExpressionId, receiver: BodyExpressionId, read: &CheckedType) -> bool {
        let Some(owner) = self.path_owner_type(callee) else { return true };
        let fits = match (&owner, read) {
            (_, CheckedType::Never) | (CheckedType::Bool, CheckedType::Event) => true,
            (CheckedType::Struct(named) | CheckedType::Enum(named), CheckedType::Struct(own) | CheckedType::Enum(own)) if named.arguments.is_empty() => named.declaration == own.declaration,
            // a type the checker holds as its own (`Range`, `Iterator`) is judged by the `impl` its values choose
            (CheckedType::Struct(named), _) if self.state.design.declaration_data(named.declaration).kind.is_intrinsic() => true,
            _ => self.state.literals.takes(read, &owner),
        };
        if !fits {
            let (file, span) = (self.file_of_expression(receiver), self.state.design.expression_node(receiver).span);
            // `T::f(x)` is a call through a bound (§3.2.18)
            let code = if self.is_called_by_a_trait(callee) { "E0187" } else { "E0180" };
            let (wanted, found) = (owner.name(self.state.design), read.name(self.state.design));
            self.mismatch_coded(file, span, code, &wanted, &found);
        }
        fits
    }

    /// The call `expr` of the method `function` the lookup of §3.7.8 found, on `recv` of type `recv_ty`: a method whose body the
    /// engine gives records the row its lowering is (`intrinsic_method_call`), any other is a call of its function. The dot and the
    /// path end here alike, so `Reversible::rev(r)` is `r.rev()`.
    pub(super) fn found_method_call(&mut self, expr: BodyExpressionId, (recv, recv_ty): (BodyExpressionId, &CheckedType), function: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        match self.engine_row(function) {
            Some(row) => self.intrinsic_method_call(expr, recv, recv_ty, function, row, args),
            None => self.method_call_of(expr, recv, recv_ty, function, args),
        }
    }

    /// The call `expr` of the trait's own function `function` (`PartialEq::eq(a, b)`, `a.lt(b)`) on `receiver`, a value and its type,
    /// that has the trait with no `impl` written: a struct or an enum by its derive, a tuple, an array and `()` by their parts
    /// (H.8 rules 2, 3 and 7). It is typed as the call of a bound that writes the trait alone, `PartialEq<Self, bool>`, and the
    /// instance runs the engine's operator over the parts, as it does for `a == b`. `None` when the type has no such trait.
    pub(super) fn structural_method_call(&mut self, expr: BodyExpressionId, (receiver, declared): (BodyExpressionId, &CheckedType), function: DeclarationId, args: &[BodyArgument]) -> Option<Option<CheckedType>> {
        let trait_declaration = self.trait_of_function(function)?;
        let which = self.state.design.language_items().item(trait_declaration).and_then(DerivedTrait::of_item)?;
        let own = ReferenceRanks::of(declared).into_iter().find(|own| self.trait_typing().has_by_parts(own, which))?;
        let values = BoundCheck::new(self).written_values(trait_declaration, &[], &own)?;
        let signature = self.generics().generic_signature(trait_declaration);
        self.state.generics.give_bound_substitution(Substitution::of(&signature, &values));
        self.state.result.bound_arguments.insert(expr, TraitArguments { values, through: Substitution::new() });
        self.trait_typing().reach_part_equal_functions(&own);
        let result = self.method_call_of(expr, receiver, &own, function, args);
        // a call refused before its signature was read leaves them unread
        self.state.generics.take_bound_substitution();
        if result.is_some() {
            self.state.result.callees.insert(expr, Callee::Bound { item: function });
        }
        Some(result)
    }

    /// The trait's own function when the call of `function`, that of an `impl`, on a `receiver` with the arguments `args` is the one the
    /// receiver's derive or its parts give: they take a value of the receiver's own type (`parts_take`).
    pub(super) fn function_by_parts(&mut self, function: DeclarationId, receiver: &CheckedType, args: &[BodyArgument]) -> Option<DeclarationId> {
        let design = self.state.design;
        let trait_declaration = self.trait_of_function(function)?;
        let item = design.language_items().item(trait_declaration)?;
        let name = design.declaration_data(function).name.as_ref()?;
        let [other] = args else { return None };
        if !self.parts_take(item, receiver, other.value) {
            return None;
        }
        self.state.traits.item(trait_declaration, &name.text)
    }

    /// The function `name` with a `self` that a trait of H.8 declares: what the dot calls on a type that has the trait by its parts.
    pub(super) fn structural_function(&self, name: &str) -> Option<DeclarationId> {
        DerivedTrait::ALL.into_iter().filter_map(|which| self.state.design.language_items().declaration(which.item())).filter_map(|declared| self.state.traits.item(declared, name)).find(|function| self.takes_self(*function))
    }

    /// The row of the engine the method `function` is, `None` for a function that has a body of its own.
    pub(super) fn engine_row(&self, function: DeclarationId) -> Option<CalleeMethod> {
        self.state.design.language_items().item(function).and_then(IntrinsicBinding::method)
    }

    /// The name and the span a refusal of the method the call `expr` calls is put at, with the arguments after the receiver: the
    /// method's name in `x.f(..)`, the whole call in `Tr::f(x, ..)`. `None` for an expression that is no call of a name.
    pub(super) fn called_name(&self, expr: BodyExpressionId) -> Option<(String, Span, Vec<BodyArgument>)> {
        let design = self.state.design;
        let node = design.expression_node(expr);
        match &node.kind {
            BodyExpressionKind::MethodCall { method, arguments, .. } => Some((method.text.clone(), method.span, arguments.clone())),
            BodyExpressionKind::Call { callee, arguments, .. } => {
                let BodyExpressionKind::Path(path) = &design.expression_node(*callee).kind else { return None };
                let name = design.path_node(*path).segments.last()?.name.text.clone();
                Some((name, node.span, arguments.iter().skip(1).cloned().collect()))
            }
            _ => None,
        }
    }

    /// What the arguments `rest` of a trait function called by its path choose among the `impl` functions `items` for the
    /// receiver `receiver`: one default of a generic trait that several of its `impl`s give is one function, as by the dot,
    /// whose `impl` the arguments choose (`default_trait_arguments`); two `impl`s of the trait are told apart by the call's
    /// arguments alone, as the method form's are, since the path names the trait, not its arguments (§3.7.8).
    fn trait_path_choice(&mut self, items: Vec<DeclarationId>, receiver: CheckedType, rest: &[BodyArgument]) -> (Vec<DeclarationId>, CheckedType, ArgumentChoice) {
        let items = Self::one_default(&items).map_or(items, |one| vec![one]);
        let choice = self.taking_arguments(&items, &receiver, rest);
        (items, receiver, choice)
    }

    /// The `impl` functions of the trait function `function` for a receiver of type `declared`, with the receiver they are
    /// for: the first of its reference ranks that some `impl` of the trait is written for (§3.7.8). `None` when none is.
    fn trait_path_items(&mut self, function: DeclarationId, declared: &CheckedType) -> Option<(Vec<DeclarationId>, CheckedType)> {
        self.trait_path_entries(function, declared).map(|(entries, receiver)| (entries.into_iter().map(|(_, item)| item).collect(), receiver))
    }

    /// The `impl`s of the trait function `function` for a receiver of type `declared`, each with its function, and the
    /// receiver they are for: the first of its reference ranks that some `impl` of the trait is written for (§3.7.8).
    fn trait_path_entries(&mut self, function: DeclarationId, declared: &CheckedType) -> Option<(Vec<(DeclarationId, DeclarationId)>, CheckedType)> {
        let table = std::rc::Rc::clone(&self.state.traits);
        ReferenceRanks::of(declared).into_iter().find_map(|receiver| {
            let entries = table.implementations(function, &receiver, &mut |ty, bound| BoundCheck::new(self).satisfies(ty, bound));
            let kept: Vec<(DeclarationId, DeclarationId)> = entries.into_iter().filter(|(entry, _)| BoundCheck::new(self).self_type_admits(*entry, &receiver)).collect();
            (!kept.is_empty()).then_some((kept, receiver))
        })
    }

    /// The receiver type the trait function `function` called by its path chooses its `impl` by, `declared` read by the one
    /// choice of a float width (`LiteralVariables::choose`): a width a `let` defaulted is `f64` (§1.4.2). The alternatives are
    /// the trait's `impl`s that take the receiver and, when more than one does, whose function takes the arguments `rest`, as
    /// an operator's impls are chosen (`accepting_arguments`): the one left settles the widths it fixes; two are `E0181` at the
    /// call naming them (§1.4.4): `Err` after it; none leaves the default `f64` for `E0187`.
    fn trait_path_receiver(&mut self, expr: BodyExpressionId, function: DeclarationId, declared: &CheckedType, rest: &[BodyArgument]) -> Result<CheckedType, ()> {
        let Some(lookups) = self.state.literals.lookups(declared) else { return Ok(self.state.literals.read_for_choice(declared)) };
        let mut candidates: Vec<(DeclarationId, DeclarationId)> = Vec::new();
        for reading in &lookups {
            candidates.extend(self.trait_path_entries(function, reading).map_or_else(Vec::new, |(found, _)| found));
        }
        let receiving = self.impls_taking_receiver(declared, &candidates);
        let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let args: Vec<BodyExpressionId> = rest.iter().map(|arg| arg.value).collect();
        let refusal = OpenReceiverRefusal { named: format!("the trait function `{name}` is given"), label: "more than one impl of the trait takes it" };
        self.open_receiver_choice(expr, declared, receiving, &args, &refusal)
    }

    /// Of the `candidates` (each an `impl` with the function it gives the call), one per `impl` that takes the receiver type
    /// `declared`, with the function and the self type the `impl` reads the receiver as. A candidate is the `impl`, never the
    /// function: a trait's default method is one function that every `impl` not writing it gives, and each such `impl` is
    /// its own alternative (§1.4.2).
    pub(super) fn impls_taking_receiver(&mut self, declared: &CheckedType, candidates: &[(DeclarationId, DeclarationId)]) -> Vec<ImplCandidate> {
        let mut entries: Vec<DeclarationId> = Vec::new();
        let mut receiving: Vec<ImplCandidate> = Vec::new();
        for (entry, item) in candidates {
            if entries.contains(entry) {
                continue;
            }
            entries.push(*entry);
            if let Some((own, _)) = BoundCheck::new(self).impl_takes(*entry, declared) {
                receiving.push(ImplCandidate { entry: Some(*entry), function: *item, own });
            }
        }
        receiving
    }

    /// The receiver type `declared`, which holds an open float width, once the call `expr` has chosen among the functions
    /// `receiving` (each with the self type its `impl` reads the receiver as) by the one choice of a float width
    /// (`LiteralVariables::choose`): the arguments `args` meet the parameters first and keep the `impl`s whose parameters take
    /// them (`accepting_arguments`), so an argument fixed after an open receiver chooses as a fixed receiver does (§1.4.2). The
    /// one left settles the widths it fixes; the bounds of its `impl`'s parameters choose in the one check of the call
    /// (`GenericsSolver::call_bounds_hold`). Two left are `E0181` naming them, worded by `refusal`: `Err` after it. None left,
    /// the width is the default `f64`, which the position then refuses (§1.4.2): `E0161` by the dot, `E0187` by a trait path.
    pub(super) fn open_receiver_choice(&mut self, expr: BodyExpressionId, declared: &CheckedType, receiving: Vec<ImplCandidate>, args: &[BodyExpressionId], refusal: &OpenReceiverRefusal) -> Result<CheckedType, ()> {
        let receiving = if args.is_empty() { receiving } else { self.accepting_arguments(&receiving, args) };
        match self.state.literals.choose(declared, receiving.into_iter().map(|candidate| candidate.own).collect()) {
            WidthChoice::Chosen(read) => Ok(self.state.literals.read_for_choice(&read)),
            WidthChoice::Untaken(read) => Ok(read),
            WidthChoice::Several(several) => {
                let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
                let message = format!("{} a float literal whose width nothing fixes as each of {}: its type is ambiguous (§1.4.4)", refusal.named, WidthChoice::names(&several, self.state.design));
                self.coded(file, "E0181", span, message, refusal.label);
                Err(())
            }
        }
    }

    /// The type a path writes before its last segment, when that is a type with items of its own: a struct or an
    /// enum (`Pair`), a primitive (`u8`, §1.1.9) or a family with its width (`UInt::<8>`). `None` for any other owner.
    pub(in crate::types) fn path_owner_type(&mut self, callee: BodyExpressionId) -> Option<CheckedType> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let segments = self.state.design.path_node(*path).segments.clone();
        let [.., owner, _] = segments.as_slice() else { return None };
        let items = self.state.design.language_items();
        // `UInt::<8>::MAX`, `UInt::<N>::MAX`: the number its written width gives, the instance's for a const parameter
        if let Some(crate::pom::PrimitiveType::Number { family, width: None }) = items.primitive(owner.resolution) {
            let (file, span) = (self.file_of_expression(callee), self.state.design.expression_node(callee).span);
            return self.sized_number(file, span, family, owner.arguments.clone());
        }
        if let Some(primitive) = items.primitive(owner.resolution) {
            return CheckedType::primitive(primitive);
        }
        let crate::pom::PomResolution::Declaration(declared) = owner.resolution else { return None };
        match self.state.design.declaration_data(declared).kind {
            // `W::<3>::z()`: the arguments written on the owner are the type's (§3.7.8)
            DeclarationKind::Struct(_) | DeclarationKind::Enum(_) if owner.arguments.is_some() => {
                let (file, span) = (self.file_of_expression(callee), self.state.design.expression_node(callee).span);
                self.generics().owner_nominal(owner, declared, file, span)
            }
            DeclarationKind::Struct(_) => Some(CheckedType::structure(declared)),
            DeclarationKind::Enum(_) => Some(CheckedType::enumeration(declared)),
            // `T::default()`: a type parameter, whose bounds give its functions (§3.8.6)
            DeclarationKind::GenericParam(crate::pom::GenericParamData::Type { .. }) => Some(CheckedType::Param(declared)),
            _ => None,
        }
    }

    /// `u8::decode(l)`, `u8::encode(x)`: a function of a trait named through a primitive, which the POM leaves for the checker
    /// (the type is no declaration to search). The function is the one the lookup of §3.7.8 finds on the primitive, taken to
    /// its trait's declaration, and the call is then typed as through any other type. `None` when the callee is no such path.
    pub(in crate::types) fn primitive_owned_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument]) -> Option<Option<CheckedType>> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let last = self.state.design.path_node(*path).segments.last()?.clone();
        if !matches!(last.resolution, crate::pom::PomResolution::Deferred(_)) {
            return None;
        }
        let own = self.path_owner_type(callee)?;
        let lookup = std::rc::Rc::clone(&self.state.lookup);
        let calling_crate = lookup.crate_of(self.state.design.expression_node(expr).owner);
        let found = BoundCheck::new(self).method_candidates(&own, &last.name.text, calling_crate);
        let function = match found {
            MethodCandidates::One(function) => function,
            // one default of a generic trait that several of its `impl`s give is one function (`method_on`)
            MethodCandidates::Ambiguous(functions) if let Some(one) = Self::one_default(&functions) => one,
            // two candidates of one rank: the call's arguments pick one, as the method form's do; else `E0164` naming both, or
            // `E0181` when more than one takes the arguments (§3.7.8, §1.4.4)
            MethodCandidates::Ambiguous(functions) => {
                // `SA::take(s, x)` passes the receiver first: the choice reads the arguments after it
                let after_receiver = if functions.first().is_some_and(|function| self.takes_self(*function)) { args.get(1..).unwrap_or_default() } else { args };
                match self.chosen_by_call_arguments(&functions, &own, after_receiver) {
                    ArgumentChoice::Chosen(function) | ArgumentChoice::Untaken(function) => function,
                    choice => {
                        self.unsettled_call(expr, &own, &last.name.text, &functions, choice);
                        for arg in args {
                            self.infer(arg.value);
                        }
                        return Some(None);
                    }
                }
            }
            MethodCandidates::None => return None,
        };
        let Some(trait_declaration) = self.trait_of_function(function) else {
            return Some(self.inherent_path_call(expr, callee, &own, function, args));
        };
        let declared = self.state.traits.item(trait_declaration, &last.name.text)?;
        if self.takes_self(declared) {
            return Some(self.trait_path_call(expr, callee, declared, args));
        }
        // a function with no `self` is called through the primitive as through any type (`associated_items.rs`)
        Some(self.function_call(expr, callee, declared, args))
    }

    /// `f64::sqrt(x)`, `u8::pow(x, 2)`: the function `function` of an inherent `impl` of the primitive `own`, called by the path of the
    /// type (§3.7.9). A method is the call the dot makes on its first argument, checked against `own`, and a call that gives no receiver
    /// has a wrong number of arguments; a function with no `self` is called as any function.
    fn inherent_path_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, own: &CheckedType, function: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        if !self.takes_self(function) {
            return self.function_call(expr, callee, function, args);
        }
        let Some((first, rest)) = args.split_first() else {
            let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
            self.arity_mismatch(file, span, self.parameter_count(function), args);
            return None;
        };
        self.check(first.value, own);
        self.found_method_call(expr, (first.value, own), function, rest)
    }

    /// How many parameters `function` declares, its `self` among them.
    fn parameter_count(&self, function: DeclarationId) -> usize {
        let design = self.state.design;
        design.declaration_data(function).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::FnParam(_))).count()
    }

    /// `Changes::changed(x)`, `Changes::prev(x)`, `Shared::others(x)` and `Conserved::inflow(x)` (§3.1.3): a carrier method called
    /// by its path, which reads as the method call `x.f()` does, so a function a nature writes under the same name hides the
    /// method and this form still reaches it. `None` when `function` is no carrier method; the type of the read otherwise.
    fn carrier_trait_call(&mut self, expr: BodyExpressionId, function: DeclarationId, receiver: BodyExpressionId, rest: &[BodyArgument]) -> Option<Option<CheckedType>> {
        let builtin = self.state.design.language_items().item(function).filter(|item| item.is_carrier_method()).and_then(Builtin::of)?;
        if matches!(builtin, Builtin::Changed | Builtin::Prev) && self.modules().param_receiver(receiver).is_some() {
            return Some(self.modules().param_history(expr, builtin == Builtin::Changed, receiver, rest));
        }
        // a field or an element of a composite carrier has the history of its own value (§5.1.7), and nothing else of a carrier
        let part_history = matches!(builtin, Builtin::Changed | Builtin::Prev) && self.modules().is_carrier_part(receiver);
        // a plain value is no carrier and has no impl of the trait: the path form is `E0187` like any trait function's (§3.7.8)
        if !part_history && self.carriers().declared_port(receiver).is_none() && self.modules().param_receiver(receiver).is_none() && self.modules().bundle_named_type(receiver).is_none() && let Some(read_ty) = self.infer(receiver).filter(CheckedType::is_value) {
            let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
            let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
            self.checker.coded(file, "E0187", span, format!("`{}` does not implement the trait that gives `{name}` (§3.7.8)", read_ty.name(self.checker.state.design)), "a type that does not implement the trait");
            for arg in rest {
                self.infer(arg.value);
            }
            return Some(None);
        }
        // the path selects the trait, and the receiver still needs an impl of it: a carrier without one is refused as the
        // method form's miss is (§3.7.8)
        if builtin != Builtin::Inflow && !self.carrier_implements(receiver, function) {
            return Some(self.carrier_method_missed(expr, receiver, rest, builtin));
        }
        Some(match builtin {
            Builtin::Prev => self.carriers().prev_read(expr, receiver, rest),
            Builtin::Changed => self.carriers().changed_read(expr, receiver, rest),
            Builtin::Inflow => self.analog().inflow_read(expr, receiver, rest),
            Builtin::Others if self.carriers().others_on_one_driver(expr, receiver, rest) => None,
            Builtin::Others => self.carriers().others_read(expr, receiver, rest),
        })
    }

    /// Whether the carrier `receiver` names implements the trait that declares `function`, by the impls the lookup reads
    /// (§3.7.8). A receiver that is no carrier is not asked here.
    fn carrier_implements(&mut self, receiver: BodyExpressionId, function: DeclarationId) -> bool {
        let Some(trait_declaration) = self.trait_of_function(function) else { return true };
        let Some(carrier) = self.modules().carrier_named(receiver) else { return true };
        if matches!(carrier.innermost(), CheckedType::Param(parameter) if self.generics().bounds_of(*parameter).iter().any(|bound| matches!(bound, GenericBound::Trait { declaration, .. } if *declaration == trait_declaration))) {
            return true;
        }
        let table = std::rc::Rc::clone(&self.state.traits);
        table.implements(carrier.innermost(), trait_declaration, &mut |ty, bound| BoundCheck::new(self).satisfies(ty, bound))
    }

    /// Whether `function` is a function written in an `impl` or a trait: a method of the project.
    pub(super) fn is_project_method(&self, function: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(function).kind, DeclarationKind::Fn(_))
            && self.state.design.declaration_data(function).parent.is_some_and(|parent| matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)))
    }

    /// Whether the generic arguments a method call writes (`x.m::<..>()`) fit the method's list, whatever the kind of method
    /// (§3.8.5, §3.8.7): more than it takes is `E0187`, and `None` after the refusal.
    pub(in crate::types) fn method_arguments_fit(&mut self, expr: BodyExpressionId, function: DeclarationId) -> Option<()> {
        let BodyExpressionKind::MethodCall { generics, .. } = &self.state.design.expression_node(expr).kind else { return Some(()) };
        let written = GenericsSolver::angle_arguments(generics.clone()).len();
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        self.generics().written_arguments_fit(function, written, file, span).then_some(())
    }

    /// The function `name` that an expression of type `declared` has as a method at the call `expr`, with the receiver type
    /// it was found on: the receivers of [`ReferenceRanks`] in order (a carrier, then its value; an `Event`, then a `bool`),
    /// each by the one lookup of §3.7.8. `None` when no rank of any receiver has one.
    pub(super) fn method_of(&mut self, expr: BodyExpressionId, declared: &CheckedType, name: &str) -> Option<(DeclarationId, CheckedType)> {
        ReferenceRanks::of(declared).into_iter().find_map(|receiver| self.method_on(expr, &receiver, name).map(|function| (function, receiver)))
    }

    /// The function `name` that `recv_ty` has as a method at the call `expr`, by the one lookup of §3.7.8: the first rank
    /// with a candidate, rank 2 holding the trait `impl`s the crate of the call sees. Two candidates of one rank are `E0164`
    /// naming both; the call goes on with the first, so the one mistake is one diagnostic. `None` when no rank has one.
    pub(super) fn method_on(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str) -> Option<DeclarationId> {
        let lookup = std::rc::Rc::clone(&self.state.lookup);
        let calling_crate = lookup.crate_of(self.state.design.expression_node(expr).owner);
        let candidates = BoundCheck::new(self).method_candidates(recv_ty, name, calling_crate);
        self.settled_method(expr, recv_ty, name, candidates)
    }

    /// The method `name` that the name of a param, `receiver`, has as a reference (§3.7.8), of the trait `of_trait` when the call names one,
    /// with the type of the param. `None` for any other receiver and for a method the reference has not.
    pub(super) fn param_name_method(&mut self, expr: BodyExpressionId, receiver: BodyExpressionId, name: &str, of_trait: Option<DeclarationId>) -> Option<(DeclarationId, CheckedType)> {
        let (_, held) = self.modules().param_receiver(receiver)?;
        let calling_crate = self.state.lookup.crate_of(self.state.design.expression_node(expr).owner);
        let mut entries = BoundCheck::param_name_entries(self, &held, name, calling_crate);
        entries.retain(|(entry, _)| of_trait.is_none() || self.state.traits.trait_of_impl(*entry) == of_trait);
        let candidates = MethodCandidates::of(entries.into_iter().map(|(_, function)| function).collect());
        self.settled_method(expr, &held, name, candidates).map(|function| (function, held))
    }

    /// `Tr::f(x, ..)` on the name `receiver` of a param that has the trait of `function` as a reference: the type of the call, as the dot
    /// gives it. `None` for any other receiver.
    fn param_name_trait_call(&mut self, expr: BodyExpressionId, function: DeclarationId, receiver: BodyExpressionId, rest: &[BodyArgument]) -> Option<Option<CheckedType>> {
        let of_trait = self.trait_of_function(function)?;
        let name = self.state.design.declaration_data(function).name.as_ref()?.text.clone();
        let (method, held) = self.param_name_method(expr, receiver, &name, Some(of_trait))?;
        self.infer(receiver);
        Some(self.found_method_call(expr, (receiver, &held), method, rest))
    }

    /// The one function the `candidates` of the method `name` of the call `expr` settle on for a receiver of type `recv_ty`. `None` when
    /// there is none, and after a diagnostic.
    fn settled_method(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str, candidates: MethodCandidates) -> Option<DeclarationId> {
        match candidates {
            MethodCandidates::One(function) => Some(function),
            // one default of a generic trait that several of its `impl`s give is one function: the arguments choose the `impl`
            // that runs it (`default_trait_arguments`)
            MethodCandidates::Ambiguous(functions) if let Some(one) = Self::one_default(&functions) => Some(one),
            MethodCandidates::Ambiguous(functions) => {
                let choice = self.chosen_by_arguments(expr, recv_ty, &functions);
                self.unsettled_call(expr, recv_ty, name, &functions, choice)
            }
            MethodCandidates::None => None,
        }
    }

    /// The self type an `impl` that gives the method `name` reads `recv_ty` as, at the call `expr`, when one takes it: the
    /// lookup of §3.7.8 with no diagnostic, for a refusal that asks what would have served the call.
    pub(super) fn method_taking(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str) -> Option<CheckedType> {
        let lookup = std::rc::Rc::clone(&self.state.lookup);
        let calling_crate = lookup.crate_of(self.state.design.expression_node(expr).owner);
        let functions = match BoundCheck::new(self).method_candidates(recv_ty, name, calling_crate) {
            MethodCandidates::One(function) => vec![function],
            MethodCandidates::Ambiguous(functions) => functions,
            MethodCandidates::None => return None,
        };
        functions.into_iter().find_map(|function| self.receiver_taken_by(function, recv_ty))
    }

    /// What the arguments `rest` choose among the `impl` functions `items` of one trait (§3.7.8): the one whose parameters
    /// alone take them; several when two or more take them and which does turns on a width nothing fixes (§1.4.4); the first
    /// when none takes them, for its parameters to refuse them; nothing when there is one item only or the arguments do not
    /// tell the items apart. Only the arguments with a type of their own
    /// are weighed (`typed_arguments`): a closure or a `None` takes its type from the choice.
    fn taking_arguments(&mut self, items: &[DeclarationId], recv_ty: &CheckedType, rest: &[BodyArgument]) -> ArgumentChoice {
        if items.len() < 2 || rest.is_empty() {
            return ArgumentChoice::NotChosen;
        }
        // the arguments weighed as every choice among impls weighs them: one that waits for its type does not veto
        let values: Vec<BodyExpressionId> = rest.iter().map(|argument| argument.value).collect();
        let (positions, given) = self.typed_arguments(&values);
        let candidates: Vec<ImplCandidate> = items.iter().map(|function| {
            let entry = self.state.design.declaration_data(*function).parent.filter(|owner| matches!(self.state.design.declaration_data(*owner).kind, DeclarationKind::Impl(_)));
            ImplCandidate { entry, function: *function, own: recv_ty.clone() }
        }).collect();
        let taking = self.candidates_taking(&candidates, &given, &positions);
        match taking.as_slice() {
            [one] => ArgumentChoice::Chosen(one.function),
            [] => ArgumentChoice::Untaken(items[0]),
            several => {
                let open = self.turns_on_open_widths(&given, several.len(), |this, reading| several.iter().filter(|candidate| this.accepts_arguments(candidate, reading, &positions)).count());
                if open { ArgumentChoice::Several(several.iter().map(|candidate| candidate.function).collect()) } else { ArgumentChoice::NotChosen }
            }
        }
    }

    /// Of the candidates `functions`, all of one trait (its `impl`s with other arguments), the one whose parameters alone take
    /// the arguments of the call `expr`, as an operator's right operand picks among `Shl<UInt<M>>` and `Shl<Int<M>>`
    /// (§3.7.8): one taking them, several, or none (or candidates of several traits).
    fn chosen_by_arguments(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, functions: &[DeclarationId]) -> ArgumentChoice {
        let BodyExpressionKind::MethodCall { arguments, .. } = &self.state.design.expression_node(expr).kind else { return ArgumentChoice::NotChosen };
        let arguments = arguments.clone();
        self.chosen_by_call_arguments(functions, recv_ty, &arguments)
    }

    /// Of the candidates `functions` on `recv_ty`, the one the arguments `arguments` (those after the receiver) choose when the
    /// candidates are of one trait (`chosen_by_arguments`); a path call `SA::mk(x)` chooses as the method form does.
    fn chosen_by_call_arguments(&mut self, functions: &[DeclarationId], recv_ty: &CheckedType, arguments: &[BodyArgument]) -> ArgumentChoice {
        let mut traits: Vec<Option<DeclarationId>> = functions.iter().map(|function| self.trait_of_function(*function)).collect();
        traits.dedup();
        if !matches!(traits.as_slice(), [Some(_)]) {
            return ArgumentChoice::NotChosen;
        }
        self.taking_arguments(functions, recv_ty, arguments)
    }

    /// `E0181` for the call `expr` of `name` on `recv_ty`, whose arguments the `impl` functions `taking` (two or more, of one
    /// trait) each take: nothing fixes the type the choice turns on (§1.4.4), so the call names them all.
    fn ambiguous_by_arguments(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str, taking: &[DeclarationId]) {
        let named: Vec<String> = taking.iter().map(|candidate| self.candidate_owner(*candidate, recv_ty)).collect();
        self.report_taken_by_several(expr, recv_ty, name, &named);
    }

    /// `E0181` for the call `expr` of `name` on `recv_ty`, whose arguments the candidates the owners `named` give (`Tk<f32>`,
    /// `Tk<f64>`) each take (§1.4.4).
    pub(in crate::types) fn report_taken_by_several(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str, named: &[String]) {
        let named: Vec<String> = named.iter().map(|owner| format!("`{owner}::{name}`")).collect();
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let message = format!("the impls {} of `{}` each take the arguments of `{name}`, whose types nothing fixes: the call is ambiguous (§1.4.4)", named.join(" and "), recv_ty.source_name(self.state.design));
        self.coded(file, "E0181", span, message, "more than one `impl` takes it");
    }

    /// The call `expr` of `name` on `recv_ty`, which `choice` did not settle: `E0181` naming the `impl`s that take its
    /// arguments, or `E0164` naming every candidate. The candidate the call goes on with, so one mistake is one diagnostic.
    fn unsettled_call(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str, functions: &[DeclarationId], choice: ArgumentChoice) -> Option<DeclarationId> {
        match choice {
            ArgumentChoice::Chosen(function) | ArgumentChoice::Untaken(function) => Some(function),
            ArgumentChoice::Several(taking) => {
                self.ambiguous_by_arguments(expr, recv_ty, name, &taking);
                taking.first().copied()
            }
            ArgumentChoice::NotChosen => {
                self.ambiguous_method(expr, recv_ty, name, functions);
                functions.first().copied()
            }
        }
    }

    /// `E0164` for the call `expr` of `name`, which `candidates` (two or more, of one rank) all give `recv_ty`: it names
    /// each by its owner and says the call is written by path (`Tr::f(x)`), which selects one.
    pub(in crate::types) fn ambiguous_method(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str, candidates: &[DeclarationId]) {
        let named: Vec<String> = candidates.iter().map(|candidate| self.candidate_owner(*candidate, recv_ty)).collect();
        // the `impl`s of one trait with other arguments: a path names the trait alone, a bound writes the arguments
        let mut traits: Vec<Option<DeclarationId>> = candidates.iter().map(|candidate| self.trait_of_function(*candidate)).collect();
        traits.dedup();
        let help = match traits.as_slice() {
            [Some(_)] => "call it through a bound that writes the trait's arguments (`X: Tr<..>`) to select one",
            _ => "write the call by path, `Tr::f(x)`, to select one",
        };
        self.report_ambiguous(expr, recv_ty, name, &named, help);
    }

    /// `E0164` for the call `expr` of `name` on `recv_ty`, given by the owners `named` (`A<2, u8>`, `Describe`), with `help`.
    pub(in crate::types) fn report_ambiguous(&mut self, expr: BodyExpressionId, recv_ty: &CheckedType, name: &str, named: &[String], help: &str) {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let named: Vec<String> = named.iter().map(|owner| format!("`{owner}::{name}`")).collect();
        let (last, rest) = named.split_last().map_or((String::new(), &named[..0]), |(last, rest)| (last.clone(), rest));
        let listed = if rest.is_empty() { last } else { format!("{} and {last}", rest.join(", ")) };
        let message = format!("`{name}` on `{}` is given by {listed}, all of one rank (§3.7.8)", recv_ty.source_name(self.state.design));
        self.coded(file, "E0164", span, message, help);
    }

    /// What a candidate function belongs to, for a message: the trait that declares it or that its `impl` implements, or
    /// the type its inherent `impl` is written for.
    fn candidate_owner(&mut self, function: DeclarationId, recv_ty: &CheckedType) -> String {
        let design = self.state.design;
        if let Some(owner) = self.trait_of_function(function) {
            let named = design.declaration_data(owner).name.as_ref().map_or_else(|| "a trait".to_string(), |name| name.text.clone());
            // an `impl`'s own function is named with the arguments its header gives the trait (`A<2, u8>`), read here when the
            // `impl` is written after the call and its header is not recorded yet
            let parent = design.declaration_data(function).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, DeclarationKind::Impl(_)));
            let recorded = parent.and_then(|parent| self.state.result.impl_header(parent)).map(|header| header.trait_arguments.clone());
            let header = recorded.or_else(|| parent.and_then(|parent| BoundCheck::new(self).impl_header(parent, owner, recv_ty)).map(|(_, arguments)| arguments));
            return match header.map(|arguments| arguments.iter().map(|value| value.name(design)).collect::<Vec<_>>()) {
                Some(arguments) if !arguments.is_empty() => format!("{named}<{}>", arguments.join(", ")),
                _ => named,
            };
        }
        let written = design.declaration_data(function).parent.and_then(|parent| match &design.declaration_data(parent).kind {
            DeclarationKind::Impl(data) => Some(data.self_value_type),
            _ => None,
        });
        written.and_then(|ty| self.expressions().lower_type(ty)).map_or_else(|| "an impl".to_string(), |ty| ty.source_name(design))
    }

    /// Whether the function `function` has a `self` parameter: a method, called on a receiver.
    pub(super) fn takes_self(&self, function: DeclarationId) -> bool {
        self.state.design.declaration_data(function).children.iter().any(|child| matches!(&self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(FnParamData::SelfValue)))
    }

    /// The trait whose function `function` is: the trait that declares it, or that the `impl` declaring it implements.
    pub(super) fn trait_of_function(&self, function: DeclarationId) -> Option<DeclarationId> {
        let parent = self.state.design.declaration_data(function).parent?;
        match self.state.design.declaration_data(parent).kind {
            DeclarationKind::Trait(_) => Some(parent),
            _ => self.state.traits.impls().iter().find(|entry| entry.declaration == parent).and_then(|entry| entry.trait_declaration),
        }
    }

    /// The engine of `function` when it is one of the four methods of the carrier traits of `std::core` (`changed`, `prev`,
    /// `others`, `inflow`), the trait's own or the function of the `impl` that gives it: chosen by the identity of the
    /// trait's declaration, never by the spelling of the name.
    pub(super) fn carrier_builtin_of(&self, function: DeclarationId) -> Option<Builtin> {
        let trait_declaration = self.trait_of_function(function)?;
        let name = self.state.design.declaration_data(function).name.as_ref()?;
        let declared = self.state.traits.item(trait_declaration, &name.text)?;
        self.state.design.language_items().item(declared).filter(|item| item.is_carrier_method()).and_then(Builtin::of)
    }

    /// Whether the parameters after `self` of the function the `candidate` gives take the arguments `given`, each the type of
    /// the argument at the position `positions` gives it: how a call picks among the `impl`s that take its receiver (§1.4.2),
    /// the operator's and the method's alike. Every parameter of the callee's signature is a fresh variable first: `Self` the
    /// self type the candidate reads the receiver as, the trait's parameters the trait arguments its `impl` writes (a default
    /// of `Tr<R>` read in `impl Tr<f32>`), a generic `impl`'s parameters what the receiver and the arguments give them, and a
    /// parameter still open after that (the method's own `U`) whatever the argument holds there.
    pub(super) fn accepts_arguments(&mut self, candidate: &ImplCandidate, given: &[CheckedType], positions: &[usize]) -> bool {
        let Some(wanted) = self.wanted_by(candidate, given, positions) else { return false };
        // an integer literal's open type is taken by a parameter whose integer type holds its values (§1.4.2)
        given.iter().zip(&wanted).all(|(given, wanted)| {
            // `given` holds what each argument reads, so a parameter that takes a reference is weighed by the value it holds
            let wanted = wanted.read_value().with_open_parameters_from(given);
            given.fits(&wanted) && self.state.literals.admits(given, &wanted)
        })
    }

    /// Of the `candidates`, those that take the arguments `given` at `positions` ([`Self::accepts_arguments`]). Where one written for
    /// the values and one written for references both do (`Tr<u8>` and `Tr<Bit<u8>>`), the arguments are their values.
    pub(super) fn candidates_taking(&mut self, candidates: &[ImplCandidate], given: &[CheckedType], positions: &[usize]) -> Vec<ImplCandidate> {
        let taking = self.fitting(given, candidates, |this, given, candidate: &ImplCandidate| this.accepts_arguments(candidate, given, positions));
        if taking.len() < 2 {
            return taking;
        }
        let of_values: Vec<ImplCandidate> = taking.iter().filter(|candidate| self.wanted_by(candidate, given, positions).is_some_and(|wanted| !wanted.iter().any(CheckedType::is_carrier_element))).cloned().collect();
        if of_values.is_empty() { taking } else { of_values }
    }

    /// The types the function of `candidate` wants of the arguments `given` at `positions`, under what the receiver and the arguments
    /// give its parameters. `None` when it has no parameter at one of them.
    fn wanted_by(&mut self, candidate: &ImplCandidate, given: &[CheckedType], positions: &[usize]) -> Option<Vec<CheckedType>> {
        let (params, _) = self.declared_signature(candidate.function)?;
        // a function with no `self` (`SA::mk(x)`) reads its receiver as the candidate's self type and takes every argument
        let (own, wanted) = if self.takes_self(candidate.function) {
            let (own, wanted) = params.split_first()?;
            (own.clone(), wanted.to_vec())
        } else {
            (candidate.own.clone(), params)
        };
        let wanted: Vec<CheckedType> = positions.iter().filter_map(|position| wanted.get(*position).cloned()).collect();
        if wanted.len() != given.len() {
            return None;
        }
        let substitution = self.candidate_substitution(candidate, &own, &wanted, given);
        Some(wanted.iter().map(|wanted| substitution.apply(wanted)).collect())
    }

    /// What the parameters of the function of `candidate` stand for at the call, its `self` parameter declared as `own` and
    /// its later parameters `wanted` met by `given`: a trait's default reads `Self` as the candidate's self type and the
    /// trait's parameters as the arguments its `impl` writes; a generic `impl`'s function reads its `impl`'s parameters from
    /// the receiver and the arguments; any other function has none to read.
    fn candidate_substitution(&mut self, candidate: &ImplCandidate, own: &CheckedType, wanted: &[CheckedType], given: &[CheckedType]) -> Substitution {
        let design = self.state.design;
        let Some(owner) = design.declaration_data(candidate.function).parent else { return Substitution::new() };
        match design.declaration_data(owner).kind {
            DeclarationKind::Trait(_) => {
                let arguments = candidate.entry.and_then(|entry| self.impl_trait_arguments(entry, owner, &candidate.own)).unwrap_or_default();
                let mut as_impl = Substitution::of(&GenericSignature::of(design, owner), &arguments);
                as_impl.bind(owner, GenericValue::Type(candidate.own.clone()));
                as_impl
            }
            DeclarationKind::Impl(_) if design.declaration_data(owner).generics_span.is_some() => {
                let signature = self.generics().generic_signature(owner);
                let mut inference = Inference::new(&signature);
                // a literal receiver takes its width from an argument that has one (`impl_substitution`)
                if candidate.own.is_open_integer() {
                    given.iter().zip(wanted).filter(|(given, _)| !given.is_open_integer()).for_each(|(given, wanted)| inference.unify(&wanted.read_value(), given));
                }
                inference.unify(own, &candidate.own);
                given.iter().zip(wanted).for_each(|(given, wanted)| inference.unify(&wanted.read_value(), given));
                inference.found().clone()
            }
            _ => Substitution::new(),
        }
    }

    /// `E0161` at the expression `expr` when it uses the member `member` and the member is private to the declaration that
    /// owns `expr` (§3.4.13).
    pub(in crate::types) fn require_visible_at(&mut self, expr: BodyExpressionId, member: DeclarationId) {
        let (file, node) = (self.file_of_expression(expr), self.state.design.expression_node(expr));
        let (user, span) = (node.owner, node.span);
        MemberVisibility::require(self, member, user, file, span);
    }

    /// A call `recv.name(args)` of the method `function` of the project: the receiver is the `self`
    /// argument, the arguments bind to the parameters after it by the one binder (§3.2), and the call records
    /// `Callee::Method(function)`. `None` after a refusal.
    pub(in crate::types) fn method_call_of(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, recv_ty: &CheckedType, function: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        self.method_arguments_fit(expr, function)?;
        self.require_visible_at(expr, function);
        self.reach(function);
        if matches!(recv_ty, CheckedType::Param(_)) {
            let implementations = self.state.traits.implementations_of(function);
            implementations.into_iter().for_each(|item| self.reach(item));
        }
        let called = self.method_signature(expr, recv, recv_ty, function, args)?;
        // the call is an instantiation of the `impl`: the elaborator instantiates the method with its arguments (T35)
        if let Some(instantiation) = called.instantiation {
            self.state.result.instantiations.insert(expr, instantiation);
        }
        // a generic method: the arguments its own parameters take at this call, after the `impl`'s (§3.8.5)
        let (rest, ret, under) = match self.state.design.declaration_data(function).generics_span {
            Some(_) => {
                let file = self.file_of_expression(expr);
                let span = self.state.design.expression_node(expr).span;
                let (own, arguments) = self.generics().method_arguments(expr, function, (&called.params, &called.result), &called.substitution, args, (file, span))?;
                self.state.result.method_arguments.insert(expr, arguments);
                // a length of the method over its own params meets the arguments under what this call gives them (`Obligation::SameLength`)
                (called.params.iter().map(|param| self.generics().substitute(&own, param)).collect(), self.generics().substitute(&own, &called.result), own.const_terms())
            }
            None => (called.params, called.result, Vec::new()),
        };
        let callee = if matches!(recv_ty, CheckedType::Param(_)) { Callee::Bound { item: function } } else { Callee::Method(function) };
        self.state.result.callees.insert(expr, callee);
        let outer = self.state.generics.replace_length_under(under);
        let parameters = CallParameters::declared(self, function, 1, &rest);
        let bound = self.bind_and_check(expr, &parameters, &rest, args, Some(recv));
        self.state.generics.replace_length_under(outer);
        bound?;
        Some(ret)
    }

    /// The trait an `impl` of which leaves the method of the row `row` to the core (`extern "intrinsic"`).
    fn trait_of_row(&self, row: CalleeMethod) -> Option<DeclarationId> {
        let design = self.state.design;
        let leaves = |entry: DeclarationId| design.declaration_data(entry).children.iter().any(|item| design.language_items().item(*item).and_then(IntrinsicBinding::method) == Some(row));
        self.state.traits.impls().iter().filter(|entry| leaves(entry.declaration)).find_map(|entry| entry.trait_declaration)
    }

    /// `E0161` for the call `expr` of `function`, the `rev` of the trait of the reversible iterators, on `recv_ty`, an iterator that cannot
    /// run backwards: the `impl` it needs is missing, and the message names it (H.7 rule 3).
    fn iterator_runs_forward_only(&mut self, expr: BodyExpressionId, function: DeclarationId, recv_ty: &CheckedType) -> Option<CheckedType> {
        let design = self.state.design;
        let named = |declaration: DeclarationId| design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        // the trait of the method, or, for the inherent `rev`, the one whose `impl` leaves the same row to the core
        let trait_name = self.trait_of_function(function).or_else(|| self.trait_of_row(CalleeMethod::IteratorRev)).map_or_else(String::new, named);
        let CheckedType::Iterator { element, .. } = recv_ty else { return None };
        let (iterator, element) = (recv_ty.source_name(design), element.source_name(design));
        // at the name, as every refusal of a method is
        let (_, span, _) = self.called_name(expr)?;
        let file = self.file_of_expression(expr);
        let message = format!("no method `{}` on this `{iterator}`, which has no `impl {trait_name}<{element}>`: the iterator of an array, an integer range, and a `map`, `enumerate`, `zip` or `rev` of those have one (Appendix H.7 rule 3)", named(function));
        self.coded(file, "E0161", span, message, "an iterator that only runs forward");
        None
    }

    /// A call `recv.name(args)` of the intrinsic method `function` of `std` (an `extern "intrinsic"` method of Appendix H,
    /// §3 rule 10), whose lowering is `row`: typed from its declared signature as any method is, a generic one with its own
    /// arguments inferred (an `Fn` bound admits a closure, a function's name or a closure variable); the call records the row
    /// the elaborator lowers. An iterator a row yields has the reversibility H.7 rule 3 gives it, which `Iterator<T>` does
    /// not write. `None` after a refusal.
    pub(in crate::types) fn intrinsic_method_call(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, recv_ty: &CheckedType, function: DeclarationId, row: CalleeMethod, args: &[BodyArgument]) -> Option<CheckedType> {
        // H.6 rule 3: a range without both bounds is no iterator, so no method of one is its own
        if row.is_iterator_row() && matches!(recv_ty, CheckedType::Range { iterable: false, .. }) {
            return self.method_not_found(expr, recv_ty);
        }
        if row == CalleeMethod::IteratorRev && matches!(recv_ty, CheckedType::Iterator { reversible: false, .. }) {
            return self.iterator_runs_forward_only(expr, function, recv_ty);
        }
        self.method_arguments_fit(expr, function)?;
        let called = self.method_signature(expr, recv, recv_ty, function, args)?;
        let (params, result, under) = match self.state.design.declaration_data(function).generics_span {
            Some(_) => {
                let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
                let (own, _) = self.generics().method_arguments(expr, function, (&called.params, &called.result), &called.substitution, args, (file, span))?;
                // a length of the method over its own params meets the arguments under what this call gives them, as for every call
                (called.params.iter().map(|param| self.generics().substitute(&own, param)).collect(), self.generics().substitute(&own, &called.result), own.const_terms())
            }
            None => (called.params, called.result, Vec::new()),
        };
        let outer = self.state.generics.replace_length_under(under);
        let parameters = CallParameters::declared(self, function, 1, &params);
        let bound = self.bind_and_check(expr, &parameters, &params, args, Some(recv));
        self.state.generics.replace_length_under(outer);
        bound?;
        self.state.result.methods.insert(expr, row);
        // `contains` is the element's `==` applied element by element (H.5 rule 3): it runs the element's impl, so the written
        // `eq` that impl or a part's gives is reached as a written `==` reaches it
        if row == CalleeMethod::ArrayContains {
            self.trait_typing().reach_part_equal_functions(recv_ty);
        }
        if row == CalleeMethod::IteratorSum {
            self.reach_sum_items(&result);
        }
        let reversible = if row == CalleeMethod::IteratorZip { self.zip_can_run_backward(recv_ty, args) } else { recv_ty.iterator_result_can_run_backward(row) };
        Some(match (result, reversible) {
            (CheckedType::Iterator { element, .. }, Some(reversible)) => CheckedType::Iterator { element, reversible },
            (result, _) => result,
        })
    }

    /// Reaches the written `add` and `ZERO` a `sum` of elements of type `element` runs (H.7 rule 9), so that they are
    /// checked before a const expression evaluates them.
    fn reach_sum_items(&mut self, element: &CheckedType) {
        if !matches!(element, CheckedType::Struct(_) | CheckedType::Enum(_) | CheckedType::Param(_)) {
            return;
        }
        for item in [LanguageItem::AddFunction, LanguageItem::ZeroConstant] {
            let written = match (element, self.state.design.language_items().declaration(item)) {
                (CheckedType::Param(_), Some(declared)) => self.state.traits.implementations_of(declared),
                _ => self.state.traits.library_functions(item, element),
            };
            written.into_iter().for_each(|declared| self.reach(declared));
        }
    }

    /// Whether the iterator `a.zip(b)` yields can run backwards (H.7 rule 3: `Reversible` is implemented for a `zip` of reversible
    /// sources): the receiver `recv_ty` and the argument `b`, an iterator, an integer range or an array, both can.
    fn zip_can_run_backward(&mut self, recv_ty: &CheckedType, args: &[BodyArgument]) -> Option<bool> {
        let receiver = recv_ty.is_reversible_source();
        let other = match args.first().and_then(|argument| self.infer(argument.value))? {
            CheckedType::Array(..) | CheckedType::Range { iterable: true, .. } => true,
            CheckedType::Iterator { reversible, .. } => reversible,
            _ => false,
        };
        Some(receiver && other)
    }

    /// The signature of the method `function` called on a receiver of type `recv_ty`: the parameters after `self` and the
    /// result, the generic parameters of its `impl` replaced by what the receiver gives, with the instantiation of the `impl`
    /// that is.
    /// A function with no `self` is `E0161`, a receiver that does not fit the `self` a mismatch. `None` after a refusal, the
    /// arguments inferred.
    fn method_signature(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, recv_ty: &CheckedType, function: DeclarationId, args: &[BodyArgument]) -> Option<CalledSignature> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let (params, ret) = self.declared_signature(function)?;
        let takes_self = matches!(self.state.design.declaration_data(function).children.iter().find_map(|child| match &self.state.design.declaration_data(*child).kind {
            DeclarationKind::FnParam(param) => Some(param.clone()),
            _ => None,
        }), Some(FnParamData::SelfValue));
        if !takes_self {
            self.coded(file, "E0161", span, format!("`{name}` is an associated function with no `self`: call it as `Type::{name}(..)`, not as a method"), "no `self` parameter");
            for arg in args {
                self.infer(arg.value);
            }
            return None;
        }
        let (own, rest) = params.split_first()?;
        let (mut substitution, instantiation) = self.impl_substitution(function, (own, rest), (recv, recv_ty, args), (file, span))?;
        // a call through a bound that writes the trait's arguments (`C: Convert<f64>`): they stand for the trait's parameters
        let through_bound = self.state.generics.take_bound_substitution();
        if let Some(bound) = &through_bound {
            for (parameter, value) in bound.entries() {
                substitution.bind(parameter, value.clone());
            }
        }
        // a function a trait declares has `Self` for its receiver: the receiver's type stands for it, and the trait's own
        // parameters for the arguments of the `impl` that gives it the default (§3.7.8)
        if let CheckedType::Param(owner) = own
            && matches!(self.state.design.declaration_data(*owner).kind, DeclarationKind::Trait(_))
        {
            substitution.bind(*owner, GenericValue::Type(recv_ty.clone()));
            if through_bound.is_none() && !matches!(recv_ty, CheckedType::Param(_)) {
                let given = self.default_trait_arguments(expr, function, recv_ty, args)?;
                given.entries().for_each(|(parameter, value)| substitution.bind(parameter, value.clone()));
            }
        } else if !recv_ty.is_receiver_of(&substitution.apply(own)) {
            self.checker.mismatch(file, self.checker.state.design.expression_node(recv).span, own, recv_ty);
        }
        let mut params: Vec<CheckedType> = rest.iter().map(|param| self.generics().substitute(&substitution, param)).collect();
        let mut result = self.generics().substitute(&substitution, &ret);
        // `[bool; Self::WIDTH]` of `Repr` at a concrete receiver is the levels of that type (§2)
        if let CheckedType::Param(owner) = own {
            result = self.settle_repr_width(*owner, recv_ty, result);
            params = params.into_iter().map(|param| self.settle_repr_width(*owner, recv_ty, param)).collect();
        }
        Some(CalledSignature { params, result, instantiation, substitution })
    }

    /// What the parameters of the generic trait that declares the default `function` stand for at the call `expr` on a receiver
    /// of the concrete type `recv_ty`: the arguments of the one `impl` of the trait for `recv_ty` that gives the default and whose
    /// parameters take the arguments `args` (`impl Tr<f32> for G<f32>` reads `R` of `fn m(self, o: R)` as `f32`), recorded as the
    /// call's trait arguments so the elaborator runs that `impl`'s default. Two such `impl`s are `E0181` naming none of the
    /// float widths (§1.4.2): `None` after it. Empty for a trait with no parameters; when no `impl` takes the arguments, the
    /// first one's, whose mismatch the arguments then report.
    fn default_trait_arguments(&mut self, expr: BodyExpressionId, function: DeclarationId, recv_ty: &CheckedType, args: &[BodyArgument]) -> Option<Substitution> {
        let owner = self.state.design.declaration_data(function).parent?;
        let signature = GenericSignature::of(self.state.design, owner);
        if signature.parameters().is_empty() {
            return Some(Substitution::new());
        }
        let table = std::rc::Rc::clone(&self.state.traits);
        let entries = table.implementations(function, recv_ty, &mut |ty, bound| BoundCheck::new(self).satisfies(ty, bound));
        let giving: Vec<ImplCandidate> = entries.into_iter().filter(|(entry, item)| *item == function && BoundCheck::new(self).self_type_admits(*entry, recv_ty)).map(|(entry, _)| ImplCandidate { entry: Some(entry), function, own: recv_ty.clone() }).collect();
        let values: Vec<BodyExpressionId> = args.iter().map(|arg| arg.value).collect();
        let accepting = if giving.len() > 1 { self.accepting_arguments(&giving, &values) } else { giving.clone() };
        let chosen = match accepting.as_slice() {
            [one] => one.clone(),
            [] => giving.first()?.clone(),
            _ => {
                let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
                let name = self.state.design.declaration_data(function).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                let message = format!("more than one `impl` of the trait gives `{}` the default `{name}` and takes the arguments of the call: the call is ambiguous (§1.4.2)", recv_ty.source_name(self.state.design));
                self.coded(file, "E0181", span, message, "more than one impl gives the method");
                return None;
            }
        };
        let entry = chosen.entry?;
        let values = self.impl_trait_arguments(entry, owner, recv_ty)?;
        let values = self.trait_arguments_from_call(entry, (owner, function), values, args);
        self.state.result.bound_arguments.insert(expr, TraitArguments { values: values.clone(), through: Substitution::new() });
        Some(Substitution::of(&signature, &values))
    }

    /// The trait arguments `values` the `impl` `entry` gives the trait `owner`, with the parameters of the `impl` that only the
    /// arguments `args` of the call of its default `function` give (`M` of `impl<const M: usize> Tr<Int<M>> for H`, called as
    /// `h.td(7)`) learned from those arguments, as a call learns its own: the parameters after `self`, the trait's parameters
    /// read as `values`, meet the arguments' types. A parameter nothing gives stays as written.
    fn trait_arguments_from_call(&mut self, entry: DeclarationId, (owner, function): (DeclarationId, DeclarationId), values: Vec<GenericValue>, args: &[BodyArgument]) -> Vec<GenericValue> {
        let open = values.iter().any(|value| match value {
            GenericValue::Type(ty) => ty.has_param(),
            GenericValue::Const(term) => matches!(term, ConstTerm::Param(_)),
            _ => false,
        });
        let Some((params, _)) = self.declared_signature(function).filter(|_| open) else { return values };
        let as_impl = Substitution::of(&GenericSignature::of(self.state.design, owner), &values);
        let after_self = usize::from(self.takes_self(function));
        let wanted: Vec<CheckedType> = params.iter().skip(after_self).map(|param| as_impl.apply(param)).collect();
        let arguments: Vec<BodyExpressionId> = args.iter().map(|arg| arg.value).collect();
        let (positions, given) = self.typed_arguments(&arguments);
        let signature = self.generics().generic_signature(entry);
        let mut inference = Inference::new(&signature);
        for (position, given) in positions.iter().zip(&given) {
            if let Some(wanted) = wanted.get(*position) {
                inference.unify(&wanted.read_value(), given);
            }
        }
        values.iter().map(|value| inference.found().apply_value(value)).collect()
    }

    /// The arguments the `impl` `entry` gives the trait `owner` for the receiver `recv_ty`, its own parameters solved from the
    /// receiver first (`BoundCheck::impl_takes`): `impl<T> Tr<T> for G<T>` gives a `G<f32>` the trait `Tr<f32>`, never `Tr<T>`.
    /// The arguments as written when the `impl` does not take the receiver. `None` when `entry` gives no header.
    fn impl_trait_arguments(&mut self, entry: DeclarationId, owner: DeclarationId, recv_ty: &CheckedType) -> Option<Vec<GenericValue>> {
        let (_, written) = BoundCheck::new(self).impl_header(entry, owner, recv_ty)?;
        let Some((_, solved)) = BoundCheck::new(self).impl_takes(entry, recv_ty) else { return Some(written) };
        Some(written.iter().map(|value| solved.apply_value(value)).collect())
    }

    /// `ty` with the length `Self::WIDTH` of the trait `owner` replaced by the levels of `receiver` (§2), and by the `WIDTH` of
    /// `receiver` where that reads a parameter, which the instantiation gives.
    pub(super) fn settle_repr_width(&mut self, owner: DeclarationId, receiver: &CheckedType, ty: CheckedType) -> CheckedType {
        match ty {
            CheckedType::Array(element, Length::Generic(ConstTerm::Width(held))) => {
                let of = if *held == CheckedType::Param(owner) { receiver.clone() } else { *held };
                let counted = if of.has_param() { None } else { self.trait_typing().repr_levels(&of) };
                CheckedType::Array(element, counted.map_or_else(|| Length::Generic(ConstTerm::Width(Box::new(of))), |levels| Length::Fixed(u64::from(levels))))
            }
            CheckedType::Enum(nominal) => {
                let arguments = nominal.arguments.into_iter().map(|argument| match argument {
                    GenericValue::Type(held) => GenericValue::Type(self.settle_repr_width(owner, receiver, held)),
                    other => other,
                });
                CheckedType::Enum(Nominal { declaration: nominal.declaration, arguments: arguments.collect() })
            }
            other => other,
        }
    }
}

/// The signature of a method at one call, its `impl`'s generic parameters replaced by what the receiver gives.
struct CalledSignature {
    /// The types of the parameters after `self`.
    params: Vec<CheckedType>,
    /// The type of the result.
    result: CheckedType,
    /// The instantiation of the `impl` the call is, for a method of a generic `impl`.
    instantiation: Option<Instantiation>,
    /// What the `impl`'s parameters are replaced by.
    substitution: Substitution,
}

/// What the arguments of a call choose among the `impl` functions of one trait that the lookup gives its receiver (§3.7.8).
enum ArgumentChoice {
    /// The one function whose parameters take the arguments.
    Chosen(DeclarationId),
    /// Two or more take them: nothing fixes the type the choice turns on (`E0181`).
    Several(Vec<DeclarationId>),
    /// None takes them: the call goes on with the first, whose parameters refuse the arguments (`E0180`), one mistake one
    /// diagnostic.
    Untaken(DeclarationId),
    /// The candidates are of several traits, or the arguments do not tell them apart: they choose nothing (`E0164`).
    NotChosen,
}
