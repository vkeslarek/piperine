//! What an assigned local holds is decided by: the values assigned to it and the conditions around each assignment. The checker
//! asks it of a choice of hardware and of the structural params, the elaborator of what it folds.

use super::ids::{BodyExpressionId, DeclarationId};
use super::{BodyExpressionKind, BodyWalk, DeclarationKind, Design};
use crate::msl::Span;

impl BodyExpressionKind {
    /// The conditions the expression decides by: an `if`'s, a `match`'s scrutinee and guards, a `while`'s, a `for`'s range.
    pub(crate) fn conditions(&self) -> Vec<BodyExpressionId> {
        match self {
            BodyExpressionKind::If { condition, .. } | BodyExpressionKind::While { condition, .. } => vec![*condition],
            BodyExpressionKind::For { iter, .. } => vec![*iter],
            BodyExpressionKind::Match { scrutinee, arms } => std::iter::once(*scrutinee).chain(arms.iter().filter_map(|arm| arm.guard)).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the expression is a loop or an assignment: code that holds one runs in order, over places whose values change.
    pub(crate) fn is_loop_or_assignment(&self) -> bool {
        matches!(self, BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Assign { .. })
    }
}

impl Design {
    /// The bindings `expression` names, anywhere in it.
    pub(crate) fn bindings_read_in(&self, expression: BodyExpressionId) -> Vec<DeclarationId> {
        let node = self.expression_node(expression);
        match &node.kind {
            BodyExpressionKind::Path(path) => self.path_node(*path).segments.last().and_then(|segment| segment.resolution.declaration()).filter(|named| matches!(self.declaration_data(*named).kind, DeclarationKind::Binding(_))).into_iter().collect(),
            kind => BodyWalk::new(self).expression_children(kind).into_iter().flat_map(|child| self.bindings_read_in(child)).collect(),
        }
    }

    /// What the assignments of `local` read: each value assigned, and each condition around an assignment
    /// ([`Self::conditions_around_assignment`]).
    pub(crate) fn assignment_reads(&self, local: DeclarationId) -> Vec<BodyExpressionId> {
        let mut reads = Vec::new();
        for assignment in (0..self.expression_count() as u32).map(BodyExpressionId) {
            if let BodyExpressionKind::Assign { left, right, .. } = &self.expression_node(assignment).kind
                && self.bindings_read_in(*left).contains(&local)
            {
                reads.push(*right);
                reads.extend(self.conditions_around_assignment(local, assignment));
            }
        }
        reads
    }

    /// The conditions around `assignment`, one of `local`, that do not hold the declaration of `local`: of an `if`, of a `match`, of a loop,
    /// and every condition inside a loop around it, which may end the loop early.
    pub(crate) fn conditions_around_assignment(&self, local: DeclarationId, assignment: BodyExpressionId) -> Vec<BodyExpressionId> {
        let (at, declared) = (self.expression_node(assignment), self.declaration_data(local).span);
        let within = |outer: Span, inner: Span| outer.start <= inner.start && inner.end <= outer.end;
        let owned = || (0..self.expression_count() as u32).map(BodyExpressionId).map(|expression| self.expression_node(expression)).filter(|node| node.owner == at.owner);
        let mut conditions = Vec::new();
        for around in owned().filter(|node| within(node.span, at.span) && !within(node.span, declared)) {
            match &around.kind {
                BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::For { .. } => conditions.extend(owned().filter(|node| within(around.span, node.span)).flat_map(|node| node.kind.conditions())),
                kind => conditions.extend(kind.conditions()),
            }
        }
        conditions
    }
}
