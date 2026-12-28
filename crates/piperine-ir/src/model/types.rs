//! Value types, the type table, and the constants of a type.

use serde::{Deserialize, Serialize};

use crate::ids::{AggregateId, WideId, FunctionId, IrTypeId};
use crate::real::IrReal;
use crate::model::{GenericInstance, IrOrigin};

/// The type of an IR value, including references to source-defined types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueType {
    /// An IEEE 754 binary64 value.
    F64,
    /// A Boolean value.
    Bool,
    /// The unit value.
    Unit,
    /// A function value with parameter types and a result type.
    Fn(Vec<ValueType>, Box<ValueType>),
    /// `UnsignedInteger<N>` (`uN`): `N` bits, arithmetic modulo `2^N`.
    UnsignedInteger(u32),
    /// `Integer<N>` (`iN`): `N` bits, two's complement, arithmetic modulo `2^N`.
    Integer(u32),
    /// A tuple `(A, B, ..)`: its fields, lowest first.
    Tuple(Vec<ValueType>),
    /// An array `[T; N]`: the element type and the length.
    Array(Box<ValueType>, u64),
    /// A source struct, named by its entry of the type arena.
    Struct(IrTypeId),
    /// A source enum, named by its entry of the type arena.
    Enum(IrTypeId),
    /// `f32` (`Float<32>`): IEEE 754 binary32, computed as Rust's `f32`.
    F32,
    /// `f16` (`Float<16>`): IEEE 754 binary16, correctly rounded.
    F16,
    /// `f128` (`Float<128>`): IEEE 754 binary128, correctly rounded.
    F128,
    /// A `str` chosen at run time: the index of a text in the design's text table (`Ir::text`), held as a `u32`.
    /// Index 0 is the empty text, the default.
    Text,
}

/// How the fields of a struct or a variant are written in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypeFieldsForm {
    /// `{ x: f64, y: f64 }`: the fields have names.
    Named,
    /// `(f64, f64)`: the fields are numbered, `0`, `1`, ...
    Tuple,
    /// No fields.
    Unit,
}

/// The traits of Appendix H.8 a source type derives, one flag each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Derives {
    /// Whether the type derives `Clone`.
    pub clone: bool,
    /// Whether the type derives `Copy`.
    pub copy: bool,
    /// Whether the type derives `PartialEq`.
    pub partial_eq: bool,
    /// Whether the type derives `Eq`.
    pub eq: bool,
    /// Whether the type derives `PartialOrd`.
    pub partial_ord: bool,
    /// Whether the type derives `Ord`.
    pub ord: bool,
    /// Whether the type derives `Default`.
    pub default: bool,
    /// Whether the type derives `Debug`.
    pub debug: bool,
    /// Whether the type derives `Hash`.
    pub hash: bool,
    /// `Repr` (§2): the type crosses the device ABI.
    pub repr: bool,
}

/// One source struct or enum: its name, where it was written, and its fields or variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeData {
    /// The bare name, `Pair`.
    pub name: String,
    /// The path of the declaration in the source, `bus::Pair`; `std::logic::Logic` for one the standard library declares.
    pub path: String,
    /// The source position of the declaration.
    pub origin: IrOrigin,
    /// The struct or enum shape of the type.
    pub kind: ModelTypeKind,
    /// The traits the type derives.
    pub derives: Derives,
    /// The generic item this type is one instantiation of (`Pair<f64>`); `None` for a type as
    /// written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<GenericInstance>,
    /// How the type crosses the device ABI: derived from its fields (§2) or written by the author.
    #[serde(default, skip_serializing_if = "ReprForm::is_derived")]
    pub repr: ReprForm,
}

/// Where the layout of a type that implements `Repr` comes from (§2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ReprForm {
    /// `#[derive(Repr)]`: the layout follows the fields.
    #[default]
    Derived,
    /// `impl Repr for T`: `width` levels, written to levels by the function `encode` (the type to
    /// `[bool; width]`) and read back by `decode` (`[bool; width]` to an enum whose variant `present` holds the type as its
    /// one field, and whose other variants say the levels name no value: the source's `Option` of the type).
    HandWritten {
        /// The number of Boolean levels in the representation.
        width: u32,
        /// The function converting the type to its levels.
        encode: FunctionId,
        /// The function decoding levels into an optional value of the type.
        decode: FunctionId,
        /// The variant of `decode`'s result that holds the value.
        present: u32,
    },
}

