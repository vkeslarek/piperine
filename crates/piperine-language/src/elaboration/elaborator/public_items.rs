//! Where the `pub` items of a design are written: what a host's metadata lists (§21) is read by this from the elaborated design,
//! whose nodes, carriers, `let`s and instances keep the origin of the item each came from.

use piperine_ir::IrOrigin;

use super::Elaborator;
use super::origin::Locator;
use crate::elaboration::constants::ConstEval;
use crate::pom::{BodyExpressionKind, CallClass, DeclarationId, DeclarationKind, Design};

impl Elaborator<'_> {
    /// The origin of every `pub` signal (the fields of a bundle signal are at the signal) and `pub` `let` name of the design, and of
    /// the placement a `pub` `let` is.
    pub fn public_items(&self) -> Vec<IrOrigin> {
        let locator = Locator::new(self.design);
        let mut origins = Vec::new();
        for item in (0..self.design.declaration_count()).map(|index| DeclarationId(index as u32)) {
            if !Self::is_public_item(self.design, item) {
                continue;
            }
            origins.push(locator.declaration(item));
            let Some(value) = ConstEval::body_let_value(self.design, item) else { continue };
            let mut placed = value;
            while let BodyExpressionKind::Parenthesized(inner) = &self.design.expression_node(placed).kind {
                placed = *inner;
            }
            let node = self.design.expression_node(placed);
            if matches!(node.kind, BodyExpressionKind::Call { class: CallClass::Instance { .. }, .. }) {
                origins.push(locator.origin(self.design.declaration_data(node.owner).file, node.span));
            }
        }
        origins
    }

    /// Whether `item` is a signal written `pub`, or a name a `pub` `let` binds.
    fn is_public_item(design: &Design, item: DeclarationId) -> bool {
        let data = design.declaration_data(item);
        match &data.kind {
            DeclarationKind::Signal(_) => data.public,
            DeclarationKind::Binding(_) => data.parent.is_some_and(|parent| matches!(design.declaration_data(parent).kind, DeclarationKind::Let(_)) && design.declaration_data(parent).public),
            _ => false,
        }
    }
}
