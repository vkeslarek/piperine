//! `Lift`, the one implicit conversion (§3.2.3): an argument that does not unify with its parameter's type `P` is passed as
//! `Lift::lift(x)` through the one impl `P: Lift<U>` that accepts it. It is consulted at an argument of a call, a connection
//! of a placement and a value of a param block alone, once, never in a chain, and never for a bare type parameter. The
//! checker names no type for this: `x` for a `T?` parameter is `Some(x)` because `std` writes
//! `impl<T> Lift<T> for T?`, and a model's own impl lifts its type the same way.

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, LanguageItem};
use crate::types::generics::bounds::BoundCheck;
use crate::types::generics::inference::AmbiguousCall;
use crate::types::{CheckedType, Instantiation};
use crate::types::result_table::LiftedArgument;

use super::literal_variables::LiteralVariables;
use super::tables::{LiftAlternatives, LiftChoice, LiftSite};
use super::ExpressionTyping;

/// One impl `P: Lift<U>` that applies to a parameter's type `P`: its `lift` function and the type `U` it accepts.
#[derive(Debug, Clone)]
struct LiftCandidate {
    /// The `lift` function of the impl, with the arguments of a generic impl.
    lift: Instantiation,
    /// The type of the argument the impl accepts.
    accepts: CheckedType,
}

impl ExpressionTyping<'_, '_> {
    /// Whether a `Lift` impl may lift a value into a parameter of type `declared` (§3.2.3), its parameters still open.
    pub(in crate::types) fn may_lift_into(&mut self, declared: &CheckedType) -> bool {
        !self.lifts_into(declared).is_empty()
    }

    /// The types a `Lift` impl lifts into `ty` (its `U`s, §3.2.3): none for a bare type parameter.
    pub(in crate::types) fn lift_sources(&mut self, ty: &CheckedType) -> Vec<CheckedType> {
        self.lifts_into(ty).into_iter().map(|candidate| candidate.accepts).collect()
    }

    /// The reference `expr`, read as a `value`, passed to an optional reference parameter: `Some` of what it reads, by the
    /// `impl` of `Lift` `std` writes for an optional (§3.2.3, §3.2.8).
    pub(in crate::types) fn lift_read_reference(&mut self, expr: BodyExpressionId, value: &CheckedType) {
        let Some(optional) = CheckedType::optional(self.state.design, value.clone()) else { return };
        let candidates = self.lifts_into(&optional);
        if let Some(wrapping) = candidates.iter().find(|candidate| self.state.design.is_declared_in_std(candidate.lift.item)) {
            self.lift_by(expr, &optional, value, wrapping);
        }
    }

    /// The impls `ty: Lift<U>` that apply to the parameter type `ty`, each with its `lift` function and its `U` read for
    /// `ty`: none for a bare type parameter, which an argument binds (§3.2.3).
    fn lifts_into(&mut self, ty: &CheckedType) -> Vec<LiftCandidate> {
        if matches!(ty, CheckedType::Param(_)) {
            return Vec::new();
        }
        let Some(trait_item) = self.state.design.language_items().declaration(LanguageItem::LiftLift) else { return Vec::new() };
        let Some(trait_decl) = self.state.design.declaration_data(trait_item).parent else { return Vec::new() };
        let table = std::rc::Rc::clone(&self.state.traits);
        let entries: Vec<_> = table.implementing(ty, trait_decl, &mut |candidate, bound| BoundCheck::new(self).satisfies(candidate, bound)).into_iter().cloned().collect();
        let name = self.state.design.declaration_data(trait_item).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let mut candidates = Vec::new();
        for entry in entries {
            let (Some(function), Some(accepted)) = (table.item(entry.declaration, &name), entry.trait_arguments.first().and_then(|argument| match argument { crate::pom::GenericArgumentNode::Type(ty) => Some(*ty), crate::pom::GenericArgumentNode::Const(_) => None })) else { continue };
            let substitution = self.impl_substitution_for(function, ty);
            let Some(accepted) = self.lower_type_quietly(accepted) else { continue };
            let arguments = self.impl_arguments_of(function, &substitution);
            candidates.push(LiftCandidate { lift: Instantiation { item: function, arguments }, accepts: substitution.apply(&accepted) });
        }
        candidates
    }
}

