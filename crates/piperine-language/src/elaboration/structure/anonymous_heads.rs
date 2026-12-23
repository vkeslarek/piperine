//! The name at the head of a placement (§21 rule 3): what an anonymous instance is named after.

use crate::pom::{BodyExpressionId, BodyExpressionKind, CallClass, DeclarationId, Design, PathId};

/// The head of a placement.
#[derive(Debug, Clone, Copy)]
pub(super) enum PlacementHead {
    /// A path: a module, an alias or a name that holds a template (`Cell(x)`, `Cell { k: 1.0 }(x)`).
    Path(PathId),
    /// An expression that gives a template, with the one module its leaves are templates of (`mk()(x)`, `(if K { a } else { b })(x)`).
    Computed(Option<DeclarationId>),
}

impl PlacementHead {
    /// The head of the placement `call`, parentheses aside.
    pub(super) fn of(design: &Design, call: BodyExpressionId) -> PlacementHead {
        let BodyExpressionKind::Call { callee, class, .. } = &design.expression_node(call).kind else { return PlacementHead::Computed(None) };
        let mut head = *callee;
        while let BodyExpressionKind::Parenthesized(inner) = &design.expression_node(head).kind {
            head = *inner;
        }
        match (&design.expression_node(head).kind, class) {
            (BodyExpressionKind::Path(path) | BodyExpressionKind::Struct { path, .. }, _) => PlacementHead::Path(*path),
            (_, CallClass::Instance { module, .. }) => PlacementHead::Computed(*module),
            _ => PlacementHead::Computed(None),
        }
    }

    /// The name of the head: the last segment of its path, or the module a computed head resolves to.
    pub(super) fn name(self, design: &Design) -> String {
        let name = match self {
            PlacementHead::Path(path) => design.path_node(path).segments.last().map(|segment| &segment.name),
            PlacementHead::Computed(module) => module.and_then(|module| design.declaration_data(module).name.as_ref()),
        };
        name.map_or_else(String::new, |name| name.text.to_string())
    }
}
