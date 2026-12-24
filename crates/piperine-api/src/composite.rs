//! A composite value as a host reads it (Q2 (c), D13): the bytes of
//! a carried tuple, array, struct, enum or `Option` decoded with the IR's type arena into a
//! `CompositeCell`, which renders as the language's literal syntax, as nested JSON and as dotted
//! leaves, and names an enum's variant (the variant names live in the arena, never in the net's
//! bytes). A pin of such a value is the bytes of its parts one after another and nothing else
//! (`piperine_plan::CompositeLayout`); `CellShape` is the type read once from the arena, so a
//! decoder needs no `Ir`.

use std::borrow::Cow;

use piperine_ir::{TagWidth, TypeFieldsForm, Ir, ModelTypeKind, ValueType, TypeVariantData};

use crate::leaf_input::LeafInput;
use crate::failure::Failure;
use crate::number_cell::{FloatFormat, NumberCell, WideCell};
use crate::table::TableCell;

/// The type of a composite value as a decoder reads it: the arena's names and layout, copied.
#[derive(Debug, Clone, PartialEq)]
pub enum CellShape {
    /// `bool`, `f64`, `uN` or `iN`.
    Scalar(ValueType),
    /// A `str` chosen at run time: the design's texts, which the index in the bytes selects (ABI §1.7).
    Text(Vec<String>),
    /// A struct and its fields.
    Struct {
        /// The source name.
        name: String,
        /// The path of the declaration (`std::logic::Logic`): what tells the library's type from a project's own alike.
        declaration: String,
        /// How the fields are written.
        form: TypeFieldsForm,
        /// The fields, in order.
        fields: Vec<(String, CellShape)>,
    },
    /// A tuple.
    Tuple(Vec<CellShape>),
    /// An array: the element and the length.
    Array(Box<CellShape>, usize),
    /// An enum: the width of its tag in bytes and its variants.
    Enum {
        /// The source name.
        name: String,
        /// The bytes of the tag, 0 for a one-variant enum (§2 rule 5).
        tag_width: usize,
        /// Whether the variants' fields lie apart, each at offsets of its own, as an enum without `Repr` lays them out
        /// (ABI §1.7); else they overlap at the payload's first byte.
        apart: bool,
        /// The variants.
        variants: Vec<VariantShape>,
    },
    /// An `Option`: a presence byte, then the payload.
    Option(Box<CellShape>),
    /// A struct or an enum whose `Repr` the author wrote (part I §2 rule 2): the number of its levels. The bytes are what `encode`
    /// gave, and a host runs no `decode`, so the value reads as those levels, `[bool; WIDTH]`, level 0 first.
    Levels(u32),
}

/// One variant of an enum shape.
#[derive(Debug, Clone, PartialEq)]
pub struct VariantShape {
    /// The variant's name.
    pub name: String,
    /// The tag value that names it.
    pub discriminant: i128,
    /// How its fields are written.
    pub form: TypeFieldsForm,
    /// Its fields, in order.
    pub fields: Vec<(String, CellShape)>,
}

impl CellShape {
    /// Why a host writes no value of a type whose `Repr` is written by hand.
    pub(crate) const HAND_WRITTEN: &str = "its `Repr` is written by hand, which a host reads as levels and does not write";

    /// The shape of a pin holding `ty` in `ir`; `None` for a type no pin holds, and for one of a number width (`f16`, `f32`, `f128`), which
    /// the host reads as an exact number cell of its own.
    pub fn of(ir: &Ir, ty: &ValueType) -> Option<CellShape> {
        match ty {
            ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::Fn(..) => None,
            other => Self::part(ir, other),
        }
    }

    /// The shape of a part of a composite value: [`CellShape::of`], and a number width is a scalar leaf of the value (`struct K { v: f32 }`
    /// holds the four bytes of an `f32`, which `CellShape::scalar` reads as the exact number).
    fn part(ir: &Ir, ty: &ValueType) -> Option<CellShape> {
        if let Some(levels) = ir.hand_written_levels(ty) {
            // no pin holds more than 64 levels of one (`piperine_plan::CompositeLayout`)
            return (levels <= 64).then_some(CellShape::Levels(levels));
        }
        match ty {
            ValueType::Bool | ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::UnsignedInteger(_) | ValueType::Integer(_) => Some(CellShape::Scalar(ty.clone())),
            ValueType::Text => Some(CellShape::Text(ir.texts().to_vec())),
            ValueType::Tuple(parts) => parts.iter().map(|part| CellShape::part(ir, part)).collect::<Option<Vec<_>>>().map(CellShape::Tuple),
            // `()` is the tuple of nothing: no bytes, written `()` (§2: a value of width 0)
            ValueType::Unit => Some(CellShape::Tuple(Vec::new())),
            ValueType::Array(element, length) => Some(CellShape::Array(Box::new(CellShape::part(ir, element)?), usize::try_from(*length).ok()?)),
            // the standard library's `Option` reads as `None` or `Some` of its payload (Part VIII), laid out as every enum is
            ValueType::Enum(_) if let Some(payload) = OptionType::payload(ir, ty) => Some(CellShape::Option(Box::new(CellShape::part(ir, &payload)?))),
            ValueType::Struct(id) => {
                let data = ir.type_data(*id);
                let ModelTypeKind::Struct { form, fields } = &data.kind else { return None };
                Some(CellShape::Struct { name: data.name.clone(), declaration: data.path.clone(), form: *form, fields: CellShape::fields(ir, fields)? })
            }
            ValueType::Enum(id) => {
                let data = ir.type_data(*id);
                let ModelTypeKind::Enum { tag_levels, variants } = &data.kind else { return None };
                let variants = variants
                    .iter()
                    .map(|v| Some(VariantShape { name: v.name.clone(), discriminant: CompositeTag::shown(v.discriminant, *tag_levels), form: v.form, fields: CellShape::fields(ir, &v.fields)? }))
                    .collect::<Option<Vec<_>>>()?;
                Some(CellShape::Enum { name: data.name.clone(), tag_width: TagWidth::of(*tag_levels) as usize, apart: ir.lays_variants_apart(*id), variants })
            }
            ValueType::Fn(..) => None,
        }
    }

    /// The named parts of a struct or a variant as shapes.
    fn fields(ir: &Ir, fields: &[(String, ValueType)]) -> Option<Vec<(String, CellShape)>> {
        fields.iter().map(|(name, ty)| Some((name.clone(), CellShape::part(ir, ty)?))).collect()
    }

