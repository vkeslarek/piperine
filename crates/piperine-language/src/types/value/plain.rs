//! Plain data: the composite values a param or a record field may hold (§8.1.15, §19 rule 11).
//!
//! A value built of numbers, booleans and enums through structs, tuples, arrays and `Option` is
//! plain; a record field may also hold text. A function value, a module, a carrier and an event
//! are never plain, so a host can read and write every leaf of a plain value.

use super::ExpressionTyping;
use crate::pom::DeclarationId;

use crate::types::{CheckedType, GenericBound, GenericValue, Nominal};

/// Which leaves the position of a plain value admits beside the scalars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlainLeaves {
    /// A `str`: what a host reads and writes as text (a record field).
    Text,
    /// A `str`, a template and a type parameter that stands for a value type: what a param holds, all of it fixed at
    /// elaboration (§8.1.15, §8.1.19).
    Param,
}

impl ExpressionTyping<'_, '_> {
    /// Whether `ty` is a struct, a tuple, an array or an `Option` all of whose leaves are plain
    /// scalars (`f64`, `bool`, an integer, an enum) or `str`. Anything else, a bare scalar included, is not a plain composite.
    pub(in crate::types) fn is_plain_composite(&mut self, ty: &CheckedType) -> bool {
        ty.is_composite() && self.is_plain(ty, PlainLeaves::Text)
    }

    /// Whether a param may hold `ty` (§8.1.15): a number, its width over a param or a const parameter included, an enum, or a composite whose leaves a param may hold (a scalar, a `str`,
    /// a template, a type parameter that stands for a value type).
    /// `f64`, `bool` and a module are the caller's.
    pub(in crate::types) fn is_param_type(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 => true,
            CheckedType::GenericInteger { .. } | CheckedType::GenericFloat { .. } => true,
            CheckedType::Enum(_) => true,
            other => other.is_composite() && self.is_plain(other, PlainLeaves::Param),
        }
    }

    /// Whether the generic parameter `parameter` stands for a value type: not a nature (a node's) and not a template
    /// (`C: Fn(Cell)`, phase D), so a `param` of it is an ordinary value (§8.1.15).
    pub(in crate::types) fn is_value_type_parameter(&mut self, parameter: DeclarationId) -> bool {
        !self.generics().bounds_of(parameter).contains(&GenericBound::Nature) && self.generics().callable_of(parameter).is_none()
    }

    /// Whether every leaf of `ty` is a plain scalar or one of `leaves`.
    fn is_plain(&mut self, ty: &CheckedType, leaves: PlainLeaves) -> bool {
        match ty {
            CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::GenericInteger { .. } | CheckedType::OpenInteger(_) | CheckedType::GenericFloat { .. } | CheckedType::Unit => true,
            CheckedType::Enum(nominal) => nominal.arguments.iter().all(|argument| match argument {
                GenericValue::Type(held) => self.is_plain(held, leaves),
                _ => true,
            }),
            CheckedType::Str => true,
            CheckedType::Module(_) => leaves == PlainLeaves::Param,
            CheckedType::Param(parameter) => leaves == PlainLeaves::Param && self.is_value_type_parameter(*parameter),
            CheckedType::Tuple(items) => items.iter().all(|item| self.is_plain(item, leaves)),
            CheckedType::Array(element, _) => self.is_plain(element, leaves),
            CheckedType::Struct(Nominal { declaration: decl, .. }) => match self.generics().instance_layout(*decl, ty) {
                Some(fields) => fields.iter().all(|field| self.is_plain(&field.value_type, leaves)),
                None => false,
            },
            _ => false,
        }
    }
}
