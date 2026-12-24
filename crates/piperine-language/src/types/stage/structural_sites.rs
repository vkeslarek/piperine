//! The reads of a † row of T1 that are no site recorded where an expression is typed (Appendix B.2.1, Part III §8.1.2): the
//! condition, the discriminant and the guards of an `if` or a `match` that chooses structure (row 4: a node the choice
//! yields, or an instance it places), the trip count of a loop whose body places or contributes (row 18), and what decides
//! whether the `max` of a `delay` is given (row 15 †: a choice of structure, decided at elaboration), with the table of a
//! `table_model`, whose interpolant is computed once at elaboration (§22.2.15, Appendix C). A param read there is
//! structural, so the checker answers `is_structural_param` for them as for every other † row. The kind of a branch a param
//! alone selects among contributions (§11 rule 3) is held by elaboration, which reads the contributions' kinds.

use std::collections::{BTreeMap, BTreeSet};

use crate::elaboration::{CoreSite, ProbeChoices};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, Design, LanguageItem};
use crate::types::carrier::event_sources::EventSources;
use crate::types::{Callee, CheckedType};

use super::judge::GivenInput;

/// The optional inputs of the core modules and the argument map they are read through.
pub(in crate::types) struct OptionalInputs {
    /// Each optional input, or each argument a caller gives the value input it forwards.
    pub(in crate::types) expressions: Vec<BodyExpressionId>,
    /// The arguments the callers give each value input, `None` for one left out.
    pub(in crate::types) arguments: BTreeMap<DeclarationId, Vec<Option<BodyExpressionId>>>,
}

/// The expressions standing at a † row of T1 that the checker finds by their form.
pub(in crate::types) struct StructuralSites<'a, 'd> {
    /// The design the expressions are read in.
    design: &'d Design,
    /// The type the check gave each expression.
    types: &'a [Option<CheckedType>],
    /// The callee the check recorded for each call.
    callees: &'a BTreeMap<BodyExpressionId, Callee>,
    /// What each placement or call gave each value input of its module: the argument a value input stands for.
    given: &'a [GivenInput],
}

impl<'a, 'd> StructuralSites<'a, 'd> {
    /// A reader over the typed expressions of `design`.
    pub(in crate::types) fn new(design: &'d Design, types: &'a [Option<CheckedType>], callees: &'a BTreeMap<BodyExpressionId, Callee>, given: &'a [GivenInput]) -> Self {
        StructuralSites { design, types, callees, given }
    }

    /// Every expression that stands at row 4 or row 18 by its form, and every table of samples.
    pub(in crate::types) fn roots(&self) -> Vec<BodyExpressionId> {
        let mut roots = Vec::new();
        // a choice a probe reads is a dispatch on its selector and makes no structure (`probe_choices.rs`)
        let probed = ProbeChoices::of(self.design, |call| matches!(self.callees.get(&call), Some(Callee::Core(LanguageItem::Ddx))));
        for index in 0..self.design.expression_count() {
            let expression = BodyExpressionId(index as u32);
            if self.types[expression.index()].is_none() || probed.contains(&expression) {
                continue;
            }
            match &self.design.expression_node(expression).kind {
                BodyExpressionKind::If { condition, then, else_ } if self.chooses_structure(expression, std::iter::once(then.statements.as_slice()).collect(), else_.iter().copied()) => roots.push(*condition),
                BodyExpressionKind::Match { scrutinee, arms } if self.chooses_structure(expression, Vec::new(), arms.iter().map(|arm| arm.body)) => {
                    roots.push(*scrutinee);
                    roots.extend(arms.iter().filter_map(|arm| arm.guard));
                }
                BodyExpressionKind::For { iter, body, .. } if self.builds_structure(&body.statements, std::iter::empty()) => roots.push(*iter),
                BodyExpressionKind::Call { arguments, .. } if self.reads_a_table(expression) => roots.extend(arguments.get(1).map(|table| table.value)),
                BodyExpressionKind::While { condition, body } if self.builds_structure(&body.statements, std::iter::empty()) => roots.push(*condition),
                _ => {}
            }
        }
        roots
    }

    /// Whether the call `expression` is one of `table_model`, whose second argument is its table.
    fn reads_a_table(&self, expression: BodyExpressionId) -> bool {
        matches!(self.callees.get(&expression), Some(Callee::Function(function)) if self.design.language_items().item(*function) == Some(LanguageItem::TableModel))
    }