    /// `N` when this is the library's `Logic<N>` (two integer planes `binary` and `value`), else `None`.
    pub fn logic_levels(&self) -> Option<u32> {
        let CellShape::Struct { name, declaration, fields, .. } = self else { return None };
        if declaration.split('<').next() != Some(LogicCell::DECLARATION) {
            return None;
        }
        let levels: u32 = name.strip_prefix("Logic<")?.strip_suffix('>')?.parse().ok()?;
        let [(first, CellShape::Scalar(_)), (second, CellShape::Scalar(_))] = fields.as_slice() else { return None };
        (first == "binary" && second == "value" && levels > 0).then_some(levels)
    }

    /// The width of the planes of the library's `Logic<N>` in this shape in bytes, and `N`; `None` for any other shape (a project's
    /// own struct of the same name included).
    pub fn logic_planes(&self) -> Option<(u32, usize)> {
        let width = self.logic_levels()?;
        let CellShape::Struct { fields, .. } = self else { return None };
        let [(_, CellShape::Scalar(plane)), _] = fields.as_slice() else { return None };
        let bytes = match plane {
            number if NumberCell::is_number_width(number) => FloatFormat::of(number).map_or_else(|| 8 * WideCell::limb_count(Self::plane_levels(number)), FloatFormat::bytes),
            other => CellShape::Scalar(other.clone()).width(),
        };
        Some((width, bytes))
    }

