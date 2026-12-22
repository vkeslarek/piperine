//! The reads of a † row of T1 that are no site recorded where an expression is typed (Appendix B.2.1, Part III §8.1.2): the
//! condition, the discriminant and the guards of an `if` or a `match` that chooses structure (row 4: a node the choice
//! yields, or an instance it places), the trip count of a loop whose body places or contributes (row 18), and what decides
//! whether the `max` of a `delay` is given (row 15 †: a choice of structure, decided at elaboration). A param read there is
//! structural, so the checker answers `is_structural_param` for them as for every other † row. The kind of a branch a param
//! alone selects among contributions (§11 rule 3) is held by elaboration, which reads the contributions' kinds.

use std::collections::BTreeSet;

use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, DeclarationKind, Design, PomResolution};
use crate::types::{Callee, CheckedType};

use super::BindingValues;
use super::judge::GivenInput;

/// The expressions standing at a † row of T1 that the checker finds by their form.
pub(in crate::types) struct StructuralSites<'a, 'd> {
    /// The design the expressions are read in.
    design: &'d Design,
    /// The type the check gave each expression.
    types: &'a [Option<CheckedType>],
    /// The callee the check recorded for each call.
    callees: &'a std::collections::BTreeMap<BodyExpressionId, Callee>,
    /// The value a `let` stands for and the values assigned to it, to read through it.
    bindings: &'a BindingValues,
    /// What each placement or call gave each value input of its module: the argument a value input stands for.
    given: &'a [GivenInput],
}

impl<'a, 'd> StructuralSites<'a, 'd> {
    /// A reader over the typed expressions of `design`.
    pub(in crate::types) fn new(design: &'d Design, types: &'a [Option<CheckedType>], callees: &'a std::collections::BTreeMap<BodyExpressionId, Callee>, bindings: &'a BindingValues, given: &'a [GivenInput]) -> Self {
        StructuralSites { design, types, callees, bindings, given }
    }

    /// Every expression that stands at row 4 or row 18 by its form, and every one that decides whether an optional input of a
    /// core module is given (row 15 †).
    pub(in crate::types) fn roots(&self) -> Vec<BodyExpressionId> {
        let mut roots = Vec::new();
        let mut presence_seen = BTreeSet::new();
        for index in 0..self.design.expression_count() {
            let expression = BodyExpressionId(index as u32);
            if self.types[expression.index()].is_none() {
                continue;
            }
            match &self.design.expression_node(expression).kind {
                BodyExpressionKind::If { condition, then, else_ } if self.chooses_structure(expression, std::iter::once(then.statements.as_slice()).collect(), else_.iter().copied()) => roots.push(*condition),
                BodyExpressionKind::Match { scrutinee, arms } if self.chooses_structure(expression, Vec::new(), arms.iter().map(|arm| arm.body)) => {
                    roots.push(*scrutinee);
                    roots.extend(arms.iter().filter_map(|arm| arm.guard));
                }
                BodyExpressionKind::For { iter, body, .. } if self.builds_structure(&body.statements, std::iter::empty()) => roots.push(*iter),
                BodyExpressionKind::While { condition, body } if self.builds_structure(&body.statements, std::iter::empty()) => roots.push(*condition),
                // an optional input of a core module (the `max` of a `delay`): whether it is given is a choice of structure (§8.1.2), and
                // only what decides it is structural; the value of a given one stays at its own row
                BodyExpressionKind::Call { arguments, .. } if matches!(self.callees.get(&expression), Some(Callee::Core(_))) => {
                    for value in arguments.iter().map(|argument| argument.value).filter(|value| self.is_optional(*value)) {
                        self.presence_roots(value, &mut roots, &mut presence_seen);
                    }
                }
                _ => {}
            }
        }
        roots
    }

