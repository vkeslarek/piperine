//! Plain data: the composite values a param or a record field may hold (§8.1.15, §19 rule 11).
//!
//! A value built of numbers, booleans and enums through structs, tuples, arrays and `Option` is
//! plain; a record field may also hold text. A function value, a module, a carrier and an event
//! are never plain, so a host can read and write every leaf of a plain value.

use super::ExpressionTyping;
use crate::pom::DeclarationId;

use crate::types::{CheckedType, GenericBound, GenericValue, Nominal};

impl ExpressionTyping<'_, '_> {
    /// Whether `ty` is a struct, a tuple, an array or an `Option` all of whose leaves are plain
    /// scalars (`f64`, `bool`, an integer, an enum), or `str` when `text` is allowed. Anything
    /// else, a bare scalar included, is not a plain composite.
    pub(in crate::types) fn is_plain_composite(&mut self, ty: &CheckedType, text: bool) -> bool {
        ty.is_composite() && self.is_plain(ty, text)
    }

    /// Whether a param may hold `ty` (§8.1.15): an integer, a unit enum (an enum with a payload is refused by name) or an `Option` of plain data, or a plain composite.
    /// `f64`, `bool` and a module are the caller's.
    pub(in crate::types) fn is_param_type(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 => true,
            CheckedType::Enum(_) => true,
            other => self.is_plain_composite(other, false),
        }
    }

    /// Whether the generic parameter `parameter` stands for a value type: not a nature (a node's) and not a template
    /// (`C: Fn(Cell)`, phase D), so a `param` of it is an ordinary value (§8.1.15).
    pub(in crate::types) fn is_value_type_parameter(&mut self, parameter: DeclarationId) -> bool {
        !self.generics().bounds_of(parameter).contains(&GenericBound::Nature) && self.generics().callable_of(parameter).is_none()
    }

    /// Whether every leaf of `ty` is a plain scalar, or `str` when `text` is allowed.
    fn is_plain(&mut self, ty: &CheckedType, text: bool) -> bool {
        match ty {
            CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::GenericInteger { .. } | CheckedType::OpenInteger(_) | CheckedType::GenericFloat { .. } | CheckedType::Unit => true,
            CheckedType::Enum(nominal) => nominal.arguments.iter().all(|argument| match argument {
                GenericValue::Type(held) => self.is_plain(held, text),
                _ => true,
            }),
            CheckedType::Str => text,
            CheckedType::Tuple(items) => items.iter().all(|item| self.is_plain(item, text)),
            CheckedType::Array(element, _) => self.is_plain(element, text),
            CheckedType::Struct(Nominal { declaration: decl, .. }) => match self.fields_of(*decl) {
                Some(fields) => fields.iter().all(|field| self.is_plain(&field.value_type, text)),
                None => false,
            },
            _ => false,
        }
    }
}