    /// The levels of an integer plane type.
    fn plane_levels(ty: &ValueType) -> u32 {
        match ty {
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) => *n,
            _ => 1,
        }
    }

    /// Whether this is an enum no variant of which has a field: its value is its tag.
    pub fn is_unit_enum(&self) -> bool {
        matches!(self, CellShape::Enum { variants, .. } if variants.iter().all(|v| v.fields.is_empty()))
    }

    /// Whether a value of this shape can have the leaf `path` (named as `CompositeCell::leaves` names it): the
    /// payload leaf of a variant is one of the shape although the value holds another variant, and so is
    /// `Some.0` of an `Option` that holds nothing. `<path>.tag` names the variant column at `<path>` too.
    pub fn can_hold_leaf(&self, path: &str) -> bool {
        // a subscript of an array is counted, never looked up among the leaves of every element
        if let CellShape::Array(element, length) = self {
            return CellShape::subscript(path).is_some_and(|(index, rest)| index < *length && element.can_hold_leaf(rest.strip_prefix('.').unwrap_or(rest)));
        }
        let mut leaves = Vec::new();
        self.collect_leaves("", &mut leaves);
        let column = LeafPath::tag_column(path);
        leaves.iter().any(|(candidate, ty)| candidate == path || (ty.is_none() && column == Some(candidate.as_str())))
    }

    /// The subscripts that name each element of the array at `path` (`[1]` of a nested array), down to the elements that are no array:
    /// none when there is no array there, and for one whose elements are read by their fields only.
    pub(crate) fn elements_below(&self, path: &str) -> Vec<String> {
        let mut leaves = Vec::new();
        self.collect_leaves("", &mut leaves);
        let below = leaves.iter().filter_map(|(leaf, _)| leaf.strip_prefix(path));
        below.filter(|rest| rest.starts_with('[') && !rest.contains('.')).map(str::to_string).collect()
    }

    /// The variants whose tag is the leaf `path` (`tag`, `st.Data.mode.tag`), each as `(discriminant, name)`: what a write of
    /// that leaf may hold. `None` for a path that is no tag.
    pub(crate) fn tag_variants(&self, path: &str) -> Option<Vec<(i128, String)>> {
        let column = LeafPath::tag_column(path)?;
        self.variants_at(column, "")
    }

    /// The variants of the enum whose column is `column`, this shape standing at `prefix`; `None` when there is none.
    fn variants_at(&self, column: &str, prefix: &str) -> Option<Vec<(i128, String)>> {
        let join = |part: &str| LeafPath::join(prefix, part);
        match self {
            CellShape::Scalar(_) | CellShape::Text(_) | CellShape::Levels(_) => None,
            CellShape::Struct { fields, .. } => fields.iter().find_map(|(name, shape)| shape.variants_at(column, &join(name))),
            CellShape::Tuple(parts) => parts.iter().enumerate().find_map(|(k, shape)| shape.variants_at(column, &join(&k.to_string()))),
            CellShape::Array(element, length) => (0..*length).find_map(|k| element.variants_at(column, &format!("{prefix}[{k}]"))),
            CellShape::Enum { variants, .. } if column == prefix => Some(variants.iter().map(|v| (v.discriminant, v.name.clone())).collect()),
            CellShape::Enum { variants, .. } => variants.iter().find_map(|variant| variant.fields.iter().find_map(|(name, shape)| shape.variants_at(column, &join(&format!("{}.{name}", variant.name))))),
            CellShape::Option(_) if column == prefix => Some(vec![(0, "None".to_string()), (1, "Some".to_string())]),
            CellShape::Option(inner) => inner.variants_at(column, &join("Some.0")),
        }
    }

    /// The type of the scalar leaf `path` (`binary`, `p.x`, `num[2]`, `Data.n`, `Some.0`); `None` for a path that names no
    /// scalar of the shape: none at all, or an enum's tag (an `Option`'s among them), whose type is its layout's.
    pub fn leaf_type(&self, path: &str) -> Option<ValueType> {
        if let CellShape::Array(element, length) = self {
            let (_, rest) = CellShape::subscript(path).filter(|(index, _)| index < length)?;
            return element.leaf_type(rest.strip_prefix('.').unwrap_or(rest));
        }
        let mut leaves = Vec::new();
        self.collect_leaves("", &mut leaves);
        leaves.into_iter().find(|(candidate, _)| candidate == path).and_then(|(_, ty)| ty)
    }

    /// Adds to `found` every leaf path of this shape, named under `prefix`, with the type of a scalar leaf (`None` for a variant
    /// column).
    fn collect_leaves(&self, prefix: &str, found: &mut Vec<(String, Option<ValueType>)>) {
        let join = |part: &str| LeafPath::join(prefix, part);
        match self {
            CellShape::Scalar(ty) => found.push((prefix.to_string(), Some(ty.clone()))),
            CellShape::Text(_) => found.push((prefix.to_string(), Some(ValueType::Text))),
            CellShape::Struct { fields, .. } => fields.iter().for_each(|(name, shape)| shape.collect_leaves(&join(name), found)),
            CellShape::Tuple(parts) => parts.iter().enumerate().for_each(|(k, shape)| shape.collect_leaves(&join(&k.to_string()), found)),
            CellShape::Array(element, length) => (0..*length).for_each(|k| element.collect_leaves(&format!("{prefix}[{k}]"), found)),
            CellShape::Enum { variants, .. } => {
                found.push((prefix.to_string(), None));
                for variant in variants {
                    variant.fields.iter().for_each(|(name, shape)| shape.collect_leaves(&join(&format!("{}.{name}", variant.name)), found));
                }
            }
            CellShape::Option(inner) => {
                found.push((prefix.to_string(), None));
                inner.collect_leaves(&join("Some.0"), found);
            }
            CellShape::Levels(levels) => (0..*levels).for_each(|level| found.push((format!("{prefix}[{level}]"), Some(ValueType::Bool)))),
        }
    }

    /// The subscript `path` starts with, and what follows it: `[3].x` is 3 and `.x`.
    pub(crate) fn subscript(path: &str) -> Option<(usize, &str)> {
        let (index, rest) = path.strip_prefix('[')?.split_once(']')?;
        Some((index.parse().ok()?, rest))
    }

    /// Whether a value of this shape can hold a float of any width.
    pub(crate) fn holds_float(&self) -> bool {
        let any = |fields: &[(String, CellShape)]| fields.iter().any(|(_, shape)| shape.holds_float());
        match self {
            CellShape::Scalar(ty) => matches!(ty, ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128),
            CellShape::Text(_) | CellShape::Levels(_) => false,
            CellShape::Struct { fields, .. } => any(fields),
            CellShape::Tuple(parts) => parts.iter().any(CellShape::holds_float),
            CellShape::Array(element, length) => *length > 0 && element.holds_float(),
            CellShape::Enum { variants, .. } => variants.iter().any(|variant| any(&variant.fields)),
            CellShape::Option(inner) => inner.holds_float(),
        }
    }

    /// The bytes of the fields of a variant.
    fn variant_width(variant: &VariantShape) -> usize {
        variant.fields.iter().map(|(_, shape)| shape.width()).sum()
    }

    /// The width of the value bytes of a value of this shape, which is the size of its pin.
    pub fn width(&self) -> usize {
        match self {
            CellShape::Scalar(ty) => Self::scalar_width(ty),
            CellShape::Text(_) => 4,
            CellShape::Struct { fields, .. } => fields.iter().map(|(_, shape)| shape.width()).sum(),
            CellShape::Tuple(parts) => parts.iter().map(CellShape::width).sum(),
            CellShape::Array(element, length) => element.width() * length,
            CellShape::Enum { tag_width, variants, apart: true, .. } => tag_width + variants.iter().map(Self::variant_width).sum::<usize>(),
            CellShape::Enum { tag_width, variants, .. } => tag_width + variants.iter().map(Self::variant_width).max().unwrap_or(0),
            CellShape::Option(inner) => 1 + inner.width(),
            CellShape::Levels(levels) => TagWidth::of(*levels) as usize,
        }
    }

    /// The value of a pin's `bytes`: the variant's bare name for an enum with no payload, a
    /// `TableCell::Composite` for any other (an `Option` is `None` or `Some` of its payload). A length
    /// shorter than the value, a tag that names no variant, or a text index past the design's texts is a `Failure`,
    /// never a guess.
    pub fn decode(&self, bytes: &[u8]) -> Result<TableCell, Failure> {
        let read = self.decode_part(bytes)?;
        Ok(match (&read, self.is_unit_enum()) {
            (CompositeCell::Variant { variant, .. }, true) => TableCell::Text(variant.clone()),
            (CompositeCell::Scalar(cell), _) => cell.clone(),
            (CompositeCell::Text(text), _) => TableCell::Text(text.clone()),
            _ => TableCell::Composite(Box::new(read)),
        })
    }

    /// The value of `bytes` as a part of a composite value holds it (one element of an array), refused as
    /// [`CellShape::decode`] refuses.
    pub(crate) fn decode_part(&self, bytes: &[u8]) -> Result<CompositeCell, Failure> {
        let width = self.width();
        if bytes.len() < width {
            return Err(Failure::Backend(format!("cannot decode a composite value of {width} bytes from {} bytes", bytes.len())));
        }
        let mut at = 0;
        self.read(bytes, &mut at).ok_or_else(|| Failure::Backend(format!("cannot decode a composite value from {bytes:?}: an enum's tag names no variant, or a text index is past the design's texts")))
    }

    /// The value at `*at`, moving `*at` past it; `None` for a tag that names no variant or a text index past the table.
    fn read(&self, bytes: &[u8], at: &mut usize) -> Option<CompositeCell> {
        match self {
            CellShape::Scalar(ty) => Some(CompositeCell::Scalar(Self::scalar(ty, bytes, at))),
            CellShape::Text(texts) => {
                let index = u32::from_le_bytes([bytes[*at], bytes[*at + 1], bytes[*at + 2], bytes[*at + 3]]) as usize;
                *at += 4;
                // a design that wrote no text has only the empty one, the value of zero bytes
                texts.get(index).cloned().or_else(|| (index == 0).then(String::new)).map(CompositeCell::Text)
            }
            CellShape::Struct { name, declaration, form, fields } => {
                let read = Self::read_fields(fields, bytes, at)?;
                // a `Logic<N>` is its pattern of `N` characters (EU-15 AC 4), not the two planes it is made of
                Some(match LogicCell::pattern(declaration, name, &read) {
                    Some(pattern) => CompositeCell::Scalar(TableCell::Text(pattern)),
                    None => CompositeCell::Struct { name: name.clone(), form: *form, fields: read },
                })
            }
            CellShape::Tuple(parts) => parts.iter().map(|part| part.read(bytes, at)).collect::<Option<Vec<_>>>().map(CompositeCell::Tuple),
            CellShape::Array(element, length) => (0..*length).map(|_| element.read(bytes, at)).collect::<Option<Vec<_>>>().map(CompositeCell::Array),
            CellShape::Option(inner) => {
                let present = match bytes[*at] {
                    0 => false,
                    1 => true,
                    _ => return None,
                };
                let start = *at;
                *at += 1;
                let payload = inner.read(bytes, at);
                *at = start + 1 + inner.width();
                Some(CompositeCell::Option(if present { Some(Box::new(payload?)) } else { None }))
            }
            CellShape::Levels(levels) => {
                let start = *at;
                *at += TagWidth::of(*levels) as usize;
                let word = CompositeTag::read(&bytes[start..*at]);
                Some(CompositeCell::Array((0..*levels).map(|level| CompositeCell::Scalar(TableCell::Bool((word >> level) & 1 == 1))).collect()))
            }
            CellShape::Enum { name, tag_width, apart, variants } => {
                let start = *at;
                let tag = CompositeTag::read(&bytes[start..start + tag_width]);
                *at = start + tag_width;
                let variant = match variants.iter().find(|v| v.discriminant == tag) {
                    Some(variant) => variant,
                    // a one-variant enum has no tag: its only variant is the value
                    None if *tag_width == 0 && variants.len() == 1 => &variants[0],
                    None => return None,
                };
                if *apart {
                    // the fields of the variants before this one lie between the tag and its own
                    *at += variants.iter().take_while(|other| other.discriminant != variant.discriminant).map(Self::variant_width).sum::<usize>();
                }
                let fields = Self::read_fields(&variant.fields, bytes, at)?;
                *at = start + self.width();
                Some(CompositeCell::Variant { enum_name: name.clone(), variant: variant.name.clone(), form: variant.form, fields })
            }
        }
    }

    /// The fields of a struct or a variant read in order.
    fn read_fields(fields: &[(String, CellShape)], bytes: &[u8], at: &mut usize) -> Option<Vec<(String, CompositeCell)>> {
        fields.iter().map(|(name, shape)| Some((name.clone(), shape.read(bytes, at)?))).collect()
    }

    /// The bytes a scalar of type `ty` holds in a pin: an exact number of its width (`f16`, `f32`, `f128`, an integer of more than 64
    /// bits, as `NumberCell` lays it out), else the byte of a `bool`, the eight of an `f64` or the integer's tag width.
    fn scalar_width(ty: &ValueType) -> usize {
        if crate::number_cell::NumberCell::is_number_width(ty) {
            let limbs = |ty: &ValueType| crate::number_cell::WideCell::limb_count(match ty { ValueType::UnsignedInteger(n) | ValueType::Integer(n) => *n, _ => 1 });
            return crate::number_cell::FloatFormat::of(ty).map_or_else(|| 8 * limbs(ty), crate::number_cell::FloatFormat::bytes);
        }
        match ty {
            ValueType::Bool => 1,
            ValueType::F64 => 8,
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) => TagWidth::of(*n) as usize,
            _ => 0,
        }
    }

    /// The scalar of type `ty` at `*at`, moving `*at` past it.
    fn scalar(ty: &ValueType, bytes: &[u8], at: &mut usize) -> TableCell {
        let width = Self::scalar_width(ty);
        if crate::number_cell::NumberCell::is_number_width(ty) {
            let cell = crate::number_cell::NumberCell::decode(ty, &bytes[*at..*at + width]);
            *at += width;
            return cell.unwrap_or(TableCell::Absent);
        }
        let mut word = [0u8; 8];
        word[..width].copy_from_slice(&bytes[*at..*at + width]);
        *at += width;
        let raw = u64::from_le_bytes(word);
        match ty {
            ValueType::Bool => TableCell::Bool(raw != 0),
            ValueType::F64 => TableCell::Real(f64::from_bits(raw)),
            ValueType::Integer(_) => {
                let shift = 64 - 8 * width as u32;
                TableCell::Integer(i128::from(((raw << shift) as i64) >> shift))
            }
            _ => TableCell::Integer(i128::from(raw)),
        }
    }
}

