//! Whether a type is or holds an optional node (`analog/optional_nodes.rs`).

use crate::elaboration::elaborator::Elaboration;
use crate::types::{CheckedType, GenericValue};

impl Elaboration<'_, '_> {
    /// Whether `ty` is the type of a node, or of a reference to a carrier, that may be left out.
    pub(in crate::elaboration) fn is_optional_node(&self, ty: Option<&CheckedType>) -> bool {
        ty.and_then(|ty| ty.optional_payload(self.state.design)).is_some_and(|payload| matches!(payload, CheckedType::Carrier { .. } | CheckedType::Node(_) | CheckedType::AnyNode))
    }

    /// Whether a value of type `ty` is an enum that holds a node (`Electrical?`, a `Result` of one), or has one in a part.
    pub(in crate::elaboration) fn holds_optional_node(&self, ty: Option<&CheckedType>) -> bool {
        match ty {
            Some(CheckedType::Tuple(parts)) => parts.iter().any(|part| self.holds_optional_node(Some(part))),
            Some(CheckedType::Array(element, _)) => self.holds_optional_node(Some(element)),
            Some(CheckedType::Struct(nominal)) => nominal.arguments.iter().any(|argument| matches!(argument, GenericValue::Type(held) if self.holds_optional_node(Some(held)))),
            Some(CheckedType::Enum(nominal)) => self.is_optional_node(ty) || nominal.arguments.iter().any(|argument| matches!(argument, GenericValue::Type(held) if matches!(held, CheckedType::Node(_) | CheckedType::AnyNode) || self.holds_optional_node(Some(held)))),
            _ => false,
        }
    }
}
