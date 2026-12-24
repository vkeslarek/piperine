//! The reads of a † row of T1 that are no site recorded where an expression is typed (Appendix B.2.1, Part III §8.1.2): the
//! condition, the discriminant and the guards of an `if` or a `match` that chooses structure (row 4: a node the choice
//! yields, a bundle, an array of carriers, or an instance it places), the values given to a function that gives a node, the trip
//! count of a loop whose body places or contributes (row 18), and what decides whether the `max` of a `delay` is given (row 15 †: a choice of structure, decided at elaboration), with the table of a
//! `table_model`, whose interpolant is computed once at elaboration (§22.2.15, Appendix C). A param read there is
//! structural, so the checker answers `is_structural_param` for them as for every other † row. The kind of a branch a param
//! alone selects among contributions (§11 rule 3) is held by elaboration, which reads the contributions' kinds.

use std::collections::{BTreeMap, BTreeSet};

use crate::elaboration::{CoreSite, ProbeChoices};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, Design, LanguageItem};
use crate::types::{Callee, CheckedType, Types};

use super::judge::JudgedInput;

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
    /// What the check found: the type of each expression, the callee of each call and the handles.
    types: &'a Types<'d>,
    /// What each placement or call gave each value input of its module: the argument a value input stands for.
    given: &'a [JudgedInput],
}

impl<'a, 'd> StructuralSites<'a, 'd> {
    /// A reader over the typed expressions of `design`.
    pub(in crate::types) fn new(design: &'d Design, types: &'a Types<'d>, given: &'a [JudgedInput]) -> Self {
        StructuralSites { design, types, given }
    }

    /// Every expression that stands at row 4 or row 18 by its form, and every table of samples.
    pub(in crate::types) fn roots(&self) -> Vec<BodyExpressionId> {
        let mut roots = Vec::new();
        // a choice a probe reads is a dispatch on its selector and makes no structure (`probe_choices.rs`)
        let probed = ProbeChoices::of(self.design, |call| matches!(self.types.callee(call), Some(Callee::Core(LanguageItem::Ddx))));
        let arrays = self.choices_of_array_references();
        for index in 0..self.design.expression_count() {
            let expression = BodyExpressionId(index as u32);
            if self.types.value_type(expression).is_none() || probed.contains(&expression) {
                continue;
            }
            let chooses = |blocks: Vec<&[BodyStatementId]>, branches: Vec<BodyExpressionId>| arrays.contains(&expression) || self.chooses_structure(expression, blocks, branches.into_iter());
            let kind = &self.design.expression_node(expression).kind;
            match kind {
                BodyExpressionKind::If { then, else_, .. } if chooses(vec![then.statements.as_slice()], else_.iter().copied().collect()) => roots.extend(kind.conditions()),
                BodyExpressionKind::Match { arms, .. } if chooses(Vec::new(), arms.iter().map(|arm| arm.body).collect()) => roots.extend(kind.conditions()),
                // a function that gives a node chooses it by the values it is given
                BodyExpressionKind::Call { arguments, .. } | BodyExpressionKind::MethodCall { arguments, .. } if self.yields_hardware(expression) => roots.extend(arguments.iter().map(|argument| argument.value)),
                BodyExpressionKind::Call { arguments, .. } if self.reads_a_table(expression) => roots.extend(arguments.get(1).map(|table| table.value)),
                _ => {}
            }
        }
        roots.extend(self.trip_counts());
        roots
    }

    /// What decides the trip count of each loop whose body places or contributes (row 18): what a `for` goes over, the condition of a
    /// `while`.
    pub(in crate::types) fn trip_counts(&self) -> Vec<BodyExpressionId> {
        let mut counts = Vec::new();
        for index in 0..self.design.expression_count() {
            let expression = BodyExpressionId(index as u32);
            if self.types.value_type(expression).is_none() {
                continue;
            }
            match &self.design.expression_node(expression).kind {
                BodyExpressionKind::For { iter, body, .. } if self.builds_structure(&body.statements, std::iter::empty()) => counts.push(*iter),
                BodyExpressionKind::While { condition, body } if self.builds_structure(&body.statements, std::iter::empty()) => counts.push(*condition),
                _ => {}
            }
        }
        counts
    }

    /// Whether the call `expression` is one of `table_model`, whose second argument is its table.
    fn reads_a_table(&self, expression: BodyExpressionId) -> bool {
        matches!(self.types.callee(expression), Some(Callee::Function(function)) if self.design.language_items().item(function) == Some(LanguageItem::TableModel))
    }

