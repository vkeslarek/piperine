//! The shape of abi.md §3: the complete, immutable description of an instance.

use super::{Bytes, List, Str, leaf};
use crate::validate::{Access, CellBytes, Validator};

// ─── The shape ──────────────────────────────────────────────────────────────

/// The complete, immutable description of an instance.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawShape<'a> {
    /// Size of this descriptor in bytes.
    pub size: u32,
    /// Nets visible to the instance.
    pub pins: List<'a, Pin<'a>>,
    /// Analog contributions to rows.
    pub terms: List<'a, ShapeTerm<'a>>,
    /// Held inputs to analog evaluation.
    pub inputs: List<'a, Input<'a>>,
    /// Analog outputs that enter no row.
    pub watches: List<'a, Watch<'a>>,
    /// Pure functions evaluated by the solver.
    pub functions: List<'a, ShapeFunction<'a>>,
    /// Reactions triggered by events.
    pub reactions: List<'a, ShapeReaction<'a>>,
}

/// A net seen from the instance (abi.md §3.1).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Pin<'a> {
    /// Name of the net as seen by the instance.
    pub name: Str<'a>,
    /// `"file:line:col"` of the source item.
    pub origin: Str<'a>,
    /// `kind::CONTINUOUS | DISCRETE | EVENT`.
    pub kind: u32,
    /// `role::PORT | PARAM | GLOBAL | PRIVATE`.
    pub role: u32,
    /// Role `GLOBAL`: a `global::*` constant.
    pub global: u32,
    /// `pin_flag::*` bits.
    pub flags: u32,
    /// `CONTINUOUS`: one `F64`. `EVENT`: empty.
    pub layout: ShapeLayout<'a>,
    /// Unit of the pin's value.
    pub unit: Str<'a>,
    /// `HAS_INIT`: the first commit at (0,0), a `PARAM`'s default, or Newton's start.
    pub initial_value: Bytes<'a>,
    /// `HAS_CHECK`: a discrete `BOOL` pin that must be true for a host write to be accepted.
    pub check: u32,
    /// `CONTINUOUS`: tolerance of the unknown, of its row; 0 = session default.
    pub abstol: [f64; 2],
    /// `DISCRETE`: 0 is one carrier (every pin before arrays of carriers); `>= 1` makes this an array
    /// pin of `count` elements, each of `layout` (abi.md §3.1, appended in place at `MINOR` 0).
    pub count: u64,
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
            leaf::BOOL | leaf::U8 | leaf::I8 => Some(1),
            leaf::U16 | leaf::I16 => Some(2),
            leaf::U32 | leaf::I32 | leaf::F32 => Some(4),
            leaf::U64 | leaf::I64 | leaf::F64 => Some(8),
            _ => None,
        }
    }
}

/// A real value added to a row through an operator.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ShapeTerm<'a> {
    /// Name of the contribution.
    pub name: Str<'a>,
    /// `"file:line:col"` of the source item.
    pub origin: Str<'a>,
    /// `op::FLOW | DDT | DELAY`.
    pub op: u32,
    /// A continuous pin, or `GROUND`.
    pub plus: u32,
    /// A continuous pin, or `GROUND`, on the negative side of the contribution.
    pub minus: u32,
    /// `DDT` state tolerance: a discrete `F64` pin of this instance, or `DEFAULT`.
    pub abstol: u32,
    /// `DELAY` bound: a discrete `F64` pin of this instance, or `DEFAULT`.
    pub max: u32,
}

/// A held input (abi.md §4.2).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    /// Name of the held input.
    pub name: Str<'a>,
    /// `"file:line:col"` of the source item.
    pub origin: Str<'a>,
    /// `input::LIMIT | NOISE | STIM`.
    pub kind: u32,
}

/// An analog output that enters no row (abi.md §4.3).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Watch<'a> {
    /// Name of the output.
    pub name: Str<'a>,
    /// `"file:line:col"` of the source item.
    pub origin: Str<'a>,
    /// `watch::VAR | CROSS | CAP | TRACE`.
    pub kind: u32,
    /// `VAR`, `TRACE` (`CROSS`, `CAP`: one `F64`).
    pub layout: ShapeLayout<'a>,
    /// `CROSS`: the event pin it fires.
    pub event: u32,
    /// Tolerance pins, or `DEFAULT`.
    pub ttol: u32,
    /// Expression tolerance pin, or `DEFAULT`.
    pub etol: u32,
}