/// The standard library's `Option<T>` as the host reads it (Part VIII): an enum of the IR like any other, which the host prints
/// as `None` or `Some` of its payload, names its leaves as every enum's (`Some.0`), and sets from `None` or a value of `T`.
pub(crate) struct OptionType;

impl OptionType {
    /// The declaration path of the standard library's `Option`, which every instance's path extends with its arguments.
    const DECLARATION: &'static str = "std::option::Option<";

    /// The payload type `T` when `ty` is an instance `Option<T>` of the standard library's enum; `None` for any other type.
    pub(crate) fn payload(ir: &Ir, ty: &ValueType) -> Option<ValueType> {
        let ValueType::Enum(id) = ty else { return None };
        let data = ir.type_data(*id);
        if data.instance.is_none() || !data.path.starts_with(Self::DECLARATION) {
            return None;
        }
        let ModelTypeKind::Enum { variants, .. } = &data.kind else { return None };
        variants.iter().find_map(|variant| match variant.fields.as_slice() {
            [(_, payload)] => Some(payload.clone()),
            _ => None,
        })
    }

    /// The two variants of the `Option` `ty` as its pin lays them out: the tags of `None` and `Some`, and the leaf name of
    /// `Some`'s payload (`Some.0`, `piperine_plan::CompositeLayout`'s name); `None` for any other type.
    pub(crate) fn variants(ir: &Ir, ty: &ValueType) -> Option<OptionVariants> {
        let ValueType::Enum(id) = ty else { return None };
        let payload = OptionType::payload(ir, ty)?;
        let ModelTypeKind::Enum { variants, .. } = &ir.type_data(*id).kind else { return None };
        let none = variants.iter().find(|variant| variant.fields.is_empty())?.discriminant;
        let some = variants.iter().find(|variant| variant.fields.len() == 1)?;
        Some(OptionVariants { none, some: some.discriminant, payload_leaf: format!("{}.{}", some.name, some.fields[0].0), payload })
    }

    /// The leaves that write `Some` of `value` to the `Option` `ty` whose leaves start with `prefix`, through every `Option` it
    /// nests (`Some(Some(value))` for `Option<Option<f64>>`, §3.2.3): each tag, then the scalar payload. `None` when `ty` is no
    /// `Option`, or when the innermost payload is a composite.
    pub(crate) fn some_leaves(ir: &Ir, ty: &ValueType, prefix: &str, value: LeafInput) -> Option<Vec<(String, LeafInput)>> {
        let variants = OptionType::variants(ir, ty)?;
        let mut leaves = vec![(format!("{prefix}tag"), LeafInput::Number(variants.some as f64))];
        let leaf = format!("{prefix}{}", variants.payload_leaf);
        match OptionType::variants(ir, &variants.payload) {
            Some(_) => leaves.extend(OptionType::some_leaves(ir, &variants.payload, &format!("{leaf}."), value)?),
            None if ir.is_composite_value(&variants.payload) => return None,
            None => leaves.push((leaf, value)),
        }
        Some(leaves)
    }
}

