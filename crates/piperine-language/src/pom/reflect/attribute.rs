//! The handle over an attribute of a declaration.

use super::{Declaration, ReflectedExpression, ReflectedPath, Reflect};
use crate::msl::Span;
use crate::pom::body::Literal;
use crate::pom::meta::{AttributeArgumentNode, AttributeInputNode, AttributeNode};

/// An attribute: `#[path]`, `#[path(args)]` or `#[path = expr]`.
#[derive(Clone, Copy)]
pub struct ReflectedAttribute<'d> {
    owner: Declaration<'d>,
    node: &'d AttributeNode,
}

impl<'d> ReflectedAttribute<'d> {
    /// The attribute `node` written on `owner`.
    pub(super) fn new(owner: Declaration<'d>, node: &'d AttributeNode) -> Self {
        ReflectedAttribute { owner, node }
    }

    /// Returns the stored attribute node behind this handle.
    pub fn node(self) -> &'d AttributeNode {
        self.node
    }

    /// The path as written, segments joined by `::`.
    pub fn name(self) -> String {
        let path = self.path();
        path.segments().iter().map(|s| s.name.text.as_str()).collect::<Vec<_>>().join("::")
    }

    /// The attribute's path node; its resolution stays `Unresolved`.
    pub fn path(self) -> ReflectedPath<'d> {
        self.owner.design().path(self.node.path)
    }

    /// Returns the attribute's byte range in its owner's file.
    pub fn span(self) -> Span {
        self.node.span
    }

    /// The authored text, `#[...]` included.
    pub fn text(self) -> &'d str {
        self.owner.file().text().get(self.node.span.range()).unwrap_or("")
    }

    /// Returns the authored input following the attribute path.
    pub fn input(self) -> &'d AttributeInputNode {
        &self.node.input
    }

    /// The `= expr` value of `#[path = expr]`.
    pub fn value(self) -> Option<ReflectedExpression<'d>> {
        match &self.node.input {
            AttributeInputNode::Eq(e) => Some(self.owner.design().expression(*e)),
            AttributeInputNode::None | AttributeInputNode::List(_) => None,
        }
    }

    /// The literal arguments written without a name, in order.
    pub fn positional(self) -> Vec<&'d Literal> {
        match &self.node.input {
            AttributeInputNode::List(args) => args
                .iter()
                .filter_map(|a| match a {
                    AttributeArgumentNode::Literal(l) => Some(l),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The path arguments, as in `#[derive(Repr, Clone)]`, in order.
    pub fn paths(self) -> Vec<ReflectedPath<'d>> {
        match &self.node.input {
            AttributeInputNode::List(args) => args
                .iter()
                .filter_map(|a| match a {
                    AttributeArgumentNode::Path(p) => Some(self.owner.design().path(*p)),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The value of the argument `name = lit`.
    pub fn named(self, name: &str) -> Option<&'d Literal> {
        match &self.node.input {
            AttributeInputNode::List(args) => args.iter().find_map(|a| match a {
                AttributeArgumentNode::NameValue(n, l) if n.text == name => Some(l),
                _ => None,
            }),
            _ => None,
        }
    }
}

impl std::fmt::Debug for ReflectedAttribute<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Attr({})", self.name())
    }
}
