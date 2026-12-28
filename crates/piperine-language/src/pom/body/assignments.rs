//! What a body expression kind tells of conditions, loops and assignments.

use crate::pom::ids::BodyExpressionId;
use crate::pom::BodyExpressionKind;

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