/// The variants of one `Option` as its pin lays them out.
pub(crate) struct OptionVariants {
    /// The tag of `None`.
    pub(crate) none: i128,
    /// The tag of `Some`.
    pub(crate) some: i128,
    /// The leaf name of `Some`'s payload, from the `Option`'s own leaves.
    pub(crate) payload_leaf: String,
    /// The payload type.
    pub(crate) payload: ValueType,
}

/// The four-state `Logic<N>` of the standard library as a host prints it: `N` characters of `0`, `1`, `x` and `z`, the
/// highest level first (§22.1.1). The planes `binary` and `value` give each level its character.
struct LogicCell;

impl LogicCell {
    /// The declaration of the library's four-state value.
    const DECLARATION: &'static str = "std::logic::Logic";

    /// The pattern of the struct `name` declared at `declaration` holding `fields`, when it is the library's `Logic<N>`: two
    /// integer planes called `binary` and `value` of `N` levels. `None` for any other struct, a project's own `Logic<4>`
    /// with the same fields included.
    fn pattern(declaration: &str, name: &str, fields: &[(String, CompositeCell)]) -> Option<String> {
        // an instance's path carries its arguments (`std::logic::Logic<4>`): the declaration is what comes before them
        if declaration.split('<').next() != Some(Self::DECLARATION) {
            return None;
        }
        let levels: u32 = name.strip_prefix("Logic<")?.strip_suffix('>')?.parse().ok()?;
        let [(first, CompositeCell::Scalar(binary)), (second, CompositeCell::Scalar(value))] = fields else { return None };
        let (binary, value) = (Self::limbs(binary)?, Self::limbs(value)?);
        let held = 64 * binary.len().min(value.len());
        if first != "binary" || second != "value" || levels == 0 || levels as usize > held {
            return None;
        }
        let bit = |limbs: &[u64], level: u32| (limbs[level as usize / 64] >> (level % 64)) & 1;
        Some((0..levels).rev().map(|level| match (bit(&binary, level), bit(&value, level)) {
            (1, 0) => '0',
            (1, 1) => '1',
            (0, 0) => 'x',
            _ => 'z',
        }).collect())
    }

    /// The bits of a plane, low limb first: an integer of up to 64 levels or a wide one; `None` for a cell of no integer plane.
    fn limbs(plane: &TableCell) -> Option<Vec<u64>> {
        match plane {
            TableCell::Integer(value) => Some(vec![*value as u64]),
            TableCell::Wide(wide) => Some(wide.limbs.clone()),
            _ => None,
        }
    }
}

/// A tag's value.
struct CompositeTag;

impl CompositeTag {
    /// The tag in `bytes`, little-endian; a 16-byte one is its pattern read as an `i128`, as
    /// [`CompositeTag::shown`] holds a variant's discriminant.
    fn read(bytes: &[u8]) -> i128 {
        let mut word = [0u8; 16];
        word[..bytes.len()].copy_from_slice(bytes);
        u128::from_le_bytes(word) as i128
    }

    /// The discriminant a variant of an enum of `levels` tag levels is matched by: over 64 levels the pattern of its
    /// levels, which the bytes hold (§1.3.7).
    fn shown(discriminant: i128, levels: u32) -> i128 {
        if levels > 64 { TypeVariantData::pattern_of(discriminant, levels) as i128 } else { discriminant }
    }
}

/// A composite value read from a net, a record or a param: the tree of its parts, with the names of
/// its types and of an enum's variant.
#[derive(Debug, Clone, PartialEq)]
pub enum CompositeCell {
    /// A scalar part: `TableCell::Real`, `TableCell::Bool` or `TableCell::Integer`.
    Scalar(TableCell),
    /// A `str` part: the text of the leaf its index selects.
    Text(String),
    /// A struct and its fields.
    Struct {
        /// The source name.
        name: String,
        /// How the fields are written.
        form: TypeFieldsForm,
        /// The fields, in order.
        fields: Vec<(String, CompositeCell)>,
    },
    /// A tuple.
    Tuple(Vec<CompositeCell>),
    /// An array.
    Array(Vec<CompositeCell>),
    /// The variant an enum value is, and its fields.
    Variant {
        /// The enum's name.
        enum_name: String,
        /// The variant's name.
        variant: String,
        /// How the fields are written.
        form: TypeFieldsForm,
        /// The fields, in order.
        fields: Vec<(String, CompositeCell)>,
    },
    /// An `Option`: `None`, or `Some` of a value.
    Option(Option<Box<CompositeCell>>),
}

