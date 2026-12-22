//! The reads of a † row of T1 that are no site recorded where an expression is typed (Appendix B.2.1, Part III §8.1.2): an
//! optional input of a core module, whose value elaboration consumes (row 4), the
//! condition, the discriminant and the guards of an `if` or a `match` that chooses structure (row 4: a node the choice
//! yields, or an instance it places), and the trip count of a loop whose body places or contributes (row 18). A param read
//! there is structural, so the checker answers `is_structural_param` for them as for every other † row. The kind of a branch a
//! param alone selects among contributions (§11 rule 3) is held by elaboration, which reads the contributions' kinds.

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, Design};
use crate::types::{Callee, CheckedType};

/// The expressions standing at a † row of T1 that the checker finds by their form.
pub(in crate::types) struct StructuralSites<'a, 'd> {
    /// The design the expressions are read in.
    design: &'d Design,
    /// The type the check gave each expression.
    types: &'a [Option<CheckedType>],
    /// The callee the check recorded for each call.
    callees: &'a std::collections::BTreeMap<BodyExpressionId, Callee>,
}

impl<'a, 'd> StructuralSites<'a, 'd> {
    /// A reader over the typed expressions of `design`.
    pub(in crate::types) fn new(design: &'d Design, types: &'a [Option<CheckedType>], callees: &'a std::collections::BTreeMap<BodyExpressionId, Callee>) -> Self {
        StructuralSites { design, types, callees }
    }

    /// Every expression that stands at row 4 or row 18 by its form (an optional input of a core module among them).
    pub(in crate::types) fn roots(&self) -> Vec<BodyExpressionId> {
        let mut roots = Vec::new();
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
                // an optional input of a core module (the `max` of a `delay`): whether it is given shapes the site the body lowers, so
                // elaboration consumes its value and it is a choice of structure (§8.1.2)
                BodyExpressionKind::Call { arguments, .. } if matches!(self.callees.get(&expression), Some(Callee::Core(_))) => {
                    roots.extend(arguments.iter().map(|argument| argument.value).filter(|value| self.types[value.index()].as_ref().is_some_and(|ty| ty.is_optional(self.design))));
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
}
