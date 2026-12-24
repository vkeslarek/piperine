//! How deep a function reaches the analog intrinsics (§14.2.1): the calls of a body, its methods and the functions it names,
//! followed until no new one is found.

use std::collections::BTreeSet;

use super::Elaboration;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, LanguageItem, PomResolution};
use crate::types::Callee;

/// The analog intrinsics some code reaches, however deep the calls.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::elaboration) struct IntrinsicReach {
    /// It reaches `ddx`.
    pub(in crate::elaboration) differentiates: bool,
    /// It reaches `ac_stim`.
    pub(in crate::elaboration) holds_stimulus: bool,
    /// It reaches `bound_step`.
    pub(in crate::elaboration) bounds: bool,
    /// It reaches a function that reads the past of a carrier (§14 rule 3a), whose site is of the body that calls it.
    pub(in crate::elaboration) reads_history: bool,
    /// It reaches `limit`, whose site is of the body that calls it (§14.7.6).
    pub(in crate::elaboration) limits: bool,
    /// It is a function value that takes a reference, whose calls name it where they stand (§3 rule 7). Said of the value alone, never of a
    /// function that calls it.
    pub(in crate::elaboration) takes_a_reference: bool,
}

impl IntrinsicReach {
    /// Notes the call of `item`, when it is one of them.
    pub(in crate::elaboration) fn note(&mut self, item: Option<LanguageItem>) {
        match item {
            Some(LanguageItem::Ddx) => self.differentiates = true,
            Some(LanguageItem::AcStim) => self.holds_stimulus = true,
            Some(LanguageItem::BoundStep) => self.bounds = true,
            Some(LanguageItem::Limit) => self.limits = true,
            Some(item) if item.reads_a_carrier_history() => self.reads_history = true,
            _ => {}
        }
    }

    /// Adds what `other` reaches.
    pub(in crate::elaboration) fn join(&mut self, other: IntrinsicReach) {
        self.differentiates |= other.differentiates;
        self.holds_stimulus |= other.holds_stimulus;
        self.bounds |= other.bounds;
        self.limits |= other.limits;
        self.reads_history |= other.reads_history;
    }

    /// Whether any of them is reached, or a reference taken.
    pub(in crate::elaboration) fn any(self) -> bool {
        self.differentiates || self.holds_site()
    }

    /// Whether a part of the body that calls is reached: any intrinsic, whatever is taken.
    pub(in crate::elaboration) fn belongs_to_its_caller(self) -> bool {
        IntrinsicReach { takes_a_reference: false, ..self }.any()
    }

    /// Whether a site of the `analog` block is reached, an `ac_stim`, a `bound_step`, a `limit` or the past of a carrier, or a reference taken: a
    /// function value that does has no value of its own.
    pub(in crate::elaboration) fn holds_site(self) -> bool {
        self.holds_stimulus || self.bounds || self.reads_history || self.limits || self.takes_a_reference
    }
}

impl Elaboration<'_, '_> {
    /// The intrinsics a call of `function` reaches.
    pub(in crate::elaboration) fn function_reach(&self, function: DeclarationId) -> IntrinsicReach {
        if let Some(known) = self.state.analog.reaches.borrow().get(&function) {
            return *known;
        }
        let mut reach = IntrinsicReach::default();
        self.follow_calls(vec![function], &mut reach);
        self.state.analog.reaches.borrow_mut().insert(function, reach);
        reach
    }

    /// The intrinsics the code of the expression `expression` reaches, itself and what it holds.
    pub(in crate::elaboration) fn expression_reach(&self, expression: BodyExpressionId) -> IntrinsicReach {
        let mut inside = vec![expression];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut inside);
        self.code_reach(&inside)
    }

    /// The intrinsics the expressions `expressions` reach.
    pub(in crate::elaboration) fn code_reach(&self, expressions: &[BodyExpressionId]) -> IntrinsicReach {
        let mut reach = IntrinsicReach::default();
        let mut called = Vec::new();
        self.note_reach(expressions, &mut reach, &mut called);
        for function in called {
            reach.join(self.function_reach(function));
        }
        reach
    }

    /// Follows the functions `pending` names, and those they call, until no new one is found: notes in `reach` what their
    /// bodies call, and returns the functions followed.
    fn follow_calls(&self, mut pending: Vec<DeclarationId>, reach: &mut IntrinsicReach) -> BTreeSet<DeclarationId> {
        let mut seen = BTreeSet::new();
        while let Some(next) = pending.pop() {
            let DeclarationKind::Fn(declared) = &self.state.design.declaration_data(next).kind else { continue };
            if !seen.insert(next) {
                continue;
            }
            match &declared.body {
                Some(body) => self.note_reach(&self.body_expressions(body), reach, &mut pending),
                // a function of a trait with no body of its own runs the one an `impl` writes for the instance
                None if declared.abi.is_none() => pending.extend(self.implementations_named(next)),
                None => {}
            }
        }
        seen
    }

    /// Notes in `reach` the intrinsics `expressions` call, and pushes on `called` the functions they call or name.
    fn note_reach(&self, expressions: &[BodyExpressionId], reach: &mut IntrinsicReach, called: &mut Vec<DeclarationId>) {
        for expression in expressions {
            reach.note(self.state.types.core_item(*expression));
            if let Some(Callee::Function(function) | Callee::Method(function)) = self.state.types.callee(*expression) {
                called.push(function);
            }
            if let Some(Callee::Bound { item }) = self.state.types.callee(*expression) {
                called.push(item);
            }
            if let BodyExpressionKind::Path(path) = &self.state.design.expression_node(*expression).kind
                && let Some(PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution)
                && matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Fn(_))
            {
                called.push(named);
            }
        }
    }

    /// Every function `expressions` call or name, however deep the calls.
    pub(in crate::elaboration) fn functions_reached_from(&self, expressions: &[BodyExpressionId]) -> BTreeSet<DeclarationId> {
        let mut reach = IntrinsicReach::default();
        let mut called = Vec::new();
        self.note_reach(expressions, &mut reach, &mut called);
        self.follow_calls(called, &mut reach)
    }

    /// `expressions` and the expressions of every function they call or name, however deep the calls.
    pub(in crate::elaboration) fn with_called_code(&self, expressions: &[BodyExpressionId]) -> Vec<BodyExpressionId> {
        let mut code = expressions.to_vec();
        for function in self.functions_reached_from(expressions) {
            if let DeclarationKind::Fn(declared) = &self.state.design.declaration_data(function).kind
                && let Some(body) = &declared.body
            {
                code.extend(self.body_expressions(body));
            }
        }
        code
    }

    /// The functions the `impl`s write under the name of the trait's function `item`.
    pub(in crate::elaboration) fn implementations_named(&self, item: DeclarationId) -> Vec<DeclarationId> {
        let Some(name) = self.state.design.declaration_data(item).name.as_ref().map(|name| name.text.as_str()) else { return Vec::new() };
        let written = self.state.impls.impls().iter().flat_map(|entry| self.state.design.declaration_data(entry.declaration).children.iter().copied());
        written.filter(|child| *child != item && self.state.design.declaration_data(*child).name.as_ref().is_some_and(|other| other.text == name)).collect()
    }
}