impl CompositeCell {
    /// Whether `other` is the same value of the same type, every scalar compared as [`TableCell::is_same`] does.
    pub(crate) fn is_same(&self, other: &CompositeCell) -> bool {
        let parts = |a: &[CompositeCell], b: &[CompositeCell]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.is_same(b));
        let fields = |a: &[(String, CompositeCell)], b: &[(String, CompositeCell)]| a.len() == b.len() && a.iter().zip(b).all(|((_, a), (_, b))| a.is_same(b));
        match (self, other) {
            (CompositeCell::Scalar(a), CompositeCell::Scalar(b)) => a.is_same(b),
            (CompositeCell::Struct { fields: a, .. }, CompositeCell::Struct { fields: b, .. }) => fields(a, b),
            (CompositeCell::Tuple(a), CompositeCell::Tuple(b)) | (CompositeCell::Array(a), CompositeCell::Array(b)) => parts(a, b),
            (CompositeCell::Variant { variant: a, fields: a_fields, .. }, CompositeCell::Variant { variant: b, fields: b_fields, .. }) => a == b && fields(a_fields, b_fields),
            (CompositeCell::Option(Some(a)), CompositeCell::Option(Some(b))) => a.is_same(b),
            (CompositeCell::Option(None), CompositeCell::Option(None)) => true,
            _ => false,
        }
    }

    /// The value in the language's literal syntax (`Pair { a: 7, b: true }`, `Wrap(1, 2)`,
    /// `[1, 2, 3]`, `(9, true)`, `Tx::Data { n: 5 }`, `Some(4)`), each scalar written by `scalar`.
    pub fn literal(&self, scalar: &dyn Fn(&TableCell) -> String) -> String {
        match self {
            CompositeCell::Scalar(cell) => scalar(cell),
            CompositeCell::Text(text) => format!("{text:?}"),
            CompositeCell::Struct { name, form, fields } => format!("{name}{}", Self::literal_fields(*form, fields, scalar)),
            CompositeCell::Tuple(parts) => {
                let parts: Vec<String> = parts.iter().map(|part| part.literal(scalar)).collect();
                if parts.len() == 1 { format!("({},)", parts[0]) } else { format!("({})", parts.join(", ")) }
            }
            CompositeCell::Array(parts) => format!("[{}]", parts.iter().map(|part| part.literal(scalar)).collect::<Vec<_>>().join(", ")),
            CompositeCell::Variant { enum_name, variant, form, fields } => format!("{enum_name}::{variant}{}", Self::literal_fields(*form, fields, scalar)),
            CompositeCell::Option(Some(inner)) => format!("Some({})", inner.literal(scalar)),
            CompositeCell::Option(None) => "None".to_string(),
        }
    }

    /// The fields of a struct or variant as the literal writes them after its name.
    fn literal_fields(form: TypeFieldsForm, fields: &[(String, CompositeCell)], scalar: &dyn Fn(&TableCell) -> String) -> String {
        match form {
            TypeFieldsForm::Unit => String::new(),
            TypeFieldsForm::Tuple => format!("({})", fields.iter().map(|(_, part)| part.literal(scalar)).collect::<Vec<_>>().join(", ")),
            TypeFieldsForm::Named => format!(" {{ {} }}", fields.iter().map(|(name, part)| format!("{name}: {}", part.literal(scalar))).collect::<Vec<_>>().join(", ")),
        }
    }

    /// The value as nested JSON (D13): a named struct an object, a tuple, an array and a tuple struct
    /// an array, a payload variant `{"Variant": ..}`, a unit variant its name as a string, `None`
    /// `null` and `Some(x)` `x`, save an `x` that is an `Option` itself, written `{"Some": x}` so `Some(None)` is not `None`;
    /// each scalar written by `scalar` and each name by `string`.
    pub fn json(&self, scalar: &dyn Fn(&TableCell) -> String, string: &dyn Fn(&str) -> String) -> String {
        match self {
            CompositeCell::Scalar(cell) => scalar(cell),
            CompositeCell::Text(text) => string(text),
            CompositeCell::Struct { form, fields, .. } => Self::json_fields(*form, fields, scalar, string),
            CompositeCell::Tuple(parts) | CompositeCell::Array(parts) => format!("[{}]", parts.iter().map(|part| part.json(scalar, string)).collect::<Vec<_>>().join(",")),
            CompositeCell::Variant { variant, form: TypeFieldsForm::Unit, .. } => string(variant),
            CompositeCell::Variant { variant, form, fields, .. } => format!("{{{}:{}}}", string(variant), Self::json_fields(*form, fields, scalar, string)),
            CompositeCell::Option(Some(inner)) if matches!(**inner, CompositeCell::Option(_)) => format!("{{{}:{}}}", string("Some"), inner.json(scalar, string)),
            CompositeCell::Option(Some(inner)) => inner.json(scalar, string),
            CompositeCell::Option(None) => "null".to_string(),
        }
    }

    /// The fields of a struct or variant as an object (named) or an array (positional).
    fn json_fields(form: TypeFieldsForm, fields: &[(String, CompositeCell)], scalar: &dyn Fn(&TableCell) -> String, string: &dyn Fn(&str) -> String) -> String {
        match form {
            TypeFieldsForm::Unit => "{}".to_string(),
            TypeFieldsForm::Tuple => format!("[{}]", fields.iter().map(|(_, part)| part.json(scalar, string)).collect::<Vec<_>>().join(",")),
            TypeFieldsForm::Named => format!("{{{}}}", fields.iter().map(|(name, part)| format!("{}:{}", string(name), part.json(scalar, string))).collect::<Vec<_>>().join(",")),
        }
    }

    /// Every scalar leaf of the value with its dotted path from the value (`p.x`, `0`, `[2]`,
    /// `num[2]`); an enum is a leaf of its own, the variant's name under the empty path, and its
    /// payload leaves are `Variant.field`. An `Option` is an enum: `None` or `Some`, and `Some.0`.
    pub fn leaves(&self) -> Vec<(String, TableCell)> {
        let mut found = Vec::new();
        self.collect("", &mut found);
        found.into_iter().map(|leaf| (leaf.path, leaf.cell)).collect()
    }

    /// Adds to `found` the leaves of this value, named under `prefix`.
    fn collect(&self, prefix: &str, found: &mut Vec<CellLeaf>) {
        let join = |part: &str| LeafPath::join(prefix, part);
        let mut leaf = |cell: TableCell, variant_column: bool| found.push(CellLeaf { path: prefix.to_string(), cell, variant_column });
        match self {
            CompositeCell::Scalar(cell) => leaf(cell.clone(), false),
            CompositeCell::Text(text) => leaf(TableCell::Text(text.clone()), false),
            CompositeCell::Struct { fields, .. } => fields.iter().for_each(|(name, part)| part.collect(&join(name), found)),
            CompositeCell::Tuple(parts) => parts.iter().enumerate().for_each(|(k, part)| part.collect(&join(&k.to_string()), found)),
            CompositeCell::Array(parts) => parts.iter().enumerate().for_each(|(k, part)| part.collect(&format!("{prefix}[{k}]"), found)),
            CompositeCell::Variant { variant, fields, .. } => {
                leaf(TableCell::Text(variant.clone()), true);
                fields.iter().for_each(|(name, part)| part.collect(&join(&format!("{variant}.{name}")), found));
            }
            CompositeCell::Option(inner) => {
                leaf(TableCell::Text(if inner.is_some() { "Some" } else { "None" }.to_string()), true);
                if let Some(inner) = inner {
                    inner.collect(&join("Some.0"), found);
                }
            }
        }
    }

    /// The leaf named `path`, `None` when the value has none. `<path>.tag` names the variant column at `<path>`, as a write of
    /// the tag does.
    pub fn leaf(&self, path: &str) -> Option<TableCell> {
        let mut found = Vec::new();
        self.collect("", &mut found);
        let column = LeafPath::tag_column(path);
        let exact = found.iter().position(|leaf| leaf.path == path);
        let at = exact.or_else(|| found.iter().position(|leaf| leaf.variant_column && column == Some(leaf.path.as_str())))?;
        Some(found.swap_remove(at).cell)
    }
}

/// The part of the bytes of an array that the subscripts leading a leaf path name: of `[5]` of 2^32 elements, the bytes
/// of that element and no other.
pub(crate) struct ArrayPart<'s> {
    /// Where the part starts in the bytes of the whole value.
    pub(crate) offset: usize,
    /// What the part holds: the whole shape, or each array the path subscripts down to an array of its one element.
    pub(crate) shape: Cow<'s, CellShape>,
    /// The leaf within the part, every subscript taken now `[0]`.
    pub(crate) leaf: Option<String>,
}