impl ExpressionTyping<'_, '_> {
    /// `check` of the argument `expr` of a call, a connection of a placement or a value of a param block (§3.2.3). The argument
    /// is typed once (`typed_at_lift_site`); what it is found to be decides: one that unifies with `expected` passes as it is,
    /// one that does not is lifted by the one impl `expected: Lift<U>` whose `U` it is, recorded; two such impls are `E0181`,
    /// none the mismatch (`misfit_code`). A literal with no suffix, the argument or a part of it, that its own type does not take is
    /// decided by the impls whose types take every part (`LiftChoice`): two are `E0181`. Nothing is typed twice, so nothing is
    /// taken back.
    pub(in crate::types) fn lifted_argument(&mut self, expr: BodyExpressionId, expected: &CheckedType) {
        let candidates = self.lifts_into(expected);
        if candidates.is_empty() {
            self.check_without_lift(expr, expected);
            return;
        }
        let alternatives = LiftAlternatives { own: Some(expected.clone()), accepted: candidates.iter().map(|candidate| candidate.accepts.clone()).enumerate().collect() };
        let outer = self.state.values.lift_choice.replace(LiftChoice::start(candidates.len()));
        let outer_argument = self.state.values.lift_argument.replace(expr);
        let outer_expected = self.state.values.lift_expected.replace(expected.clone());
        let reported = self.state.diagnostics.count();
        let typed = self.typed_at_lift_site(expr, alternatives.clone());
        self.state.values.lift_choice = outer;
        self.state.values.lift_argument = outer_argument;
        self.state.values.lift_expected = outer_expected;
        let Some(found) = typed.map(|found| self.resolved(&found)).filter(|found| !self.settles_an_exit(expr, found, expected)) else { return };
        // every value part, of every branch and arm, read once the argument is typed, so their order decides nothing
        let mut choice = LiftChoice::start(candidates.len());
        self.narrow_by_parts(expr, &alternatives, &mut choice);
        if choice.literal && !choice.own {
            // a part refused while it was typed is the one diagnostic of the argument
            if self.state.diagnostics.count() > reported {
                return;
            }
            // a literal with no suffix, written as the argument or as the value of a part of it, that the types of two impls
            // may take with every other part: the lift is ambiguous (§3.2.3), unless the integer literals' default `i32` is
            // taken by one of them alone (§1.4.2)
            if choice.impls.len() > 1 && !self.chosen_by_the_integer_default(&found, &choice, &candidates) {
                let accepted: Vec<CheckedType> = choice.impls.iter().filter_map(|index| candidates.get(*index)).map(|candidate| candidate.accepts.clone()).collect();
                self.two_lifts(expr, expected, &accepted);
                return;
            }
        }
        if self.generics().compatible(expr, &found, expected) {
            self.settle_checked(expr, Some(found), expected);
            return;
        }
        // each impl is weighed with its own parameters fresh: what the argument holds at their place gives them (§3.2.18)
        let accepting = self.fitting(std::slice::from_ref(&found), &candidates, |this, found, candidate: &LiftCandidate| {
            let accepts = this.accepted_for(candidate.lift.item, &candidate.accepts, &found[0]);
            this.generics().compatible(expr, &found[0], &accepts) && this.state.literals.admits(&found[0], &accepts)
        });
        // a part refused while it was typed is the one diagnostic of the argument
        if accepting.len() > 1 && self.state.diagnostics.count() > reported {
            return;
        }
        match &accepting[..] {
            [only] => self.lift_by(expr, expected, &found, only),
            [] => {
                let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
                let code = self.misfit_code(expr);
                self.report_found_mismatch(expr, file, span, Some(found.clone()), expected, code);
                self.settle_checked(expr, Some(found), expected);
            }
            _ => {
                let accepted: Vec<CheckedType> = accepting.iter().map(|candidate| candidate.accepts.clone()).collect();
                self.two_lifts(expr, expected, &accepted);
            }
        }
    }