/// The address of one thing a function or reaction reads or writes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeCell {
    /// `cell::PIN | TERM | INPUT | WATCH | AMBIENT`.
    pub kind: u32,
    /// The entry's index; for `AMBIENT`, an `ambient::*` constant.
    pub index: u32,
    /// A `part::*` constant.
    pub part: u32,
}

/// `d(writes[write], the F64 at byte to) / d(reads[read], the F64 at byte at)`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partial {
    /// Index into the function's writes.
    pub write: u32,
    /// Byte offset of the output `F64` within that write.
    pub to: u32,
    /// Index into the function's reads.
    pub read: u32,
    /// Byte offset of the input `F64` within that read.
    pub at: u32,
}

/// Pure code with declared reads and writes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ShapeFunction<'a> {
    /// Name of the function.
    pub name: Str<'a>,
    /// `"file:line:col"` of the source item.
    pub origin: Str<'a>,
    /// `fn_flag::*` bits.
    pub flags: u32,
    /// Cells read by the function, in frame input order.
    pub reads: List<'a, ShapeCell>,
    /// Cells written by the function, in frame output order.
    pub writes: List<'a, ShapeCell>,
    /// Declared derivatives, in Jacobian order.
    pub partials: List<'a, Partial>,
    /// Empty, or one entry per `reads` entry: the element of an array pin that read names, or [`WHOLE`]
    /// (abi.md §3, arrays of carriers). A read of a non-array pin carries 0.
    pub elements: List<'a, u64>,
}

/// Code run once at an instant when an event pin it listens to fires.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ShapeReaction<'a> {
    /// Name of the reaction.
    pub name: Str<'a>,
    /// `"file:line:col"` of the source item.
    pub origin: Str<'a>,
    /// `reaction_flag::*` bits.
    pub flags: u32,
    /// Event pins.
    pub on: List<'a, u32>,
    /// Cells read by the reaction, in frame input order.
    pub reads: List<'a, ShapeCell>,
    /// Declared writes available to the reaction's commits.
    pub writes: List<'a, ShapeStatement>,
    /// Empty, or one entry per `reads` entry: the element of an array pin that read names, or [`WHOLE`]
    /// (abi.md §3, arrays of carriers). A read of a non-array pin carries 0.
    pub elements: List<'a, u64>,
}

/// One declared write of a reaction.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ShapeStatement {
    /// Index of the pin written by the statement.
    pub pin: u32,
    /// Byte offset of the declared write within the pin's value.
    pub offset: u32,
    /// Length of the declared write in bytes.
    pub len: u32,
    /// `statement_flag::*` bits.
    pub flags: u32,
    /// `LATER`: every delay is at least this, in seconds.
    pub min_after: f64,
}

impl RawShape<'_> {
    /// The byte length of each cell of `cells` under `access`, from the shape
    /// entry that lists them: what a frame's buffer for that cell holds. `None`
    /// when a cell breaks a rule `Validator::validate` checks.
    pub fn cell_lens(&self, cells: &List<ShapeCell>, access: Access) -> Option<Vec<usize>> {
        self.cell_lens_of(cells, &List::empty(), access)
    }

    /// [`RawShape::cell_lens`] for cells with `elements`: the entry's `elements` list, empty or one per cell. A `WHOLE`
    /// read of an array pin holds an [`ArrayView`](crate::raw::ArrayView), so its buffer is that struct's size.
    pub fn cell_lens_of(&self, cells: &List<ShapeCell>, elements: &List<u64>, access: Access) -> Option<Vec<usize>> {
        cells
            .iter()
            .enumerate()
            .map(|(i, c)| {
                Validator::new(self).cell_bytes(c, elements.get(i).copied().unwrap_or(0), access).ok().map(|b| match b {
                    CellBytes::F64 | CellBytes::I64 => 8,
                    CellBytes::Byte => 1,
                    CellBytes::Layout(l) => l.size as usize,
                    CellBytes::View => size_of::<super::ArrayView>(),
                })
            })
            .collect()
    }
}