impl ReprForm {
    /// Whether the layout is derived, which serde leaves unwritten.
    pub fn is_derived(&self) -> bool {
        matches!(self, ReprForm::Derived)
    }
}

/// The shape of a source type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModelTypeKind {
    /// A struct and its fields, named or numbered (the names of a tuple struct are `0`, `1`, ..).
    Struct {
        /// How the struct's fields are written.
        form: TypeFieldsForm,
        /// Field names and types in declaration order; tuple field names are indices.
        fields: Vec<(String, ValueType)>,
    },
    /// An enum: the width of its tag in levels (§2 rule 5) and its variants.
    Enum {
        /// The width of the variant tag in Boolean levels.
        tag_levels: u32,
        /// The variants in declaration order.
        variants: Vec<TypeVariantData>,
    },
}

/// One variant of an enum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeVariantData {
    /// The variant's declared name.
    pub name: String,
    /// The tag value of the variant (§1.3.7).
    pub discriminant: i128,
    /// How the variant's fields are written.
    pub form: TypeFieldsForm,
    /// Field names and types in declaration order; tuple field names are indices.
    pub fields: Vec<(String, ValueType)>,
}

/// The names a type arena gives its structs and enums: what spells a value type as the source writes it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TypeNames<'a> {
    types: &'a [TypeData],
}

impl<'a> TypeNames<'a> {
    /// The names of the arena `types`.
    pub(crate) fn of(types: &'a [TypeData]) -> TypeNames<'a> {
        TypeNames { types }
    }

    /// `value_type` as the source writes it: `f64`, `u8`, `Gains` for a struct (its bare name), `[f64; 3]`,
    /// `(u8, bool)`. A type the source cannot write is spelt as `Display` spells it.
    pub(crate) fn written(&self, value_type: &ValueType) -> String {
        match value_type {
            ValueType::Tuple(parts) => {
                let parts: Vec<String> = parts.iter().map(|part| self.written(part)).collect();
                if parts.len() == 1 { format!("({},)", parts[0]) } else { format!("({})", parts.join(", ")) }
            }
            ValueType::Array(element, length) => format!("[{}; {length}]", self.written(element)),
            ValueType::Struct(id) | ValueType::Enum(id) => self.types[id.index()].name.clone(),
            other => other.to_string(),
        }
    }
}

impl TypeVariantData {
    /// The pattern a tag of `tag_levels` levels keeps for `discriminant`: its low `tag_levels` bits, so that a negative one
    /// is read modulo `2^N` (§1.3.7).
    pub fn pattern_of(discriminant: i128, tag_levels: u32) -> u128 {
        let bits = discriminant as u128;
        if tag_levels >= u128::BITS { bits } else { bits & ((1u128 << tag_levels) - 1) }
    }
}

impl ValueType {
    /// Whether this is a tuple, an array or a struct: a value of parts, which a
    /// param or a pin holds as bytes rather than as one scalar. An enum is not counted (its
    /// params belong to `params-and-io`).
    pub fn is_composite(&self) -> bool {
        matches!(self, ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_))
    }

    /// Whether this is `UnsignedInteger<N>` or `Integer<N>`.
    pub fn is_integer(&self) -> bool {
        matches!(self, ValueType::UnsignedInteger(_) | ValueType::Integer(_))
    }

    /// Whether this is a float of any width: `f64`, `f32`, `f16` or `f128`.
    pub fn is_float(&self) -> bool {
        matches!(self, ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128)
    }

    /// Whether this is a float of a width other than `f64`.
    pub fn is_other_float(&self) -> bool {
        matches!(self, ValueType::F32 | ValueType::F16 | ValueType::F128)
    }

    /// The width of a float in bits (16, 32, 64, 128), `None` for any other type.
    pub fn float_width(&self) -> Option<u32> {
        match self {
            ValueType::F16 => Some(16),
            ValueType::F32 => Some(32),
            ValueType::F64 => Some(64),
            ValueType::F128 => Some(128),
            _ => None,
        }
    }

    /// Whether this is an integer type wider than 64 bits, the one form `TypeConstant::Wide` holds.
    pub fn is_wide_integer(&self) -> bool {
        matches!(self, ValueType::UnsignedInteger(n) | ValueType::Integer(n) if *n > 64)
    }

