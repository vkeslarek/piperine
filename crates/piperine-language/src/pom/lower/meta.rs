//! Doc comments and attributes: one helper for every construct that carries
//! them. Attribute paths and arguments are lowered like any path or
//! expression and are never resolved, except the names in `#[derive(..)]`, which `resolve` looks up as traits (E0161).

use super::Lowerer;
use crate::msl::ast;
use crate::pom::ids::FileId;
use crate::pom::meta::{AttributeArgumentNode, AttributeInputNode, AttributeNode, PomDoc, PomMetadata};

impl Lowerer<'_> {
    /// A doc comment, as an inner (`//!`) or outer one of `file`.
    pub(super) fn doc(d: &ast::SyntaxDoc, inner: bool, file: FileId) -> PomDoc {
        PomDoc { text: d.text.clone(), block: d.block, inner, file, span: d.span.0 }
    }

    /// The docs and attributes of one construct; nodes inside an attribute
    /// are owned by the current owner.
    pub(crate) fn meta(&mut self, meta: &ast::SyntaxMetadata) -> PomMetadata {
        let attrs = meta
            .attributes
            .iter()
            .map(|a| {
                let path = self.path(&a.path);
                let input = match &a.input {
                    ast::AttributeInput::None => AttributeInputNode::None,
                    ast::AttributeInput::Eq(e) => AttributeInputNode::Eq(self.expression(e)),
                    ast::AttributeInput::List(args) => AttributeInputNode::List(
                        args.iter()
                            .map(|arg| match arg {
                                ast::AttributeArgument::Path(p) => AttributeArgumentNode::Path(self.path(p)),
                                ast::AttributeArgument::Literal(l) => AttributeArgumentNode::Literal(l.clone()),
                                ast::AttributeArgument::NameValue(n, l) => AttributeArgumentNode::NameValue(Self::name(n), l.clone()),
                            })
                            .collect(),
                    ),
                };
                AttributeNode { path, input, span: a.span.0 }
            })
            .collect();
        PomMetadata { docs: meta.docs.iter().map(|d| Self::doc(d, false, self.file)).collect(), attributes: attrs }
    }
}
