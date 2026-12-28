//! Whether an expression names nodes a local holds (`analog/optional_nodes.rs`).

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::ValueLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, PomResolution};

impl ValueLowering<'_, '_, '_> {
    /// Whether `expr` is a name bound to a value with a node in a part.
    pub(in crate::elaboration) fn names_held_nodes(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return false };
        matches!(self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(name)) if scope.values.unrolled.holds_nodes(name))
    }
}
