//! A read `inst.name` of a value the placement of `inst` fixes (Part III §8.2.8): a param of the instance, or a `let` of its module,
//! at any depth (`p.mid.n`, `cells[1].n`). It reads that item alone, and nothing else the placement gives.

use crate::elaboration::ConstEval;
use crate::pom::{BindingOrigin, BodyExpressionId, BodyExpressionKind, CallClass, DeclarationId, DeclarationKind, Design, PomResolution};

/// What one read of an item of an instance names.
pub(super) struct InstanceItemRead {
    /// The param or the `let` read; `None` for an item of a module only elaboration knows (one placed through a template, §8.4.8).
    pub(super) item: Option<DeclarationId>,
    /// The indexes that name the instances of a generation.
    pub(super) indexes: Vec<BodyExpressionId>,
}

impl InstanceItemRead {
    /// The read `expression` of `design` is, when it is one.
    pub(super) fn of(design: &Design, expression: BodyExpressionId) -> Option<InstanceItemRead> {
        let BodyExpressionKind::Field { expression: receiver, resolution, .. } = &design.expression_node(expression).kind else { return None };
        let item = Self::named(*resolution);
        if item.is_some_and(|item| !Self::is_fixed_by_a_placement(design, item)) || design.analog_component_of(*receiver).is_some() {
            return None;
        }
        let mut indexes = Vec::new();
        let mut through_a_template = false;
        let mut at = *receiver;
        loop {
            let named = match &design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => {
                    at = *inner;
                    continue;
                }
                BodyExpressionKind::Index { expression, index } => {
                    indexes.push(*index);
                    at = *expression;
                    continue;
                }
                BodyExpressionKind::Field { expression, resolution, .. } => {
                    at = *expression;
                    Self::named(*resolution)
                }
                BodyExpressionKind::Path(path) => {
                    let base = Self::named(design.path_node(*path).segments.last()?.resolution)?;
                    through_a_template |= Self::placed_module(design, base)?.is_none();
                    return (item.is_some() || through_a_template).then_some(InstanceItemRead { item, indexes });
                }
                _ => return None,
            };
            // an instance between the reader and the one that has the item
            through_a_template |= match named {
                Some(instance) => Self::placed_module(design, instance)?.is_none(),
                None => true,
            };
        }
    }

    /// The declaration `resolution` is.
    fn named(resolution: PomResolution) -> Option<DeclarationId> {
        match resolution {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        }
    }

    /// Whether `item` is a param or a `let` of a module body that holds a value.
    fn is_fixed_by_a_placement(design: &Design, item: DeclarationId) -> bool {
        match &design.declaration_data(item).kind {
            DeclarationKind::Param(_) => true,
            DeclarationKind::Binding(binding) => binding.origin == BindingOrigin::BodyLet && design.analog_let_block(item).is_none() && Self::placed_module(design, item).is_none(),
            _ => false,
        }
    }

    /// The module the placement the `let` `binding` is places, `Some(None)` for one placed through a template; `None` for a `let` that
    /// names no instance.
    fn placed_module(design: &Design, binding: DeclarationId) -> Option<Option<DeclarationId>> {
        let mut value = ConstEval::body_let_value(design, binding)?;
        while let BodyExpressionKind::Parenthesized(inner) = &design.expression_node(value).kind {
            value = *inner;
        }
        match &design.expression_node(value).kind {
            BodyExpressionKind::Call { class: CallClass::Instance { module, .. }, .. } => Some(*module),
            _ => None,
        }
    }
}