    /// The range of an integer type of width 1 through 64; `None` for other types or widths.
    pub fn integer_range(&self) -> Option<(i128, i128)> {
        match *self {
            ValueType::UnsignedInteger(n) if (1..=64).contains(&n) => Some((0, (1i128 << n) - 1)),
            ValueType::Integer(n) if (1..=64).contains(&n) => Some((-(1i128 << (n - 1)), (1i128 << (n - 1)) - 1)),
            _ => None,
        }
    }
}

/// A constant used to initialize a parameter or carrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TypeConstant {
    /// A binary64 real constant.
    Real(IrReal),
    /// A Boolean constant.
    Bool(bool),
    /// An integer; its width and sign are the type of the param or carrier it initializes. For a type with a
    /// hand-written `Repr` it is the levels word: level `k` is bit `k`.
    Integer(i128),
    /// A composite value (a tuple, an array, a struct, an enum variant): an entry of
    /// the arena of composite constants. The handle keeps `TypeConstant` `Copy`.
    Aggregate(AggregateId),
    /// A float of a width other than `f64` (`f32`, `f16`, `f128`): its IEEE 754 bit pattern, read by the type
    /// of the param or carrier it initializes, as `Integer` is.
    FloatBits(u128),
    /// An integer of an integer type wider than 64 bits: an entry of the arena of wide constants.
    Wide(WideId),
}

/// One constant of an integer type wider than 64 bits: its two's complement value at the type's
/// width, as `ceil(N/64)` little-endian `u64` limbs (low limb first), canonical when no bit past
/// the width is set (an `Integer<N>` sign-extends to the limb boundary).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WideData {
    /// The limbs, low limb first.
    pub limbs: Vec<u64>,
}

/// One composite constant: its type and its parts in declaration order (§1.5.25). A part is
/// itself a `TypeConstant`, so aggregates nest through `TypeConstant::Aggregate`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AggregateData {
    /// The type of the value: a tuple, an array, a struct or an enum.
    pub value_type: ValueType,
    /// The variant of an enum value; `None` for every other type.
    pub variant: Option<u32>,
    /// The fields, the elements, or the fields of the variant.
    pub parts: Vec<TypeConstant>,
}

/// Which payloads of the type arena are held indirectly (R-4): a field of a variant of an enum whose type reaches that enum.
/// The enum over the leaves of a closure that captures a value of its own group holds itself in the environment of a leaf;
/// the field that does is indirect (a transpiled design holds it behind an `Rc`), and no other field is. The rule reads the
/// types alone, so it covers every enum that reaches itself the same way.
pub struct TypeReach<'t> {
    /// The type arena.
    types: &'t [TypeData],
}

impl<'t> TypeReach<'t> {
    /// The rule over the arena `types`.
    pub fn new(types: &'t [TypeData]) -> Self {
        TypeReach { types }
    }

    /// Whether a field of type `field` of a variant of the enum `owner` is held indirectly: its type reaches `owner`.
    pub fn is_indirect(&self, owner: IrTypeId, field: &ValueType) -> bool {
        matches!(self.types.get(owner.index()).map(|data| &data.kind), Some(ModelTypeKind::Enum { .. })) && self.reaches(field, owner)
    }

    /// Whether a value of `ty` holds a value of `target`: itself, or through the parts of tuples and arrays and the
    /// fields of structs and of the variants of enums.
    pub fn reaches(&self, ty: &ValueType, target: IrTypeId) -> bool {
        let mut visited = std::collections::BTreeSet::new();
        let mut stack = vec![ty.clone()];
        while let Some(next) = stack.pop() {
            match next {
                ValueType::Struct(id) | ValueType::Enum(id) if id == target => return true,
                ValueType::Struct(id) | ValueType::Enum(id) => {
                    if visited.insert(id.index()) && let Some(data) = self.types.get(id.index()) {
                        stack.extend(data.kind.field_types());
                    }
                }
                ValueType::Tuple(parts) => stack.extend(parts),
                ValueType::Array(element, _) => stack.push(*element),
                _ => {}
            }
        }
        false
    }
}

impl ModelTypeKind {
    /// The types of the fields of a struct, or of every variant of an enum, in order.
    pub fn field_types(&self) -> Vec<ValueType> {
        match self {
            ModelTypeKind::Struct { fields, .. } => fields.iter().map(|(_, value_type)| value_type.clone()).collect(),
            ModelTypeKind::Enum { variants, .. } => variants.iter().flat_map(|variant| variant.fields.iter().map(|(_, value_type)| value_type.clone())).collect(),
        }
    }
}
