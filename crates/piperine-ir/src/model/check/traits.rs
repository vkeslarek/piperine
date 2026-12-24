//! Which Appendix H.8 traits a value type implements: the built-in types by rule 7, a struct or an
//! enum by what it derives. `Ir::check` asks it where an aggregate is compared (§1.3.10), where
//! `Default` builds one, and where a derive demands each field to implement the same trait (rule 6).

use super::TypeCheck;
use crate::model::{Derives, ReprForm, TypeData, ValueType};

/// One of the traits of H.8 a model may derive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckTrait {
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
    pub(crate) const ALL: [CheckTrait; 9] = [CheckTrait::Clone, CheckTrait::Copy, CheckTrait::PartialEq, CheckTrait::Eq, CheckTrait::PartialOrd, CheckTrait::Ord, CheckTrait::Default, CheckTrait::Debug, CheckTrait::Hash];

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

    /// The traits a derive of this one requires beside it (H.8): `Copy` needs `Clone`, `Eq` and `PartialOrd` need `PartialEq`,
    /// `Ord` needs `Eq` and `PartialOrd`.
    pub(crate) fn requires(self) -> &'static [CheckTrait] {
        match self {
            CheckTrait::Copy => &[CheckTrait::Clone],
            CheckTrait::Eq | CheckTrait::PartialOrd => &[CheckTrait::PartialEq],
            CheckTrait::Ord => &[CheckTrait::Eq, CheckTrait::PartialOrd],
            CheckTrait::Clone | CheckTrait::PartialEq | CheckTrait::Default | CheckTrait::Debug | CheckTrait::Hash => &[],
        }
    }

    /// Takes this trait out of `derives`.
    pub(crate) fn clear(self, derives: &mut Derives) {
        let flag = match self {
            CheckTrait::Clone => &mut derives.clone,
            CheckTrait::Copy => &mut derives.copy,
            CheckTrait::PartialEq => &mut derives.partial_eq,
            CheckTrait::Eq => &mut derives.eq,
            CheckTrait::PartialOrd => &mut derives.partial_ord,
            CheckTrait::Ord => &mut derives.ord,
            CheckTrait::Default => &mut derives.default,
            CheckTrait::Debug => &mut derives.debug,
            CheckTrait::Hash => &mut derives.hash,
        };
        *flag = false;
    }

    /// Whether `derives` states this trait.
    pub(crate) fn derived(self, derives: &Derives) -> bool {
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
        TraitReach::new(&self.reader.ir.types).implements(value_type, which)
    }
}

/// What the types of an arena implement: H.8 rule 7 for the built-in types, the derives for a struct or an enum.
pub(crate) struct TraitReach<'t> {
    /// The type arena.
    types: &'t [TypeData],
}

impl<'t> TraitReach<'t> {
    /// The rule over the arena `types`.
    pub(crate) fn new(types: &'t [TypeData]) -> Self {
        TraitReach { types }
    }

    /// Whether a value of `value_type` implements `which`. A type that reaches itself counts as implementing it, so the walk
    /// ends.
    pub(crate) fn implements(&self, value_type: &ValueType, which: CheckTrait) -> bool {
        self.implements_visiting(value_type, which, &mut Vec::new())
    }

    /// Whether every field of `data` implements `which` on its own (H.8 rule 6).
    pub(crate) fn fields_implement(&self, data: &TypeData, which: CheckTrait) -> bool {
        data.kind.field_types().iter().all(|value_type| self.implements(value_type, which))
    }

    /// The first derive of an instance of a generic struct or enum that does not hold at its arguments, as `(arena index,
    /// trait)`: a field lacks the trait, or the derive lacks one the trait requires (H.8). A derive of a generic item states
    /// the trait where its parts have it (H.8 rule 6), so the instance `Option<f64>` of `#[derive(Eq)] enum Option<T>` has no
    /// `Eq`.
    pub(crate) fn failing_instance_derive(&self) -> Option<(usize, CheckTrait)> {
        self.types.iter().enumerate().filter(|(_, data)| data.instance.is_some()).find_map(|(index, data)| {
            CheckTrait::ALL.into_iter().find(|which| which.derived(&data.derives) && (!self.fields_implement(data, *which) || which.requires().iter().any(|required| !required.derived(&data.derives)))).map(|which| (index, which))
        })
    }

    /// The arena index of the first instance of a generic struct or enum that derives `Repr` (§2) where a field does not
    /// implement it: H.8 rule 6 holds for `Repr` as for the traits of [`CheckTrait`], so the instance `Option<P>` of
    /// `#[derive(Repr)] enum Option<T>` has no `Repr` when `P` has none.
    pub(crate) fn failing_instance_repr(&self) -> Option<usize> {
        self.types.iter().position(|data| data.instance.is_some() && data.derives.repr && !matches!(data.repr, ReprForm::HandWritten { .. }) && !data.kind.field_types().iter().all(|field| self.implements_repr(field, &mut Vec::new())))
    }

    /// Whether a value of `value_type` implements `Repr` (§2): a scalar does, a tuple or an array where its parts do, a
    /// function and a text never, a struct or an enum where it derives or writes `Repr` and its fields implement it (a hand-written
    /// layout reads no field); `visiting` ends the walk of a type that contains itself.
    fn implements_repr(&self, value_type: &ValueType, visiting: &mut Vec<usize>) -> bool {
        match value_type {
            ValueType::Bool | ValueType::Unit | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 => true,
            // a text has no levels: it travels as the index of its bytes (ABI §1.7)
            ValueType::Fn(..) | ValueType::Text => false,
            ValueType::Tuple(parts) => parts.iter().all(|part| self.implements_repr(part, visiting)),
            ValueType::Array(element, _) => self.implements_repr(element, visiting),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                let Some(data) = self.types.get(id.index()) else { return false };
                if visiting.contains(&id.index()) || matches!(data.repr, ReprForm::HandWritten { .. }) {
                    return data.derives.repr || matches!(data.repr, ReprForm::HandWritten { .. });
                }
                visiting.push(id.index());
                let fields_do = data.kind.field_types().iter().all(|field| self.implements_repr(field, visiting));
                visiting.pop();
                data.derives.repr && fields_do
            }
        }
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
            ValueType::Array(element, _) => self.implements_visiting(element, which, visiting),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                let Some(data) = self.types.get(id.index()) else { return false };
                if visiting.contains(&id.index()) {
                    return true;
                }
                // a value of a written `Repr` is carried, and a part of a carried value: its printed type has the equality every
                // carried type has, whatever its source derives, so a `#[derive(Repr)]` over it holds its own
                if which == CheckTrait::PartialEq && matches!(data.repr, ReprForm::HandWritten { .. }) {
                    return true;
                }
                visiting.push(id.index());
                let fields_do = data.kind.field_types().iter().all(|field| self.implements_visiting(field, which, visiting));
                visiting.pop();
                which.derived(&data.derives) && fields_do
            }
        }
    }
}
