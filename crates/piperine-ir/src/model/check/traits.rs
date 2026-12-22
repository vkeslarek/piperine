//! Which Appendix H.8 traits a value type implements: the built-in types by rule 7, a struct or an
//! enum by what it derives. `Ir::check` asks it where an aggregate is compared (§1.3.10), where
//! `Default` builds one, and where a derive demands each field to implement the same trait (rule 6).

use super::TypeCheck;
use crate::model::{Derives, ModelTypeKind, ValueType};

/// One of the traits of H.8 a model may derive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CheckTrait {
    /// `Clone`: a value is copied.
    Clone,
    /// `Copy`: a value is copied implicitly.
    Copy,
    /// `PartialEq`: `==` and `!=`.
    PartialEq,
    /// `Eq`: equality that holds for every value (no NaN).
    Eq,
    /// `PartialOrd`: `<`, `<=`, `>` and `>=`.
    PartialOrd,
    /// `Ord`: an order that holds for every value.
    Ord,
    /// `Default`: a value `T::default()`.
    Default,
    /// `Debug`: accepted, with no run-time effect.
    Debug,
    /// `Hash`: accepted, with no run-time effect.
    Hash,
}

impl CheckTrait {
    /// Every trait, in the order H.8 lists them.
    pub(super) const ALL: [CheckTrait; 9] = [CheckTrait::Clone, CheckTrait::Copy, CheckTrait::PartialEq, CheckTrait::Eq, CheckTrait::PartialOrd, CheckTrait::Ord, CheckTrait::Default, CheckTrait::Debug, CheckTrait::Hash];

    /// The name as `#[derive(..)]` writes it.
    pub(super) fn name(self) -> &'static str {
        match self {
            CheckTrait::Clone => "Clone",
            CheckTrait::Copy => "Copy",
            CheckTrait::PartialEq => "PartialEq",
            CheckTrait::Eq => "Eq",
            CheckTrait::PartialOrd => "PartialOrd",
            CheckTrait::Ord => "Ord",
            CheckTrait::Default => "Default",
            CheckTrait::Debug => "Debug",
            CheckTrait::Hash => "Hash",
        }
    }

    /// Whether `derives` states this trait.
    pub(super) fn derived(self, derives: &Derives) -> bool {
        match self {
            CheckTrait::Clone => derives.clone,
            CheckTrait::Copy => derives.copy,
            CheckTrait::PartialEq => derives.partial_eq,
            CheckTrait::Eq => derives.eq,
            CheckTrait::PartialOrd => derives.partial_ord,
            CheckTrait::Ord => derives.ord,
            CheckTrait::Default => derives.default,
            CheckTrait::Debug => derives.debug,
            CheckTrait::Hash => derives.hash,
        }
    }
}

impl TypeCheck<'_> {
    /// Whether a value of `value_type` implements `which` (H.8 rule 7 for the built-in types, the derives
    /// for a struct or an enum). A type that reaches itself is reported elsewhere and counts as
    /// implementing it here, so the walk ends.
    pub(super) fn implements(&self, value_type: &ValueType, which: CheckTrait) -> bool {
        self.implements_visiting(value_type, which, &mut Vec::new())
    }

    /// Whether `value_type` implements `which`; `visiting` holds the arena types being walked, so a type that
    /// contains itself ends the walk.
    fn implements_visiting(&self, value_type: &ValueType, which: CheckTrait, visiting: &mut Vec<usize>) -> bool {
        match value_type {
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) => true,
            // A float has no `Eq`, `Ord` or `Hash`: NaN is not equal to itself (H.8 resolution).
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 => !matches!(which, CheckTrait::Eq | CheckTrait::Ord | CheckTrait::Hash),
            ValueType::Fn(..) => matches!(which, CheckTrait::Clone | CheckTrait::Copy | CheckTrait::Debug),
            ValueType::Tuple(parts) => parts.iter().all(|part| self.implements_visiting(part, which, visiting)),
            ValueType::Array(element, _) | ValueType::Option(element) => self.implements_visiting(element, which, visiting),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                let Some(data) = self.reader.ir.types.get(id.index()) else { return false };
                if visiting.contains(&id.index()) {
                    return true;
                }
                visiting.push(id.index());
                let fields_do = match &data.kind {
                    ModelTypeKind::Struct { fields, .. } => fields.iter().all(|(_, field)| self.implements_visiting(field, which, visiting)),
                    ModelTypeKind::Enum { variants, .. } => variants.iter().all(|v| v.fields.iter().all(|(_, field)| self.implements_visiting(field, which, visiting))),
                };
                visiting.pop();
                which.derived(&data.derives) && fields_do
            }
        }
    }
}
