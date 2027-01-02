//! A constant tree that is a node (`constants/evaluator/nodes.rs`).

use crate::elaboration::constants::evaluator::composite::{CompositeKind, ConstTree};
use crate::pom::BodyExpressionId;

impl ConstTree {
    /// The node `expression` names.
    pub(in crate::elaboration) fn node(expression: BodyExpressionId) -> ConstTree {
        ConstTree::Composite { kind: CompositeKind::Node(expression), parts: Vec::new() }
    }

    /// The expression that names the node this is; `None` for any other value, and for a node read of a bundle a function names, which
    /// no expression names outside it.
    pub(in crate::elaboration) fn as_node(&self) -> Option<BodyExpressionId> {
        match self {
            ConstTree::Composite { kind: CompositeKind::Node(expression), parts } if parts.is_empty() => Some(*expression),
            _ => None,
        }
    }

    /// What a value of the library's enum `Option` holds: the payload of `Some`, or nothing. `None` for a value of another form.
    pub(in crate::elaboration) fn as_optional(&self) -> Option<Option<&ConstTree>> {
        match self {
            ConstTree::Composite { kind: CompositeKind::Variant(_), parts } => Some(parts.first()),
            _ => None,
        }
    }
}
