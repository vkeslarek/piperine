//! The doc comments and the default texts a design's source holds, each with the places the elaborated design keeps of the item
//! it is written on: what a host's metadata lists (§21, A.4 rule 2) is read by this. The text is the one the object model holds;
//! statements are left out, since their docs have no effect.

use piperine_ir::IrOrigin;

use super::Elaborator;
use super::origin::Locator;
use crate::elaboration::constants::ConstEval;
use crate::pom::{AttributeInputNode, BodyExpressionKind, CallClass, Declaration, DeclarationId, DeclarationKind, Design, Reflect};
use crate::types::AttributeCatalogue;

/// A declaration with doc comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentedItem {
    /// Where the elaborated design places what the declaration declares: the declaration's own origin and, for a `let`, the
    /// origin of each name it binds and of the instance it places.
    pub origins: Vec<IrOrigin>,
    /// The kind of the declaration: `Module`, `Param`, `Reaction`.
    pub kind: &'static str,
    /// The qualified name of the declaration; one with no name of its own, as a reaction, has that of what holds it.
    pub name: String,
    /// Its doc comments, `#[doc = ".."]` among them, in the order written, each the text after the marker.
    pub docs: Vec<String>,
    /// Whether the standard library declares it.
    pub standard: bool,
}

impl Elaborator<'_> {
    /// Every declaration of the design that has a doc comment, in declaration order.
    pub fn documented_items(&self) -> Vec<DocumentedItem> {
        let locator = Locator::new(self.design);
        let mut items = Vec::new();
        for id in (0..self.design.declaration_count()).map(|index| DeclarationId(index as u32)) {
            let docs = Self::docs_of(self.design, id);
            if docs.is_empty() {
                continue;
            }
            let declaration = Declaration::new(self.design, id);
            items.push(DocumentedItem {
                origins: Self::origins_of(self.design, &locator, id),
                kind: declaration.kind().label(),
                name: declaration.qualified_name(),
                docs,
                standard: declaration.owning_crate().is_std(),
            });
        }
        items
    }

    /// The default of every param that writes one, as the source spells it, with the origin of the param.
    pub fn param_defaults(&self) -> Vec<(IrOrigin, String)> {
        let locator = Locator::new(self.design);
        (0..self.design.declaration_count())
            .map(|index| DeclarationId(index as u32))
            .filter_map(|id| {
                let DeclarationKind::Param(param) = &self.design.declaration_data(id).kind else { return None };
                let text = self.design.expression(param.default?).text();
                Some((locator.declaration(id), text.to_string()))
            })
            .collect()
    }

    /// The doc comments of `id` and the strings of its `#[doc = ".."]`, in source order.
    fn docs_of(design: &Design, id: DeclarationId) -> Vec<String> {
        let meta = &design.declaration_data(id).meta;
        let attributes = Declaration::new(design, id).attributes();
        let written = meta.docs.iter().map(|doc| (doc.span.start, doc.text.clone()));
        let assigned = meta.attributes.iter().zip(attributes).filter_map(|(node, attribute)| {
            let AttributeInputNode::Eq(value) = &node.input else { return None };
            let BodyExpressionKind::Literal(literal) = &design.expression_node(*value).kind else { return None };
            AttributeCatalogue::is_documentation(&attribute.name()).then(|| literal.str_value()).flatten().map(|text| (node.span.start, text))
        });
        let mut docs: Vec<(usize, String)> = written.chain(assigned).collect();
        docs.sort_by_key(|(start, _)| *start);
        docs.into_iter().map(|(_, text)| text).collect()
    }

    /// The origins the elaborated design may hold of the declaration `id`.
    fn origins_of(design: &Design, locator: &Locator<'_>, id: DeclarationId) -> Vec<IrOrigin> {
        let mut origins = vec![locator.declaration(id)];
        if !matches!(design.declaration_data(id).kind, DeclarationKind::Let(_)) {
            return origins;
        }
        for binding in Declaration::new(design, id).children() {
            origins.push(locator.declaration(binding.id()));
            let Some(value) = ConstEval::body_let_value(design, binding.id()) else { continue };
            let node = design.expression_node(design.inside_parentheses(value));
            if matches!(node.kind, BodyExpressionKind::Call { class: CallClass::Instance { .. }, .. }) {
                origins.push(locator.origin(design.declaration_data(node.owner).file, node.span));
            }
        }
        origins
    }
}