impl<'s> ArrayPart<'s> {
    /// The part of a value of `shape` that `leaf` names: the whole of it for no leaf, and for one that subscripts no array.
    pub(crate) fn of(shape: &'s CellShape, leaf: Option<&str>) -> ArrayPart<'s> {
        let Some(path) = leaf else { return ArrayPart { offset: 0, shape: Cow::Borrowed(shape), leaf: None } };
        let (offset, shape, rest) = ArrayPart::subscripted(shape, path);
        ArrayPart { offset, shape, leaf: Some(rest) }
    }

    /// The offset, shape and remaining path of `path` in `shape`.
    fn subscripted(shape: &'s CellShape, path: &str) -> (usize, Cow<'s, CellShape>, String) {
        if let CellShape::Array(element, length) = shape
            && let Some((index, rest)) = CellShape::subscript(path)
            && index < *length
        {
            let (offset, part, rest) = ArrayPart::subscripted(element, rest);
            let narrowed = match part {
                Cow::Borrowed(_) if *length == 1 => Cow::Borrowed(shape),
                part => Cow::Owned(CellShape::Array(Box::new(part.into_owned()), 1)),
            };
            return (index * element.width() + offset, narrowed, format!("[0]{rest}"));
        }
        (0, Cow::Borrowed(shape), path.to_string())
    }

    /// The bytes of the part among `whole`, the bytes of the whole value; `None` when `whole` ends before it.
    pub(crate) fn within<'b>(&self, whole: &'b [u8]) -> Option<&'b [u8]> {
        whole.get(self.offset..self.offset.checked_add(self.shape.width())?)
    }

    /// The place of the part among the bytes of the whole value.
    pub(crate) fn range(&self) -> std::ops::Range<u64> {
        self.offset as u64..(self.offset + self.shape.width()) as u64
    }
}

/// One leaf of a value.
struct CellLeaf {
    /// Its dotted path from the value.
    path: String,
    /// What it holds.
    cell: TableCell,
    /// Whether it is the variant column of an enum or an `Option`.
    variant_column: bool,
}

/// The dotted names of the leaves of a composite value.
struct LeafPath;

impl LeafPath {
    /// `part` under `prefix`, either of which may be empty.
    fn join(prefix: &str, part: &str) -> String {
        match (prefix.is_empty(), part.is_empty()) {
            (true, _) => part.to_string(),
            (false, true) => prefix.to_string(),
            (false, false) => format!("{prefix}.{part}"),
        }
    }

    /// The path of the variant column a tag leaf `path` belongs to: `st` of `st.tag`, the value itself of `tag`; `None` for a
    /// path that is no tag.
    fn tag_column(path: &str) -> Option<&str> {
        if path == "tag" { Some("") } else { path.strip_suffix(".tag") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shape holding the bytes of `Pair { a: u8, b: bool }` and an enum `Tx { Idle, Data { n: u3 } }`.
    struct Shapes;

    impl Shapes {
        fn pair() -> CellShape {
            CellShape::Struct {
                name: "Pair".into(),
                declaration: "Pair".into(),
                form: TypeFieldsForm::Named,
                fields: vec![("a".into(), CellShape::Scalar(ValueType::UnsignedInteger(8))), ("b".into(), CellShape::Scalar(ValueType::Bool))],
            }
        }

        fn transmit_shape() -> CellShape {
            CellShape::Enum {
                name: "Tx".into(),
                tag_width: 1,
                apart: false,
                variants: vec![
                    VariantShape { name: "Idle".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] },
                    VariantShape { name: "Data".into(), discriminant: 1, form: TypeFieldsForm::Named, fields: vec![("n".into(), CellShape::Scalar(ValueType::UnsignedInteger(3)))] },
                ],
            }
        }

        fn text(cell: &TableCell) -> String {
            match cell {
                TableCell::Real(v) => v.to_string(),
                TableCell::Bool(v) => v.to_string(),
                TableCell::Integer(v) => v.to_string(),
                TableCell::Float(v) => v.text(),
                TableCell::Wide(v) => v.text(),
                TableCell::Text(v) => v.clone(),
                TableCell::Composite(_) => "composite".into(),
                TableCell::Absent => "absent".into(),
            }
        }
    }

    #[test]
    fn an_element_of_a_huge_array_is_found_by_its_subscript_and_is_its_bytes_alone() {
        // 2^40 elements of 2 bytes: element 5 lies at byte 10 and is 2 bytes long. Listing the leaves of every element
        // would not end, so each answer here is counted from the subscript
        let element = CellShape::Scalar(ValueType::UnsignedInteger(16));
        let shape = CellShape::Array(Box::new(element.clone()), 1 << 40);
        assert!(shape.can_hold_leaf("[5]") && !shape.can_hold_leaf("[1099511627776]") && !shape.can_hold_leaf("[5].a"));
        assert_eq!(shape.leaf_type("[5]"), Some(ValueType::UnsignedInteger(16)));
        let part = ArrayPart::of(&shape, Some("[5]"));
        assert_eq!((part.range(), part.leaf.as_deref()), (10..12, Some("[0]")));
        assert_eq!(*part.shape, CellShape::Array(Box::new(element.clone()), 1));
        // of an array of arrays, `[r][c]` is one element: 3 rows in, 4 across of 8, is element 28
        let rows = CellShape::Array(Box::new(CellShape::Array(Box::new(element), 8)), 1 << 30);
        assert_eq!(ArrayPart::of(&rows, Some("[3][4]")).range(), 56..58);
    }

    #[test]
    fn a_struct_reads_its_fields_and_prints_as_a_literal() {
        let TableCell::Composite(value) = Shapes::pair().decode(&[7, 1]).expect("decodes") else { panic!("a composite") };
        assert_eq!(value.literal(&Shapes::text), "Pair { a: 7, b: true }");
        assert_eq!(value.leaves().iter().map(|(n, c)| format!("{n}={}", Shapes::text(c))).collect::<Vec<_>>(), ["a=7", "b=true"]);
        assert_eq!(value.leaf("b"), Some(TableCell::Bool(true)));
        assert_eq!(value.leaf("zz"), None);
        let TableCell::Composite(zero) = Shapes::pair().decode(&[0, 0]).expect("decodes") else { panic!("a composite") };
        assert_eq!(zero.literal(&Shapes::text), "Pair { a: 0, b: false }", "all-zero bytes are a value, not an unknown");
    }

    #[test]
    fn an_enum_reads_its_variant_name_and_a_tag_no_variant_names_is_a_failure() {
        let TableCell::Composite(value) = Shapes::transmit_shape().decode(&[1, 5]).expect("decodes") else { panic!("a composite") };
        assert_eq!(value.literal(&Shapes::text), "Tx::Data { n: 5 }");
        assert_eq!(value.leaves().iter().map(|(n, c)| format!("{n}={}", Shapes::text(c))).collect::<Vec<_>>(), ["=Data", "Data.n=5"]);
        assert_eq!(value.json(&Shapes::text, &|s| format!("\"{s}\"")), "{\"Data\":{\"n\":5}}");
        assert!(Shapes::transmit_shape().decode(&[2, 0]).is_err(), "tag 2 names no variant: a failure, never a guess");
        let units = CellShape::Enum {
            name: "Mode".into(),
            tag_width: 1,
            apart: false,
            variants: vec![VariantShape { name: "Off".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] }, VariantShape { name: "Run".into(), discriminant: 2, form: TypeFieldsForm::Unit, fields: vec![] }],
        };
        assert_eq!(units.decode(&[2]).expect("decodes"), TableCell::Text("Run".into()), "an enum with no payload reads as its variant's name");
    }

