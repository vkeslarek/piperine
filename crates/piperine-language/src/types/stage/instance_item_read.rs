//! A read `inst.name` of a value the placement of `inst` fixes (Part III §8.2.8): a param of the instance, or a `let` of its module,
//! at any depth (`p.mid.n`, `cells[1].n`). It reads that item alone, and nothing else the placement gives.

use crate::elaboration::ConstEval;
use crate::pom::{BindingOrigin, BodyExpressionId, BodyExpressionKind, CallClass, DeclarationId, DeclarationKind, Design};
use crate::types::Types;

/// What one read of an item of an instance names.
pub(super) struct InstanceItemRead {
    /// The param or the `let` read; `None` for an item of a module only elaboration knows (one placed through a template, §8.4.8).
    pub(super) item: Option<DeclarationId>,
    /// The indexes that name the instances of a generation.
    pub(super) indexes: Vec<BodyExpressionId>,
}

impl InstanceItemRead {
    /// The read `expression` of `design` is, when it is one.
    pub(super) fn of(design: &Design, types: &Types<'_>, expression: BodyExpressionId) -> Option<InstanceItemRead> {
        let BodyExpressionKind::Field { expression: receiver, resolution, .. } = &design.expression_node(expression).kind else { return None };
        let item = resolution.declaration();
        if item.is_some_and(|item| !Self::is_fixed_by_a_placement(design, types, item)) || design.analog_component_of(*receiver).is_some() {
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
                    resolution.declaration()
                }
                BodyExpressionKind::Path(path) => {
                    let base = design.path_resolution(*path).declaration()?;
                    through_a_template |= Self::placed_module(design, types, base)?.is_none();
                    return (item.is_some() || through_a_template).then_some(InstanceItemRead { item, indexes });
                }
                _ => return None,
            };
            // an instance between the reader and the one that has the item
            through_a_template |= match named {
                Some(instance) => Self::placed_module(design, types, instance)?.is_none(),
                None => true,
            };
        }
    }

    /// Whether `item` is a param or a `let` of a module body that holds a value.
    fn is_fixed_by_a_placement(design: &Design, types: &Types<'_>, item: DeclarationId) -> bool {
        match &design.declaration_data(item).kind {
            DeclarationKind::Param(_) => true,
            DeclarationKind::Binding(binding) => binding.origin == BindingOrigin::BodyLet && design.analog_let_block(item).is_none() && Self::placed_module(design, types, item).is_none(),
            _ => false,
        }
    }

    /// The module the placement the `let` `binding` is places, `Some(None)` for one placed through a template, or by the type of
    /// its head alone, whose items the POM links to nothing; `None` for a `let` that names no instance.
    fn placed_module(design: &Design, types: &Types<'_>, binding: DeclarationId) -> Option<Option<DeclarationId>> {
        let value = design.inside_parentheses(ConstEval::body_let_value(design, binding)?);
        match types.call_class(value) {
            CallClass::Instance { module, .. } => Some(module.filter(|_| !types.is_typed_placement(value))),
            _ => None,
        }
    }
}
