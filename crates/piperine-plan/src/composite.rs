//! The ABI layout of an IR aggregate type (spec §2).
//!
//! A pin holding a composite is one blob: the value bytes of its parts one after another, the
//! first lowest and unpadded (what `runtime::pin::Carried` writes), alignment 1, and nothing else
//! (ABI §4.2: a value is its bytes). The layout lists every scalar leaf of the value as a field
//! at its byte offset, named by its dotted path from the value (`p.x`, `0`, `Data.n`, `tag`).
//! An array has one field per element (`num[2]`). A struct, tuple or array of nothing has no
//! field and a size of 0. An enum lays its tag first (`tag`, none for a one-variant enum:
//! §2 rule 5), then the widest payload, each variant's fields overlapping at the payload's start
//! as `Variant.field`; an `Option<T>` is laid out by that same rule (`tagged`): a `BOOL` tag the host reads as `some`, then
//! `T`'s leaves as `value`. The layout is a function of the IR type alone, so two pins of one net get equal
//! layouts (ABI §10). A type whose `Repr` the author wrote (`ReprForm::HandWritten`, §2: the
//! encoding is the type's) is one leaf of its `width` levels, the narrowest unsigned integer that
//! holds them, whatever its fields are.

use piperine_abi::raw::{ShapeField, Str, leaf};
use piperine_ir::{TypeConstant, Ir, ReprForm, ModelTypeKind, ValueType};

use crate::widths::NumberLayout;

/// One scalar leaf of a composite value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositeLeaf {
    /// The dotted path from the value to the leaf: `p.x`, `0`, `Data.n`, `num[2]`; empty when
    /// the value is itself the leaf.
    pub name: String,
    /// The `leaf::*` constant of the scalar.
    pub leaf: u32,
    /// The byte offset of the leaf's value bytes.
    pub offset: u32,
    /// How many elements of the leaf the field holds: 1 for a scalar, 2 for an `f128`,
    /// `ceil(N/64)` for an integer wider than 64 bits.
    pub count: u32,
}

/// The layout of a composite pin: its leaves and the width of its value bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositeLayout {
    leaves: Vec<CompositeLeaf>,
    width: u32,
}

impl CompositeLayout {
    /// The layout of a pin holding `ty` in the design `ir`; `None` for a type no pin holds
    /// (a function type, a unit).
    pub fn of(ir: &Ir, ty: &ValueType) -> Option<CompositeLayout> {
        let mut walk = LeafWalk { ir, leaves: Vec::new(), at: 0 };
        walk.place(ty, "")?;
        Some(CompositeLayout { width: walk.at, leaves: walk.leaves })
    }

    /// The width in bytes of the value, which is the size of the pin (`T::WIDTH` of the
    /// runtime's `Carried`).
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The leaves, in the order of the value's bytes (an enum's payloads overlap).
    pub fn leaves(&self) -> &[CompositeLeaf] {
        &self.leaves
    }

    /// The ABI fields of the layout, one per leaf, each holding its value bytes at `offset`.
    pub fn abi_fields(&self) -> Vec<ShapeField<'_>> {
        self.leaves
            .iter()
            .map(|l| ShapeField { name: Str::from_str(&l.name), leaf: l.leaf, offset: l.offset, count: l.count })
            .collect()
    }

    /// The bytes of `value` held as `ty` (ABI §4.2): as the runtime's `Carried::encode` writes
    /// them. `None` when `value` is not a value of `ty`.
    pub fn bytes(ir: &Ir, ty: &ValueType, value: TypeConstant) -> Option<Vec<u8>> {
        let layout = Self::of(ir, ty)?;
        let mut bytes = vec![0u8; layout.width() as usize];
        let mut at = 0usize;
        ConstantBytes { ir, out: &mut bytes }.write(ty, value, &mut at)?;
        debug_assert_eq!(at as u32, layout.width, "the bytes of a constant fill the layout's value width");
        Some(bytes)
    }
}

/// The tag levels of `Option<T>` as the derived-enum rule counts them: `None` and `Some`.
const OPTION_TAG_LEVELS: u32 = 2;

/// The byte widths of tags and integers: 0, 1, 2, 4 or 8 (the runtime's `Tag` and `Word`).
struct TagWidth;

impl TagWidth {
    /// The width of the tag of an enum of `levels` tag levels.
    fn of(levels: u32) -> u32 {
        match levels {
            0 => 0,
            1..=8 => 1,
            9..=16 => 2,
            17..=32 => 4,
            _ => 8,
        }
    }

    /// The width in bytes of an `N`-bit integer: the narrowest of 1, 2, 4 and 8.
    fn bytes_of_bits(bits: u32) -> u32 {
        match bits {
            0..=8 => 1,
            9..=16 => 2,
            17..=32 => 4,
            _ => 8,
        }
    }