    #[test]
    fn an_enum_without_repr_reads_each_variant_at_its_own_offsets() {
        // ABI §1.7: `enum R { A { n: u8 }, B { m: u8 } }` without `Repr` is the tag, `A.n` at 1 and `B.m` at 2: three bytes
        let field = |name: &str| vec![(name.to_string(), CellShape::Scalar(ValueType::UnsignedInteger(8)))];
        let shape = CellShape::Enum {
            name: "R".into(),
            tag_width: 1,
            apart: true,
            variants: vec![
                VariantShape { name: "A".into(), discriminant: 0, form: TypeFieldsForm::Named, fields: field("n") },
                VariantShape { name: "B".into(), discriminant: 1, form: TypeFieldsForm::Named, fields: field("m") },
            ],
        };
        assert_eq!(shape.width(), 3);
        let TableCell::Composite(value) = shape.decode(&[1, 0, 7]).expect("decodes") else { panic!("a composite") };
        assert_eq!(value.leaves().iter().map(|(n, c)| format!("{n}={}", Shapes::text(c))).collect::<Vec<_>>(), ["=B", "B.m=7"]);
    }

    #[test]
    fn a_hand_written_layout_reads_as_the_levels_of_its_encode() {
        // Part VIII, the hand-written `Repr`: a one-hot of ten levels is two bytes, 0x0204 is levels 2 and 9, in a tuple after a byte
        let shape = CellShape::Tuple(vec![CellShape::Scalar(ValueType::UnsignedInteger(8)), CellShape::Levels(10)]);
        assert_eq!(shape.width(), 3);
        let TableCell::Composite(value) = shape.decode(&[7, 0x04, 0x02]).expect("decodes") else { panic!("a composite") };
        assert_eq!(value.literal(&Shapes::text), "(7, [false, false, true, false, false, false, false, false, false, true])");
        assert_eq!(value.leaf("1[9]"), Some(TableCell::Bool(true)));
        assert!(shape.can_hold_leaf("1[0]") && !shape.can_hold_leaf("1[10]") && !shape.can_hold_leaf("1.a"));
    }

    #[test]
    fn a_shape_holds_the_payload_leaf_of_a_variant_the_value_does_not_hold() {
        let TableCell::Composite(idle) = Shapes::transmit_shape().decode(&[0, 0]).expect("decodes") else { panic!("a composite") };
        assert_eq!(idle.leaf("Data.n"), None, "the value holds Idle");
        assert!(Shapes::transmit_shape().can_hold_leaf("Data.n"), "the shape holds the leaf of Data");
        assert!(!Shapes::transmit_shape().can_hold_leaf("Data.m"), "no variant has an `m`");
        assert!(Shapes::pair().can_hold_leaf("b") && !Shapes::pair().can_hold_leaf("c"));
    }

    #[test]
    fn an_option_names_its_leaves_as_every_enum_does_and_reads_its_tag_by_either_name() {
        // Part VIII, the leaves of a composite: the variant column is the value's path and the payload `Some.0`; `tag` names
        // the column too, as the write of the tag does
        let shape = CellShape::Option(Box::new(CellShape::Scalar(ValueType::UnsignedInteger(8))));
        let TableCell::Composite(value) = shape.decode(&[1, 4]).expect("decodes") else { panic!("a composite") };
        assert_eq!(value.leaves().iter().map(|(n, c)| format!("{n}={}", Shapes::text(c))).collect::<Vec<_>>(), ["=Some", "Some.0=4"]);
        assert_eq!(value.leaf("tag"), Some(TableCell::Text("Some".into())));
        assert!(shape.can_hold_leaf("tag") && shape.can_hold_leaf("Some.0") && !shape.can_hold_leaf("value") && !shape.can_hold_leaf("some"));
        assert_eq!(shape.tag_variants("tag"), Some(vec![(0, "None".to_string()), (1, "Some".to_string())]));
        assert_eq!(Shapes::transmit_shape().tag_variants("tag"), Some(vec![(0, "Idle".to_string()), (1, "Data".to_string())]));
        assert_eq!(Shapes::transmit_shape().tag_variants("Data.n"), None);
        assert!(shape.decode(&[2, 4]).is_err(), "a tag that names no variant is no value");
    }

    #[test]
    fn json_keeps_some_of_none_apart_from_none() {
        // JSON Lines: `None` is `null` and `Some(x)` is `x`, save an `x` that is an `Option` itself, `{"Some": x}`
        let byte = CellShape::Scalar(ValueType::UnsignedInteger(8));
        let twice = CellShape::Option(Box::new(CellShape::Option(Box::new(byte.clone()))));
        let thrice = CellShape::Option(Box::new(twice.clone()));
        let json = |shape: &CellShape, bytes: &[u8]| {
            let TableCell::Composite(value) = shape.decode(bytes).expect("decodes") else { panic!("a composite") };
            value.json(&Shapes::text, &|name| format!("\"{name}\""))
        };
        assert_eq!(json(&twice, &[0, 0, 0]), "null");
        assert_eq!(json(&twice, &[1, 0, 0]), "{\"Some\":null}");
        assert_eq!(json(&twice, &[1, 1, 5]), "{\"Some\":5}");
        assert_eq!(json(&thrice, &[1, 1, 0, 0]), "{\"Some\":{\"Some\":null}}");
    }

}
