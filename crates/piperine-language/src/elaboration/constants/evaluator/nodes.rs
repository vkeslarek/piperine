//! Nodes in a fold (§3.1.5, §3.2.8): a run holds no node, so what names one, and whether an optional one is given, is known at
//! elaboration alone. Where the caller asks for it (`Bindings::naming_nodes`), a name of a node is the constant
//! [`CompositeKind::Node`] that holds the expression naming it, and a value with a node in a part (`H?`, a tuple of them) folds by the
//! rules any value folds by: its patterns, the methods of `Option`, `?`, the functions called with it.

use piperine_ir::{AggregateId, TypeConstant};

use super::composite::{CompositeKind, ConstTree};
use super::{Bindings, ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, PomResolution, BodyExpressionKind};
use crate::types::CheckedType;

impl ConstTree {
    /// The node `expression` names.
    pub(in crate::elaboration) fn node(expression: BodyExpressionId) -> ConstTree {
        ConstTree::Composite { kind: CompositeKind::Node(expression), parts: Vec::new() }
    }

    /// The expression that names the node this is; `None` for any other value.
    pub(in crate::elaboration) fn as_node(&self) -> Option<BodyExpressionId> {
        match self {
            ConstTree::Composite { kind: CompositeKind::Node(expression), .. } => Some(*expression),
            _ => None,
        }
    }

    /// What a value of the library's enum `Option` holds: the payload of `Some`, or nothing. `None` for a value of another form.
    pub(in crate::elaboration) fn as_optional(&self) -> Option<Option<&ConstTree>> {
        match self {
            ConstTree::Composite { kind, parts } if *kind == CompositeKind::optional(true) => Some(parts.first()),
            ConstTree::Composite { kind, .. } if *kind == CompositeKind::optional(false) => Some(None),
            _ => None,
        }
    }
}

impl Bindings {
    /// The handle a value with a node in a part is bound under: it is no entry of the IR's arena, which holds no node, and every read
    /// takes the value from its tree.
    const NODE_VALUE: TypeConstant = TypeConstant::Aggregate(AggregateId(u32::MAX));

    /// Binds `name` to `tree`, a value with a node in a part.
    pub(in crate::elaboration) fn bind_nodes(&mut self, name: DeclarationId, tree: ConstTree) {
        self.bind_composite(name, Self::NODE_VALUE, tree);
    }

    /// Whether `name` is bound to a value with a node in a part.
    pub(in crate::elaboration) fn holds_nodes(&self, name: DeclarationId) -> bool {
        self.get(name) == Some(Self::NODE_VALUE)
    }
}

impl ConstEval<'_, '_> {
    /// The node `expr` names, where the evaluation names nodes and no name in `expr` is a local of it: a local names nothing
    /// outside the evaluation. `None` for any other expression.
    pub(super) fn named_node(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant> {
        if !bindings.names_nodes() || !matches!(self.typed(expr), Some(CheckedType::Node(_) | CheckedType::AnyNode)) {
            return None;
        }
        let mut below = Vec::new();
        BodyWalk::new(self.design).descendants_depth_first(expr, &mut below);
        let reads_a_local = below.into_iter().any(|at| match &self.design.expression_node(at).kind {
            BodyExpressionKind::Path(path) => self.design.path_node(*path).segments.last().is_some_and(|segment| matches!(segment.resolution, PomResolution::Declaration(name) if self.locals.contains_key(&name))),
            _ => false,
        });
        (!reads_a_local).then(|| self.make(CompositeKind::Node(expr), Vec::new()))
    }

    /// The value of `expr` over `bindings`, the nodes in it named, with the locals its own.
    pub(in crate::elaboration) fn value_with_nodes(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<ConstTree, ConstFault> {
        let outer = std::mem::take(&mut self.locals);
        let value = self.tree(expr, bindings);
        self.locals = outer;
        self.leaving = None;
        value
    }
}
