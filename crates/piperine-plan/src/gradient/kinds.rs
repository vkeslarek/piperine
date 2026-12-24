//! [`TypeKinds`]: what a value of each type of a design can carry of a derivative.

use piperine_ir::{Ir, IrTypeId, ModelTypeKind, ValueType};

use super::flow::CarriedKind;

/// The floats a value of a type holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HeldFloats {
    /// An `f64`.
    pub(super) real: bool,
    /// A float of another width.
    pub(super) other: bool,
    /// A float inside a type whose `Repr` the author wrote: a pin holds its levels, not the float.
    pub(super) encoded: bool,
    /// A function value.
    pub(super) callable: bool,
}

impl HeldFloats {
    /// Adds what a part holds.
    fn add(&mut self, part: HeldFloats) {
        self.real |= part.real;
        self.other |= part.other;
        self.encoded |= part.encoded;
        self.callable |= part.callable;
    }

    /// What a value that holds these floats carries.
    pub(super) fn kind(self) -> CarriedKind {
        match (self.real, self.other) {
            (true, _) => CarriedKind::Real,
            (false, true) => CarriedKind::OtherFloat,
            (false, false) => CarriedKind::Discrete,
        }
    }
}

/// The floats each type of a design holds, the entries of its arena asked once each.
#[derive(Debug)]
pub(super) struct TypeKinds<'ir> {
    ir: &'ir Ir,
    /// By arena entry; `None` before it is asked, and `Some` of nothing while it is, so that a type inside itself ends.
    entries: Vec<Option<HeldFloats>>,
}

impl<'ir> TypeKinds<'ir> {
    /// The table of `ir`, nothing asked yet.
    pub(super) fn of(ir: &'ir Ir) -> TypeKinds<'ir> {
        TypeKinds { ir, entries: vec![None; ir.types().len()] }
    }

    /// The floats a value of `value_type` holds. A function is taken to hold an `f64`: it gives what it captured.
    pub(super) fn floats(&mut self, value_type: &ValueType) -> HeldFloats {
        match value_type {
            ValueType::F64 => HeldFloats { real: true, ..HeldFloats::default() },
            ValueType::Fn(..) => HeldFloats { real: true, callable: true, ..HeldFloats::default() },
            ValueType::F32 | ValueType::F16 | ValueType::F128 => HeldFloats { other: true, ..HeldFloats::default() },
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) => HeldFloats::default(),
            ValueType::Array(element, _) => self.floats(element),
            ValueType::Tuple(parts) => self.parts(parts.iter()),
            ValueType::Struct(id) | ValueType::Enum(id) => self.entry(*id),
        }
    }

    /// The floats `parts` hold together.
    fn parts<'t>(&mut self, parts: impl Iterator<Item = &'t ValueType>) -> HeldFloats {
        let mut held = HeldFloats::default();
        for part in parts {
            held.add(self.floats(part));
        }
        held
    }

    /// The floats a value of the struct or enum `id` holds.
    fn entry(&mut self, id: IrTypeId) -> HeldFloats {
        if let Some(held) = self.entries[id.index()] {
            return held;
        }
        self.entries[id.index()] = Some(HeldFloats::default());
        let data = self.ir.type_data(id);
        let mut held = match &data.kind {
            ModelTypeKind::Struct { fields, .. } => self.parts(fields.iter().map(|(_, field)| field)),
            ModelTypeKind::Enum { variants, .. } => self.parts(variants.iter().flat_map(|variant| variant.fields.iter().map(|(_, field)| field))),
        };
        held.encoded |= !data.repr.is_derived() && (held.real || held.other);
        self.entries[id.index()] = Some(held);
        held
    }
}