    /// Whether the argument `expr` is an exit, found to be `found`: it gives no value to lift and fits `expected` (§1.5.16).
    fn settles_an_exit(&mut self, expr: BodyExpressionId, found: &CheckedType, expected: &CheckedType) -> bool {
        let is_an_exit = *found == CheckedType::Never;
        if is_an_exit {
            self.settle_checked(expr, Some(found.clone()), expected);
        }
        is_an_exit
    }

    /// The type of `expr`, typed once where a `Lift` position (§3.2.3) wants one of `alternatives`: the type the parameter's
    /// own type gives it first, then the type each `Lift` impl of it accepts. A form that takes its type from its position (`None`, `..`, a
    /// path, a call or a constructor generic over its result, `Some(e)`, whose `e` is typed the same way) is typed against
    /// the first, and a generic call learns from all of them after its own arguments (`learn_from_expected`); a form whose
    /// type is read from its parts (a block, a branch, a `match`, a tuple, an array) is inferred with each value part typed at
    /// the position (`lift_parts`); a literal, a loop and a closure are inferred, a literal with no suffix as `Float<_>` or
    /// `{integer}` (§1.4.4), whose type the one type that accepts the whole argument fixes. Nothing is reported when the type found is not the first: the position
    /// judges it. Recorded as found.
    pub(in crate::types) fn typed_at_lift_site(&mut self, expr: BodyExpressionId, alternatives: LiftAlternatives) -> Option<CheckedType> {
        let Some(first) = alternatives.first().cloned() else { return self.infer(expr) };
        // a form that waits for its type (`None`) is typed against a type it may become: which one is decided after, by every
        // type of the position it fits (`narrow_by_form`)
        let expected = match self.waiting_form(expr) {
            Some(form) => alternatives.types().into_iter().find(|alternative| form.fits(alternative)).unwrap_or(first),
            None => first,
        };
        let node = self.state.design.expression_node(expr).clone();
        let found = match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.typed_at_lift_site(*inner, alternatives.clone()),
            BodyExpressionKind::Block(_) | BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Tuple(_) | BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. } => return self.parts_at_lift_site(expr, &alternatives),
            BodyExpressionKind::Loop { .. } | BodyExpressionKind::Closure { .. } | BodyExpressionKind::Literal(_) => {
                let found = self.infer(expr);
                return self.narrowed_by_part(found, &alternatives);
            }
            _ => self.position_typed_at_lift_site(expr, &expected, alternatives.clone()),
        };
        self.state.result.expressions[expr.index()] = Some(found.clone().unwrap_or(expected));
        self.narrowed_by_part(found, &alternatives)
    }

    /// Narrows `choice` by every value part of `expr`, an argument typed where it may take `alternatives`: a part that waits for
    /// its type (a literal with no suffix, `None`, a generic call of such forms) by the types it may become, never by the type
    /// another part gave it; any other part by the type it was found to be. Every branch of an `if` and every arm of a `match`
    /// is read, whichever was typed first.
    fn narrow_by_parts(&mut self, expr: BodyExpressionId, alternatives: &LiftAlternatives, choice: &mut LiftChoice) {
        // a generic call two impls fit on its own (`ambiguous_call`) leaves those, and waits for its type as a literal does
        if let Some(impls) = self.state.values.ambiguous_parts.remove(&expr) {
            choice.own = false;
            choice.impls.retain(|index| impls.contains(index));
            choice.literal = true;
            return;
        }
        let node = self.state.design.expression_node(expr).clone();
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.narrow_by_parts(*inner, alternatives, choice),
            BodyExpressionKind::Literal(_) if self.integer_literal_waits(expr) => self.narrow_by_integer_literal(expr, alternatives, choice),
            BodyExpressionKind::Block(_) | BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Tuple(_) | BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. } => {
                for (part, part_alternatives) in self.value_parts(expr, alternatives) {
                    self.narrow_by_parts(part, &part_alternatives, choice);
                }
            }
            _ => match self.waiting_form(expr) {
                Some(form) => choice.narrow_by_form(alternatives, &form),
                None => self.narrow_by_type(expr, alternatives, choice),
            },
        }
    }

    /// Narrows `choice` by the type `expr` was found to be, where it may take `alternatives`.
    fn narrow_by_type(&self, expr: BodyExpressionId, alternatives: &LiftAlternatives, choice: &mut LiftChoice) {
        if let Some(found) = &self.state.result.expressions[expr.index()] {
            let read = self.state.literals.read_for_choice(found);
            choice.narrow(alternatives, |ty| self.part_takes(&read, ty));
        }
    }

    /// Narrows `choice` by the integer literal with no suffix `expr`, where it may take `alternatives`: by the integer types its
    /// value fits (§1.4.2); one its parameter's own type does not take took the type of an impl.
    fn narrow_by_integer_literal(&self, expr: BodyExpressionId, alternatives: &LiftAlternatives, choice: &mut LiftChoice) {
        let Some(found) = &self.state.result.expressions[expr.index()] else { return };
        let read = self.state.literals.read_for_choice(found);
        let own = alternatives.own.as_ref().is_some_and(|own| self.part_takes(&read, own));
        choice.narrow(alternatives, |ty| self.part_takes(&read, ty));
        choice.literal |= !own;
    }

    /// Whether a part of the type `read`, as a choice reads it, may be of the type `ty`: it fits it, and an integer literal's
    /// open type in it holds its values there (§1.4.2).
    fn part_takes(&self, read: &CheckedType, ty: &CheckedType) -> bool {
        read.fits(ty) && self.state.literals.admits(read, ty)
    }

    /// `found`, the type of a part of an argument typed where it may take `alternatives`, after it narrows the argument's
    /// `lift_choice`.
    fn narrowed_by_part(&mut self, found: Option<CheckedType>, alternatives: &LiftAlternatives) -> Option<CheckedType> {
        if let Some(found) = found.as_ref() {
            let read = self.state.literals.read_for_choice(found);
            let mut choice = self.state.values.lift_choice.take();
            if let Some(choice) = choice.as_mut() {
                choice.narrow(alternatives, |ty| self.part_takes(&read, ty));
            }
            self.state.values.lift_choice = choice;
        }
        found
    }

    /// Whether exactly one of the impls `choice` leaves, of the `candidates`, accepts the argument of type `found` with its
    /// integer literals read as their default `i32` (`LiteralVariables::by_the_integer_default`, §1.4.2): two that take an integer
    /// literal are told apart by it.
    fn chosen_by_the_integer_default(&mut self, found: &CheckedType, choice: &LiftChoice, candidates: &[LiftCandidate]) -> bool {
        let taking: Vec<&LiftCandidate> = choice.impls.iter().filter_map(|index| candidates.get(*index)).collect();
        let by_default = LiteralVariables::by_the_integer_default(self, std::slice::from_ref(found), taking, |this, defaulted, candidate| this.state.literals.takes_as(&defaulted[0], &candidate.accepts));
        by_default.len() == 1
    }

    /// `typed_at_lift_site` of a form whose type is read from its parts: the form is inferred, each of its value parts
    /// typed at the position with the types it may take there (`value_parts`).
    fn parts_at_lift_site(&mut self, expr: BodyExpressionId, alternatives: &LiftAlternatives) -> Option<CheckedType> {
        let parts = self.value_parts(expr, alternatives);
        for (part, part_alternatives) in &parts {
            self.state.values.lift_parts.insert(*part, part_alternatives.clone());
        }
        let found = self.infer(expr);
        for (part, _) in parts {
            self.state.values.lift_parts.remove(&part);
        }
        found
    }

    /// The value parts of `expr` at a position that wants one of `alternatives`, each with the types it may take: the sources of
    /// its value take `alternatives`; the items of a tuple take the item at their index of each tuple alternative of that length, the
    /// items of an array the item type of each array alternative. A `loop` is not asked: its `break`s fix one another's type, so it
    /// is inferred whole (`typed_at_lift_site`). A part no alternative reaches is left out, and is inferred as it is.
    fn value_parts(&self, expr: BodyExpressionId, alternatives: &LiftAlternatives) -> Vec<(BodyExpressionId, LiftAlternatives)> {
        let items = alternatives.part(|alternative| match alternative {
            CheckedType::Array(item, _) => Some((**item).clone()),
            _ => None,
        });
        let parts: Vec<(BodyExpressionId, LiftAlternatives)> = match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Tuple(elements) => elements.iter().enumerate().map(|(index, element)| {
                let at_index = alternatives.part(|alternative| match alternative {
                    CheckedType::Tuple(types) if types.len() == elements.len() => Some(types[index].clone()),
                    _ => None,
                });
                (*element, at_index)
            }).collect(),
            BodyExpressionKind::Array(elements) => elements.iter().map(|element| (*element, items.clone())).collect(),
            BodyExpressionKind::ArrayRepeat { element, .. } => vec![(*element, items)],
            _ => BodyWalk::new(self.state.design).value_sources(expr).into_iter().map(|source| (source, alternatives.clone())).collect(),
        };
        parts.into_iter().filter(|(_, part_alternatives)| !part_alternatives.is_empty()).collect()
    }

    /// `typed_at_lift_site` of a form that takes its type from its position: typed against `expected`, the first of
    /// `alternatives`, which the form reads while it is typed; an item read through a template takes the value type the
    /// position wants (§8.4.8), as in `check`.
    fn position_typed_at_lift_site(&mut self, expr: BodyExpressionId, expected: &CheckedType, alternatives: LiftAlternatives) -> Option<CheckedType> {
        if self.modules().template_read_of(expr).is_some() && expected.is_value() {
            self.infer(expr);
            if self.modules().fix_template_read(expr, expected) {
                return Some(expected.clone());
            }
        }
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let outer = self.state.values.lift_site.replace(LiftSite { argument: expr, alternatives });
        let found = self.expected_flow(expr, &node, file, expected, "E0180");
        self.state.values.lift_site = outer;
        found
    }

    /// A generic call at a `Lift` position that two types the `Lift` impls of the position accept fit, each teaching it
    /// something else (§3.2.3): `E0181` at the call when it is the whole argument. A call that is a part of the argument (a
    /// block's value, a branch, an item) is judged with the other parts, which may leave one impl (`narrow_by_parts`).
    pub(in crate::types) fn ambiguous_call(&mut self, ambiguous: AmbiguousCall) {
        if self.state.values.lift_argument != Some(ambiguous.call) {
            self.state.values.ambiguous_parts.insert(ambiguous.call, ambiguous.impls);
            return;
        }
        let call = ambiguous.call;
        let span = self.state.design.expression_node(call).span;
        let file = self.file_of_expression(call);
        let named = match self.state.values.lift_expected.clone() {
            Some(expected) => {
                let candidates = self.lifts_into(&expected);
                let accepted: Vec<CheckedType> = ambiguous.impls.iter().filter_map(|index| candidates.get(*index)).map(|candidate| candidate.accepts.clone()).collect();
                self.lift_impls_named(&expected, &accepted)
            }
            None => format!("{} impls of `Lift`", ambiguous.count),
        };
        // the call is the whole argument: the one wording of an ambiguous lift (`two_lifts`), whatever form the argument has
        let message = format!("{named} each accept this argument: the lift is ambiguous (§3.2.3)");
        self.coded(file, "E0181", span, message, "more than one `Lift` impl accepts it");
    }

    /// `E0181` at `expr`: the impls of `Lift` for `expected` that accept the types `accepted` each accept it (§3.2.3).
    fn two_lifts(&mut self, expr: BodyExpressionId, expected: &CheckedType, accepted: &[CheckedType]) {
        // two impls that overlap are the `E0187` of the overlap (§3.7.6): the choice between them says nothing of its own
        if self.overlapping_lifts(expected, accepted) {
            return;
        }
        let span = self.state.design.expression_node(expr).span;
        let file = self.file_of_expression(expr);
        let message = format!("{} each accept this argument: the lift is ambiguous (§3.2.3)", self.lift_impls_named(expected, accepted));
        self.coded(file, "E0181", span, message, "more than one `Lift` impl accepts it");
    }

    /// Whether two of the `Lift` impls of `expected` that accept one of `accepted` overlap.
    fn overlapping_lifts(&mut self, expected: &CheckedType, accepted: &[CheckedType]) -> bool {
        let Some(trait_decl) = self.state.design.language_items().declaration(LanguageItem::LiftLift).and_then(|function| self.state.design.declaration_data(function).parent) else { return false };
        let implementations: Vec<DeclarationId> = self
            .lifts_into(expected)
            .into_iter()
            .filter(|candidate| accepted.contains(&candidate.accepts))
            .filter_map(|candidate| self.state.design.declaration_data(candidate.lift.item).parent)
            .collect();
        implementations.iter().enumerate().any(|(at, earlier)| implementations[at + 1..].iter().any(|later| BoundCheck::new(self).impl_arguments_overlap((*earlier, *later), trait_decl, true)))
    }

    /// The impls of `Lift` for `expected` that accept `accepted`, named: "the impls `Lift<f32>` and `Lift<f64>` of `VR`".
    fn lift_impls_named(&self, expected: &CheckedType, accepted: &[CheckedType]) -> String {
        let names: Vec<String> = accepted.iter().map(|ty| format!("`Lift<{}>`", ty.name(self.state.design))).collect();
        let listed = match names.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        };
        format!("the impls {listed} of `{}`", expected.source_name(self.state.design))
    }

    /// The argument `expr`, found of type `found`, lifted into `expected` by the one impl `only` that accepts it: the impl fixes
    /// the literals the argument carries (§1.4.4), and the lift records the parameters of a generic impl the argument gives.
    fn lift_by(&mut self, expr: BodyExpressionId, expected: &CheckedType, found: &CheckedType, only: &LiftCandidate) {
        self.meet_literals(expr, found, &only.accepts);
        let mut found = self.resolved(found);
        // a literal left open takes a width that only the instance or the placement knows as the value of any position does
        if only.accepts.has_a_term_of_the_instance() && (self.state.literals.holds_open_integer(&found) || !found.inferred_widths().is_empty()) {
            self.check(expr, &only.accepts);
            found = only.accepts.clone();
        }
        let arguments = self.lift_arguments_for(only.lift.item, (expected, &only.accepts), &found);
        self.record_lift(expr, expected, Instantiation { item: only.lift.item, arguments });
    }

    /// Records that the argument `expr` is passed as `lift(expr)` for a parameter of type `expected`; the lift of `std` into
    /// an enum is also read as the wrapping variant of it (`Some`).
    fn record_lift(&mut self, expr: BodyExpressionId, expected: &CheckedType, lift: Instantiation) {
        if matches!(expected, CheckedType::Enum(_)) && self.state.design.is_declared_in_std(lift.item) {
            self.state.result.somes.insert(expr);
        }
        self.reach(lift.item);
        self.state.result.lifts.insert(expr, LiftedArgument { lift, given: expected.clone() });
    }
}