    /// Whether the `if` or `match` `expression`, whose branches are the statements `blocks` and the expressions `branches`,
    /// yields a node or places an instance in a branch: the condition then chooses structure (row 4).
    fn chooses_structure<'s>(&self, expression: BodyExpressionId, blocks: Vec<&'s [crate::pom::BodyStatementId]>, branches: impl Iterator<Item = BodyExpressionId>) -> bool {
        let yields_node = matches!(self.types[expression.index()], Some(CheckedType::Node(_) | CheckedType::AnyNode));
        yields_node || blocks.iter().any(|statements| self.places(statements, std::iter::empty())) || branches.into_iter().any(|branch| self.places(&[], std::iter::once(branch)))
    }

    /// Whether a loop body, the statements `statements`, places an instance or contributes (row 18).
    fn builds_structure(&self, statements: &[crate::pom::BodyStatementId], roots: impl Iterator<Item = BodyExpressionId>) -> bool {
        let contributes = BodyWalk::new(self.design).nested_statements(statements).iter().any(|statement| matches!(self.design.statement_node(*statement).kind, BodyStatementKind::Contribution { .. }));
        contributes || self.places(statements, roots)
    }

    /// Whether `statements` and `roots` place an instance: a call whose callee the check recorded as a module.
    fn places(&self, statements: &[crate::pom::BodyStatementId], roots: impl Iterator<Item = BodyExpressionId>) -> bool {
        let walk = BodyWalk::new(self.design);
        let mut pending: Vec<BodyExpressionId> = roots.collect();
        pending.extend(walk.nested_statements(statements).into_iter().chain(statements.iter().copied()).flat_map(|statement| walk.statement_own_expressions(statement)));
        let mut visited = std::collections::BTreeSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            if matches!(self.callees.get(&at), Some(Callee::Module(_))) {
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

    /// Adds to `roots` what decides whether the `Option` `expression` is given: a param it is, the condition of an `if` and the
    /// scrutinee and guards of a `match` that choose between its arms, followed through parentheses, blocks, the `let`s it names
    /// and the value inputs it forwards (each caller's argument). `Some(x)` is given whatever `x` is, so `x` decides nothing;
    /// `None`, a `const` and an item decide nothing either. Any other form (a call, a method) is decided by all it reads.
    fn presence_roots(&self, expression: BodyExpressionId, roots: &mut Vec<BodyExpressionId>, seen: &mut BTreeSet<BodyExpressionId>) {
        if !seen.insert(expression) {
            return;
        }
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::Parenthesized(inner) => self.presence_roots(*inner, roots, seen),
            BodyExpressionKind::Block(block) => self.presence_of_block(expression, block, roots, seen),
            BodyExpressionKind::Path(path) => self.presence_of_name(expression, *path, roots, seen),
            BodyExpressionKind::Call { callee, .. } if self.names_some(*callee) => {}
            BodyExpressionKind::If { condition, then, else_: Some(otherwise) } if !matches!(self.design.expression_node(*condition).kind, BodyExpressionKind::Let { .. }) => {
                roots.push(*condition);
                self.presence_of_block(expression, then, roots, seen);
                self.presence_roots(*otherwise, roots, seen);
            }
            BodyExpressionKind::Match { scrutinee, arms } => {
                roots.push(*scrutinee);
                for arm in arms {
                    roots.extend(arm.guard);
                    self.presence_roots(arm.body, roots, seen);
                }
            }
            _ => roots.push(expression),
        }
    }

    /// What decides whether the value of `block`, the block of `expression`, is given: its tail; with no tail, all it reads.
    fn presence_of_block(&self, expression: BodyExpressionId, block: &BlockNode, roots: &mut Vec<BodyExpressionId>, seen: &mut BTreeSet<BodyExpressionId>) {
        let tail = block.statements.last().and_then(|statement| match &self.design.statement_node(*statement).kind {
            BodyStatementKind::Expression { expression, semi: false } => Some(*expression),
            _ => None,
        });
        match tail {
            Some(tail) => self.presence_roots(tail, roots, seen),
            None => roots.push(expression),
        }
    }

    /// What decides whether the `Option` the name `expression` reads is given: a param is itself the choice; a `let` is decided
    /// by its values; a value input by the argument each caller gives it (the caller's params are then structural there).
    fn presence_of_name(&self, expression: BodyExpressionId, path: crate::pom::PathId, roots: &mut Vec<BodyExpressionId>, seen: &mut BTreeSet<BodyExpressionId>) {
        if let Some(input) = self.design.input_it_forwards(expression) {
            for argument in self.given.iter().filter(|entry| entry.input == input).filter_map(|entry| entry.argument) {
                self.presence_roots(argument, roots, seen);
            }
            return;
        }
        let Some(PomResolution::Declaration(declaration)) = self.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return };
        match self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(_) => roots.push(expression),
            DeclarationKind::Binding(_) => {
                let values = self.bindings.value_of(declaration).into_iter().chain(self.bindings.assigned_to(declaration).iter().map(|(value, _)| *value));
                for value in values.collect::<Vec<_>>() {
                    self.presence_roots(value, roots, seen);
                }
            }
            _ => {}
        }
    }

    /// Whether `callee` names `Some`, the constructor of a given `Option`.
    fn names_some(&self, callee: BodyExpressionId) -> bool {
        matches!(&self.design.expression_node(callee).kind, BodyExpressionKind::Path(path) if self.design.path_node(*path).segments.last().is_some_and(|segment| self.design.names_some_constructor(segment.resolution)))
    }
}