    /// Whether the `if` or `match` `expression`, whose branches are the statements `blocks` and the expressions `branches`,
    /// yields a node or places a module with no result in a branch: the condition then chooses structure (row 4). A module with a
    /// result is placed whatever the condition, which chooses only the value read (§8.3.4).
    fn chooses_structure<'s>(&self, expression: BodyExpressionId, blocks: Vec<&'s [crate::pom::BodyStatementId]>, branches: impl Iterator<Item = BodyExpressionId>) -> bool {
        let yields_node = matches!(self.types[expression.index()], Some(CheckedType::Node(_) | CheckedType::AnyNode));
        yields_node || blocks.iter().any(|statements| self.places(statements, std::iter::empty(), Self::is_plain)) || branches.into_iter().any(|branch| self.places(&[], std::iter::once(branch), Self::is_plain))
    }

    /// Whether a loop body, the statements `statements`, places an instance or a core site, or contributes (row 18).
    fn builds_structure(&self, statements: &[crate::pom::BodyStatementId], roots: impl Iterator<Item = BodyExpressionId>) -> bool {
        let contributes = BodyWalk::new(self.design).nested_statements(statements).iter().any(|statement| matches!(self.design.statement_node(*statement).kind, BodyStatementKind::Contribution { .. }));
        contributes || self.places(statements, roots, |_, _| true) || self.places_core_sites(statements)
    }

    /// Whether `statements` place a core site (§8.3.6) or an event source (§13 rule 10) that has one copy per iteration of the loop around it.
    fn places_core_sites(&self, statements: &[crate::pom::BodyStatementId]) -> bool {
        let walk = BodyWalk::new(self.design);
        let mut below = Vec::new();
        for statement in walk.nested_statements(statements) {
            for expression in walk.statement_own_expressions(statement) {
                walk.descendants_depth_first(expression, &mut below);
            }
        }
        let sources = EventSources::new(self.design, self.callees);
        below.into_iter().any(|expression| matches!(self.callees.get(&expression), Some(Callee::Core(item)) if CoreSite::of(Some(*item)).is_some()) || sources.may_give(expression))
    }

    /// Whether the module `module` has no result: its instance is no value.
    fn is_plain(&self, module: DeclarationId) -> bool {
        matches!(&self.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.return_type.is_none())
    }

    /// Whether `statements` and `roots` place an instance of a module that is `counted`: a call whose callee the check recorded as a
    /// module.
    fn places(&self, statements: &[crate::pom::BodyStatementId], roots: impl Iterator<Item = BodyExpressionId>, counted: impl Fn(&Self, DeclarationId) -> bool) -> bool {
        let walk = BodyWalk::new(self.design);
        let mut pending: Vec<BodyExpressionId> = roots.collect();
        pending.extend(walk.nested_statements(statements).into_iter().chain(statements.iter().copied()).flat_map(|statement| walk.statement_own_expressions(statement)));
        let mut visited = std::collections::BTreeSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            if matches!(self.callees.get(&at), Some(Callee::Module(module)) if counted(self, *module)) {
                return true;
            }
            pending.extend(walk.expression_children(&self.design.expression_node(at).kind));
        }
        false
    }

    /// Whether the check typed `expression` as an `Option`.
    fn is_optional(&self, expression: BodyExpressionId) -> bool {
        self.types[expression.index()].as_ref().is_some_and(|ty| ty.is_optional(self.design))
    }

    /// The optional inputs of the core modules (the `max` of a `delay`): whether each is given is a choice of structure (row 15 †,
    /// §8.1.2), which the evaluator reads (`evaluation/presence.rs`). One that forwards a value input of its module is the
    /// argument each caller gives that input, the caller's own params deciding it there (the argument map of the placements).
    pub(in crate::types) fn optional_inputs(&self) -> OptionalInputs {
        let mut arguments: BTreeMap<DeclarationId, Vec<Option<BodyExpressionId>>> = BTreeMap::new();
        for entry in self.given {
            arguments.entry(entry.input).or_default().push(entry.argument);
        }
        OptionalInputs { expressions: self.optional_expressions(), arguments }
    }

    /// Each optional input of a core module, or each argument a caller gives the value input it forwards.
    fn optional_expressions(&self) -> Vec<BodyExpressionId> {
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        for index in 0..self.design.expression_count() {
            let expression = BodyExpressionId(index as u32);
            let BodyExpressionKind::Call { arguments, .. } = &self.design.expression_node(expression).kind else { continue };
            if self.types[expression.index()].is_none() || !matches!(self.callees.get(&expression), Some(Callee::Core(_))) {
                continue;
            }
            for value in arguments.iter().map(|argument| argument.value).filter(|value| self.is_optional(*value)) {
                self.given_through_inputs(value, &mut found, &mut seen);
            }
        }
        found
    }

    /// Adds `expression` to `found`, or, when it forwards a value input, each argument a caller gives that input; a value input
    /// read below its top is read through the arguments its callers give, which are added as well.
    fn given_through_inputs(&self, expression: BodyExpressionId, found: &mut Vec<BodyExpressionId>, seen: &mut BTreeSet<BodyExpressionId>) {
        if !seen.insert(expression) {
            return;
        }
        let read = match self.design.input_it_forwards(expression) {
            Some(input) => BTreeSet::from([input]),
            None => {
                found.push(expression);
                self.design.inputs_read_in(expression)
            }
        };
        for input in read {
            for argument in self.given.iter().filter(|entry| entry.input == input).filter_map(|entry| entry.argument) {
                self.given_through_inputs(argument, found, seen);
            }
        }
    }
}
