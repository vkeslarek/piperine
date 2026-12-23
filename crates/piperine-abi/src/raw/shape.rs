//! The shape of ABI §3: the complete, immutable description of an instance, and the layout that describes bytes.

use super::{List, Str, leaf};
use super::{
    RawContinuousPin, RawCrossing, RawDiscretePin, RawEventPin, RawFunction, RawLimit, RawOperatingPointVariable, RawReaction,
    RawSmallSignalSource, RawTerm, RawTrace,
};

// listing shape
/// The complete, immutable description of an instance (ABI §3): the specification's `Shape`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawShape<'a> {
    /// The size of this descriptor in bytes.
    pub size: u32,
    /// The continuous pin table.
    pub continuous_pins: List<'a, RawContinuousPin<'a>>,
    /// The discrete pin table.
    pub discrete_pins: List<'a, RawDiscretePin<'a>>,
    /// The event pin table.
    pub event_pins: List<'a, RawEventPin<'a>>,
    /// The term table.
    pub terms: List<'a, RawTerm<'a>>,
    /// The limit table.
    pub limits: List<'a, RawLimit<'a>>,
    /// The small-signal source table.
    pub small_signal_sources: List<'a, RawSmallSignalSource<'a>>,
    /// The crossing table.
    pub crossings: List<'a, RawCrossing<'a>>,
    /// The operating-point variable table.
    pub operating_point_variables: List<'a, RawOperatingPointVariable<'a>>,
    /// The trace table.
    pub traces: List<'a, RawTrace<'a>>,
    /// The function table.
    pub functions: List<'a, RawFunction<'a>>,
    /// The reaction table.
    pub reactions: List<'a, RawReaction<'a>>,
}
// end listing

impl RawShape<'_> {
    /// A shape with every table empty.
    pub fn empty() -> RawShape<'static> {
        RawShape {
            size: size_of::<RawShape>() as u32,
            continuous_pins: List::empty(),
            discrete_pins: List::empty(),
            event_pins: List::empty(),
            terms: List::empty(),
            limits: List::empty(),
            small_signal_sources: List::empty(),
            crossings: List::empty(),
            operating_point_variables: List::empty(),
            traces: List::empty(),
            functions: List::empty(),
            reactions: List::empty(),
        }
    }
}

/// The only description of bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ShapeLayout<'a> {
    /// Size of the value in bytes.
    pub size: u32,
    /// Required alignment in bytes.
    pub align: u32,
    /// Scalar leaves and arrays within the value.
    pub fields: List<'a, ShapeField<'a>>,
}

/// One scalar leaf, or an array of them, inside a layout.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ShapeField<'a> {
    /// Name of the leaf or array.
    pub name: Str<'a>,
    /// A `leaf::*` constant, little-endian.
    pub leaf: u32,
    /// Byte offset from the start of the value.
    pub offset: u32,
    /// Array length.
    pub count: u32,
}

impl ShapeLayout<'_> {
    /// P4: equal size and alignment and, per field, equal leaf, offset and count. Names do not
    /// count.
    pub fn equals(&self, other: &ShapeLayout) -> bool {
        self.size == other.size
            && self.align == other.align
            && self.fields.len() == other.fields.len()
            && self.fields.iter().zip(other.fields.iter()).all(|(x, y)| {
                x.leaf == y.leaf && x.offset == y.offset && x.count == y.count
            })
    }
}

impl ShapeField<'_> {
    /// The size in bytes of a `leaf::*` constant; `None` for an unknown one.
    pub fn leaf_size(constant: u32) -> Option<usize> {
        match constant {
            leaf::BOOL | leaf::U8 | leaf::I8 | leaf::TEXT => Some(1),
            leaf::U16 | leaf::I16 => Some(2),
            leaf::U32 | leaf::I32 | leaf::F32 | leaf::TEXT_INDEX => Some(4),
            leaf::U64 | leaf::I64 | leaf::F64 => Some(8),
            _ => None,
        }
    }
}
