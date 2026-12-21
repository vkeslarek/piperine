//! The shipped layouts (ABI §4.2). Layout equality (P4) is `Layout::equals` and a
//! leaf's width `Field::leaf_size`. The bytes of a `TEXT` field are read and written by `TextLeaf` (ABI §1.6).

use crate::raw::{ShapeField, ShapeLayout, List, Str, leaf};

const V: Str = Str::from_static("v");

static BIT_FIELDS: [ShapeField; 1] = [ShapeField { name: V, leaf: leaf::BOOL, offset: 0, count: 1 }];
static BYTE_FIELDS: [ShapeField; 1] = [ShapeField { name: V, leaf: leaf::U8, offset: 0, count: 1 }];
static F64_FIELDS: [ShapeField; 1] = [ShapeField { name: V, leaf: leaf::F64, offset: 0, count: 1 }];

/// `{ v: BOOL @0 }`, size 1, align 1.
pub static BIT: ShapeLayout = ShapeLayout { size: 1, align: 1, fields: List::from_slice(&BIT_FIELDS) };
/// `{ v: U8 @0 }`, size 1, align 1.
pub static BYTE: ShapeLayout = ShapeLayout { size: 1, align: 1, fields: List::from_slice(&BYTE_FIELDS) };
/// `{ v: F64 @0 }`, size 8, align 8: the layout of a continuous pin (ABI §4.1) and of an `f64`.
pub static F64: ShapeLayout = ShapeLayout { size: 8, align: 8, fields: List::from_slice(&F64_FIELDS) };
/// No bytes: the layout of an event pin (ABI §4.3).
pub static NONE: ShapeLayout = ShapeLayout { size: 0, align: 1, fields: List::empty() };

/// A false `BIT`.
pub const LOW: [u8; 1] = [0];
/// A true `BIT`.
pub const HIGH: [u8; 1] = [1];

/// The bytes of a field of leaf `TEXT` (ABI §1.6): UTF-8, one byte per element, the field's `count` its capacity,
/// zero-padded. A reader stops at the first zero byte; a field with no zero byte holds text of the whole capacity.
#[derive(Clone, Copy, Debug)]
pub struct TextLeaf<'a> {
    /// The field's bytes, as many as its capacity.
    bytes: &'a [u8],
}

impl<'a> TextLeaf<'a> {
    /// The field over `bytes`, its capacity bytes.
    pub fn of(bytes: &'a [u8]) -> TextLeaf<'a> {
        TextLeaf { bytes }
    }

    /// The text the field holds: its bytes up to the first zero, or all of them when none is zero; an error when
    /// those bytes are not UTF-8.
    pub fn text(&self) -> Result<&'a str, core::str::Utf8Error> {
        let end = self.bytes.iter().position(|byte| *byte == 0).unwrap_or(self.bytes.len());
        core::str::from_utf8(&self.bytes[..end])
    }

    /// The `capacity` bytes of a field that holds `text`: its UTF-8 bytes cut to the capacity at a character
    /// boundary, then zeros. A zero inside `text` ends the text a reader reads.
    pub fn written(text: &str, capacity: usize) -> Vec<u8> {
        let mut cut = text.len().min(capacity);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let mut bytes = vec![0; capacity];
        bytes[..cut].copy_from_slice(&text.as_bytes()[..cut]);
        bytes
    }
}