    /// The leaf of an unsigned integer `width` bytes wide.
    fn leaf(width: u32) -> u32 {
        match width {
            1 => leaf::U8,
            2 => leaf::U16,
            4 => leaf::U32,
            _ => leaf::U64,
        }
    }
}

/// The types whose `Repr` the author wrote.
struct HandWritten;

impl HandWritten {
    /// The `width` of the hand-written `Repr` of `ty`, `None` for any other type.
    fn width(ir: &Ir, ty: &ValueType) -> Option<u32> {
        let (ValueType::Struct(id) | ValueType::Enum(id)) = ty else { return None };
        match ir.type_data(*id).repr {
            ReprForm::HandWritten { width, .. } => Some(width),
            ReprForm::Derived => None,
        }
    }
}

/// The dotted name of a part of a value: the prefix, a dot, the part, with an empty side dropped.
struct LeafName;

impl LeafName {
    /// `prefix.part`, or whichever of the two is not empty.
    fn join(prefix: &str, part: &str) -> String {
        match (prefix.is_empty(), part.is_empty()) {
            (true, _) => part.to_string(),
            (_, true) => prefix.to_string(),
            _ => format!("{prefix}.{part}"),
        }
    }

    /// `prefix[index]`.
    fn element(prefix: &str, index: u64) -> String {
        format!("{prefix}[{index}]")
    }
}

/// The walk that places each leaf of a type at the next byte.
struct LeafWalk<'ir> {
    ir: &'ir Ir,
    leaves: Vec<CompositeLeaf>,
    /// The offset the next leaf lands on.
    at: u32,
}

impl LeafWalk<'_> {
    /// Places the leaves of `ty` named under `name`; `None` for a type no pin holds.
    fn place(&mut self, ty: &ValueType, name: &str) -> Option<()> {
        if let Some(width) = HandWritten::width(self.ir, ty) {
            // the ABI's leaves end at 64 bits: a wider encoding is a type no pin holds
            if width > 64 {
                return None;
            }
            self.integer(width, false, name);
            return Some(());
        }
        match ty {
            ValueType::Bool => self.scalar(leaf::BOOL, 1, name),
            ValueType::F64 => self.scalar(leaf::F64, 8, name),
            number if NumberLayout::field_of(number).is_some() => self.number(number, name)?,
            ValueType::UnsignedInteger(n) => self.integer(*n, false, name),
            ValueType::Integer(n) => self.integer(*n, true, name),
            ValueType::Tuple(items) => {
                for (k, item) in items.iter().enumerate() {
                    self.place(item, &LeafName::join(name, &k.to_string()))?;
                }
            }
            ValueType::Array(element, count) => {
                for k in 0..*count {
                    self.place(element, &LeafName::element(name, k))?;
                }
            }
            ValueType::Struct(id) => {
                let ModelTypeKind::Struct { fields, .. } = &self.ir.type_data(*id).kind else { return None };
                for (field, field_ty) in fields {
                    self.place(field_ty, &LeafName::join(name, field))?;
                }
            }
            ValueType::Enum(id) => self.enumeration(*id, name)?,
            ValueType::Option(inner) => self.optional(inner, name)?,
            ValueType::Text => self.scalar(leaf::TEXT, 4, name),
            ValueType::Unit => {}
            ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::Fn(..) => return None,
        }
        Some(())
    }

    /// One leaf of `size` bytes at the next offset.
    fn scalar(&mut self, leaf: u32, size: u32, name: &str) {
        self.leaves.push(CompositeLeaf { name: name.to_string(), leaf, offset: self.at, count: 1 });
        self.at += size;
    }

    /// A number-width type (`f32`, `f16`, `f128`, an integer over 64 bits): the one field
    /// `NumberLayout::field_of` gives, with its element count.
    fn number(&mut self, ty: &ValueType, name: &str) -> Option<()> {
        let (leaf, count, size) = NumberLayout::field_of(ty)?;
        self.leaves.push(CompositeLeaf { name: name.to_string(), leaf, offset: self.at, count });
        self.at += size;
        Some(())
    }

    /// An `N`-bit integer: the narrowest of 1, 2, 4 and 8 bytes, signed or not.
    fn integer(&mut self, bits: u32, signed: bool, name: &str) {
        let width = TagWidth::bytes_of_bits(bits);
        let leaf = match (signed, width) {
            (false, w) => TagWidth::leaf(w),
            (true, 1) => leaf::I8,
            (true, 2) => leaf::I16,
            (true, 4) => leaf::I32,
            (true, _) => leaf::I64,
        };
        self.scalar(leaf, width, name);
    }

    /// An enum: the tag, then the widest payload, the variants' fields overlapping; an enum without `Repr` is laid out by
    /// ABI §1.7, its tag named by the field itself and each variant's fields at offsets of their own.
    fn enumeration(&mut self, id: piperine_ir::IrTypeId, name: &str) -> Option<()> {
        let ir = self.ir;
        let ModelTypeKind::Enum { tag_levels, variants } = &ir.type_data(id).kind else { return None };
        let tag_width = TagWidth::of(*tag_levels);
        let disjoint = ir.lays_variants_apart(id);
        let tag_name = if disjoint { name.to_string() } else { LeafName::join(name, "tag") };
        let tag = (tag_width > 0).then(|| (TagWidth::leaf(tag_width), tag_width, tag_name));
        let unit_only = variants.iter().all(|v| v.fields.is_empty());
        let payloads: Vec<Vec<(String, &ValueType)>> = variants
            .iter()
            .map(|variant| {
                let variant_name = LeafName::join(name, &variant.name);
                variant.fields.iter().filter(|_| !unit_only).map(|(field, field_ty)| (LeafName::join(&variant_name, field), field_ty)).collect()
            })
            .collect();
        if disjoint {
            if let Some((tag_leaf, tag_width, tag_name)) = tag {
                self.scalar(tag_leaf, tag_width, &tag_name);
            }
            for (field_name, field_ty) in payloads.iter().flatten() {
                self.place(field_ty, field_name)?;
            }
            return Some(());
        }
        self.tagged(tag, &payloads)
    }

    /// An `Option<T>`, the enum `std` declares for it laid out by the derived-enum rule of §2: the tag (a `BOOL`, true for `Some`),
    /// then the payload of `Some`, `T`'s leaves as `value`. The host reads the tag as `some`.
    fn optional(&mut self, inner: &ValueType, name: &str) -> Option<()> {
        let tag = Some((leaf::BOOL, TagWidth::of(OPTION_TAG_LEVELS), LeafName::join(name, "some")));
        let payloads = [Vec::new(), vec![(LeafName::join(name, "value"), inner)]];
        self.tagged(tag, &payloads)
    }

    /// The derived-enum rule of §2 (one rule for every enum, `Option` included): the `tag` leaf, none for a one-variant enum,
    /// then the widest payload, each variant's fields starting at the payload's first byte.
    fn tagged(&mut self, tag: Option<(u32, u32, String)>, payloads: &[Vec<(String, &ValueType)>]) -> Option<()> {
        let start = self.at;
        if let Some((tag_leaf, tag_width, tag_name)) = tag {
            self.scalar(tag_leaf, tag_width, &tag_name);
        }
        let payload = self.at;
        let mut end = payload;
        for fields in payloads {
            self.at = payload;
            for (field_name, field_ty) in fields {
                self.place(field_ty, field_name)?;
            }
            end = end.max(self.at);
        }
        debug_assert!(end >= start);
        self.at = end;
        Some(())
    }
}