    /// Whether the `if` or `match` `expression`, whose branches are the statements `blocks` and the expressions `branches`,
    /// yields a node or a bundle, or places a module with no result in a branch: the condition then chooses structure (row 4). A module with a
    /// result is placed whatever the condition, which chooses only the value read (§8.3.4).
    fn chooses_structure<'s>(&self, expression: BodyExpressionId, blocks: Vec<&'s [BodyStatementId]>, branches: impl Iterator<Item = BodyExpressionId>) -> bool {
        self.yields_hardware(expression) || blocks.iter().any(|statements| self.places(statements, std::iter::empty(), Self::is_plain)) || branches.into_iter().any(|branch| self.places(&[], std::iter::once(branch), Self::is_plain))
    }

    /// Whether the value of `expression` is a node or a bundle.
    fn yields_hardware(&self, expression: BodyExpressionId) -> bool {
        match self.types.value_type(expression) {
            Some(CheckedType::Node(_) | CheckedType::AnyNode) => true,
            Some(CheckedType::Struct(nominal)) => self.design.is_bundle_struct(nominal.declaration),
            _ => false,
        }
    }

    /// The `if`s and `match`es in the value of a `let` of an array of carriers or of nodes: which array the name stands for is chosen at
    /// elaboration (`elaboration/digital/references.rs`).
    fn choices_of_array_references(&self) -> BTreeSet<BodyExpressionId> {
        let mut inside = Vec::new();
        for index in 0..self.design.statement_count() as u32 {
            let BodyStatementKind::Let { pattern, initial_value: Some(initial), .. } = &self.design.statement_node(BodyStatementId(index)).kind else { continue };
            let BodyPatternKind::Identifier { binding, .. } = &self.design.pattern_node(*pattern).kind else { continue };
            if self.types.handle(*binding) && matches!(self.types.local(*binding), Some(CheckedType::Array(..))) {
                BodyWalk::new(self.design).descendants_depth_first(*initial, &mut inside);
            }
        }
        inside.into_iter().filter(|expression| matches!(self.design.expression_node(*expression).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. })).collect()
    }

    /// Whether a loop body, the statements `statements`, places an instance or a core site, or contributes (row 18).
    fn builds_structure(&self, statements: &[BodyStatementId], roots: impl Iterator<Item = BodyExpressionId>) -> bool {
        let contributes = BodyWalk::new(self.design).nested_statements(statements).iter().any(|statement| matches!(self.design.statement_node(*statement).kind, BodyStatementKind::Contribution { .. }));
        contributes || self.places(statements, roots, |_, _| true) || self.places_core_sites(statements)
    }

    /// Whether `statements` place a core site (§8.3.6) or an event source (§13 rule 10) that has one copy per iteration of the loop around it.
    fn places_core_sites(&self, statements: &[BodyStatementId]) -> bool {
        let walk = BodyWalk::new(self.design);
        let mut below = Vec::new();
        for statement in walk.nested_statements(statements) {
            for expression in walk.statement_own_expressions(statement) {
                walk.descendants_depth_first(expression, &mut below);
            }
        }
        let sources = self.types.event_sources();
        below.into_iter().any(|expression| matches!(self.types.callee(expression), Some(Callee::Core(item)) if CoreSite::of(Some(item)).is_some()) || sources.may_give(expression))
    }

    /// Whether the module `module` has no result: its instance is no value.
    fn is_plain(&self, module: DeclarationId) -> bool {
        matches!(&self.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.return_type.is_none())
    }

    /// Whether `statements` and `roots` place an instance of a module that is `counted`: a call whose callee the check recorded as a
    /// module.
    fn places(&self, statements: &[BodyStatementId], roots: impl Iterator<Item = BodyExpressionId>, counted: impl Fn(&Self, DeclarationId) -> bool) -> bool {
        let walk = BodyWalk::new(self.design);
        let mut pending: Vec<BodyExpressionId> = roots.collect();
        pending.extend(walk.nested_statements(statements).into_iter().chain(statements.iter().copied()).flat_map(|statement| walk.statement_own_expressions(statement)));
        let mut visited = std::collections::BTreeSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            if matches!(self.types.callee(at), Some(Callee::Module(module)) if counted(self, module)) {
                return true;
            }
            pending.extend(walk.expression_children(&self.design.expression_node(at).kind));
        }
        false
    }

    /// Whether the check typed `expression` as an `Option`.
    fn is_optional(&self, expression: BodyExpressionId) -> bool {
        self.types.value_type(expression).is_some_and(|ty| ty.is_optional(self.design))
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
            if self.types.value_type(expression).is_none() || !matches!(self.types.callee(expression), Some(Callee::Core(_))) {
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