/// The writer of a constant's bytes, mirroring the runtime's `Carried::encode`.
struct ConstantBytes<'a> {
    ir: &'a Ir,
    out: &'a mut [u8],
}

impl ConstantBytes<'_> {
    /// Writes `value` held as `ty` at `*at` and moves `*at` past its bytes; `None` when `value`
    /// is not a value of `ty`.
    fn write(&mut self, ty: &ValueType, value: TypeConstant, at: &mut usize) -> Option<()> {
        // a hand-written `Repr` is a constant only as its levels word, which the elaborator computed by running `encode`
        if let Some(width) = HandWritten::width(self.ir, ty) {
            let TypeConstant::Integer(levels) = value else { return None };
            if width > 64 || levels < 0 || levels >= 1i128 << width {
                return None;
            }
            return self.put(&levels.to_le_bytes()[..TagWidth::bytes_of_bits(width) as usize], at);
        }
        match (ty, value) {
            (ValueType::Bool, TypeConstant::Bool(b)) => self.put(&[u8::from(b)], at),
            (ValueType::F64, TypeConstant::Real(r)) => self.put(&r.get().to_le_bytes(), at),
            (ValueType::F32 | ValueType::F16 | ValueType::F128, TypeConstant::FloatBits(bits)) => self.put(&NumberLayout::float_bytes(ty, bits)?, at),
            (ValueType::UnsignedInteger(_) | ValueType::Integer(_), TypeConstant::Wide(id)) => self.put(&NumberLayout::wide_bytes(self.ir, ty, id)?, at),
            (ValueType::UnsignedInteger(n) | ValueType::Integer(n), TypeConstant::Integer(v)) => {
                let (low, high) = ty.integer_range()?;
                if v < low || v > high {
                    return None;
                }
                self.put(&v.to_le_bytes()[..TagWidth::bytes_of_bits(*n) as usize], at)
            }
            (ValueType::Tuple(items), TypeConstant::Aggregate(id)) => self.parts(items.iter(), id, at),
            // `()` has no bytes: its constant is the aggregate of no parts
            (ValueType::Unit, TypeConstant::Aggregate(id)) => self.parts(std::iter::empty(), id, at),
            (ValueType::Array(element, count), TypeConstant::Aggregate(id)) => self.parts(std::iter::repeat_n(&**element, *count as usize), id, at),
            (ValueType::Struct(type_id), TypeConstant::Aggregate(id)) => {
                let ModelTypeKind::Struct { fields, .. } = &self.ir.type_data(*type_id).kind else { return None };
                self.parts(fields.iter().map(|(_, field_ty)| field_ty), id, at)
            }
            (ValueType::Enum(type_id), TypeConstant::Integer(tag)) => self.tag(*type_id, tag, at),
            (ValueType::Enum(type_id), TypeConstant::Aggregate(id)) => self.variant(*type_id, id, at),
            (ValueType::Option(inner), TypeConstant::Aggregate(id)) => {
                let parts = &self.ir.aggregate(id).parts;
                let start = *at;
                *at += TagWidth::of(OPTION_TAG_LEVELS) as usize + CompositeLayout::of(self.ir, inner)?.width() as usize;
                let payload = parts.first().copied();
                if let Some(part) = payload {
                    self.out[start] = 1;
                    let mut inner_at = start + TagWidth::of(OPTION_TAG_LEVELS) as usize;
                    self.write(inner, part, &mut inner_at)?;
                }
                Some(())
            }
            _ => None,
        }
    }

    /// Copies `bytes` to `*at` and moves past them.
    fn put(&mut self, bytes: &[u8], at: &mut usize) -> Option<()> {
        self.out.get_mut(*at..*at + bytes.len())?.copy_from_slice(bytes);
        *at += bytes.len();
        Some(())
    }

    /// The parts of the aggregate `id`, each held as the next of `types`.
    fn parts<'t>(&mut self, types: impl Iterator<Item = &'t ValueType>, id: piperine_ir::AggregateId, at: &mut usize) -> Option<()> {
        let parts = self.ir.aggregate(id).parts.clone();
        let types: Vec<&ValueType> = types.collect();
        if parts.len() != types.len() {
            return None;
        }
        for (part_ty, part) in types.into_iter().zip(parts) {
            self.write(part_ty, part, at)?;
        }
        Some(())
    }

    /// An enum value that is its tag alone (no variant has a field).
    fn tag(&mut self, id: piperine_ir::IrTypeId, tag: i128, at: &mut usize) -> Option<()> {
        let ModelTypeKind::Enum { tag_levels, .. } = &self.ir.type_data(id).kind else { return None };
        let width = TagWidth::of(*tag_levels) as usize;
        let start = *at;
        *at += width;
        self.out.get_mut(start..start + width)?.copy_from_slice(&tag.to_le_bytes()[..width]);
        Some(())
    }

    /// An enum value of the variant of aggregate `id`: its discriminant, then its fields.
    fn variant(&mut self, id: piperine_ir::IrTypeId, aggregate: piperine_ir::AggregateId, at: &mut usize) -> Option<()> {
        let data = self.ir.aggregate(aggregate).clone();
        let ModelTypeKind::Enum { tag_levels, variants } = &self.ir.type_data(id).kind else { return None };
        let variant = variants.get(data.variant? as usize)?;
        let start = *at;
        let mut field_at = start;
        self.tag(id, variant.discriminant, &mut field_at)?;
        if self.ir.lays_variants_apart(id) {
            // the fields of the variants before this one lie between the tag and its own
            let before = variants.iter().take(data.variant? as usize).flat_map(|v| &v.fields);
            field_at += before.filter_map(|(_, t)| CompositeLayout::of(self.ir, t).map(|l| l.width() as usize)).sum::<usize>();
        }
        if data.parts.len() != variant.fields.len() {
            return None;
        }
        for ((_, field_ty), part) in variant.fields.iter().zip(data.parts) {
            self.write(field_ty, part, &mut field_at)?;
        }
        // the payload is as wide as the widest variant's, or as every variant's together where they lie apart: the rest
        // stays zero
        let widths = variants.iter().map(|v| v.fields.iter().filter_map(|(_, t)| CompositeLayout::of(self.ir, t).map(|l| l.width())).sum::<u32>());
        let payload = if self.ir.lays_variants_apart(id) { widths.sum() } else { widths.max().unwrap_or(0) };
        *at = start + (TagWidth::of(*tag_levels) + payload) as usize;
        Some(())
    }
}
