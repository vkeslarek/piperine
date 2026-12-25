//! How much a value of a net changed (`docs/spec` part V §15 S3), read from the layout of its pins (ABI §1.6): the difference of a
//! number, 1 of a value that is no number, the largest of its parts of a composite.
//!
//! A layout names no type, so three are measured by what it does say: an `f16` and an `f128` are laid out as an unsigned integer
//! and are measured by the difference of their patterns, and an integer of a whole number of 64-bit words, two of them or more, may
//! be signed or not and is measured the shorter way round.

use std::collections::HashMap;
use std::ops::Range;

use piperine_abi::raw::{ShapeField, ShapeLayout, leaf};

use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::DigitalPlan;

/// How the change of one part of a value is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartMeasure {
    /// The difference of two unsigned integers of at most 64 bits.
    Unsigned,
    /// The difference of two signed integers of at most 64 bits.
    Signed,
    /// The difference of two integers of several 64-bit words, the low word first.
    Words,
    /// The difference of two `f32`.
    Single,
    /// The difference of two `f64`.
    Double,
    /// 1 when the two are not the same: a value that is no number.
    Distinct,
}

impl PartMeasure {
    /// The change from `held` to `next`, the bytes of one part.
    fn change(self, held: &[u8], next: &[u8]) -> f64 {
        if held == next {
            return 0.0;
        }
        match self {
            PartMeasure::Unsigned | PartMeasure::Signed => {
                let signed = self == PartMeasure::Signed;
                // both lie in 64 bits, so the difference is exact
                (Self::integer(next, signed) - Self::integer(held, signed)).unsigned_abs() as f64
            }
            PartMeasure::Words => Self::word_change(held, next),
            PartMeasure::Single => (Self::single(next) - Self::single(held)).abs(),
            PartMeasure::Double => (Self::double(next) - Self::double(held)).abs(),
            PartMeasure::Distinct => 1.0,
        }
    }

    /// The integer whose little-endian bytes are `bytes`, eight at most.
    fn integer(bytes: &[u8], signed: bool) -> i128 {
        let fill = if signed && bytes.last().is_some_and(|high| high & 0x80 != 0) { 0xff } else { 0 };
        let mut wide = [fill; 16];
        wide[..bytes.len()].copy_from_slice(bytes);
        i128::from_le_bytes(wide)
    }

    /// The `f32` of `bytes`, as an `f64`.
    fn single(bytes: &[u8]) -> f64 {
        bytes.try_into().map_or(f64::NAN, |bytes| f64::from(f32::from_le_bytes(bytes)))
    }

    /// The `f64` of `bytes`.
    fn double(bytes: &[u8]) -> f64 {
        bytes.try_into().map_or(f64::NAN, f64::from_le_bytes)
    }

    /// The change of an integer of several words: the difference is taken word by word, so a change of 1 of a value over 2^53 is 1. Of
    /// the two ways round the width, the shorter: that is the difference of any signed value whose sign changes.
    fn word_change(held: &[u8], next: &[u8]) -> f64 {
        let (up, down) = (Self::word_difference(next, held), Self::word_difference(held, next));
        up.min(down)
    }

    /// `one - other` modulo the width of the two, rounded once to an `f64`.
    fn word_difference(one: &[u8], other: &[u8]) -> f64 {
        let word = |bytes: &[u8]| bytes.try_into().map_or(0, u64::from_le_bytes);
        let mut borrow = false;
        let mut words: Vec<u64> = Vec::with_capacity(one.len() / 8);
        for (one, other) in one.chunks(8).zip(other.chunks(8)) {
            let (difference, first) = word(one).overflowing_sub(word(other));
            let (difference, second) = difference.overflowing_sub(u64::from(borrow));
            borrow = first || second;
            words.push(difference);
        }
        words.iter().rev().fold(0.0, |high, &low| high * 2.0_f64.powi(64) + low as f64)
    }
}

/// One part of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
struct MeasuredPart {
    /// Its bytes in the value.
    bytes: Range<usize>,
    /// How its change is measured.
    measure: PartMeasure,
}

/// How the change of a value of one net is measured.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChangeMeasure {
    /// The parts of the value.
    parts: Vec<MeasuredPart>,
}

impl ChangeMeasure {
    /// The measure of the net `net` of `plan`; the value of a net with no layout is no number.
    fn of_net(plan: &DigitalPlan, net: DigitalNetId) -> ChangeMeasure {
        let discrete = plan.nets[net.0 as usize].kind == DigitalNetKind::Discrete;
        discrete.then(|| plan.net_layout(net)).flatten().map_or_else(ChangeMeasure::default, ChangeMeasure::of)
    }

    /// The measure of a value of `layout`.
    fn of(layout: &ShapeLayout<'_>) -> ChangeMeasure {
        let names: Vec<&str> = layout.fields.iter().map(|field| field.name.as_str()).collect();
        ChangeMeasure { parts: layout.fields.iter().flat_map(|field| Self::parts_of(&names, field)).collect() }
    }

    /// The parts of one field, among the fields `names` of its layout.
    fn parts_of(names: &[&str], field: &ShapeField<'_>) -> Vec<MeasuredPart> {
        let (size, measure) = match field.leaf {
            leaf::U8 => (1, PartMeasure::Unsigned),
            leaf::U16 => (2, PartMeasure::Unsigned),
            leaf::U32 => (4, PartMeasure::Unsigned),
            leaf::U64 if field.count > 1 => (8 * field.count as usize, PartMeasure::Words),
            leaf::U64 => (8, PartMeasure::Unsigned),
            leaf::I8 => (1, PartMeasure::Signed),
            leaf::I16 => (2, PartMeasure::Signed),
            leaf::I32 => (4, PartMeasure::Signed),
            leaf::I64 => (8, PartMeasure::Signed),
            leaf::F32 => (4, PartMeasure::Single),
            leaf::F64 => (8, PartMeasure::Double),
            leaf::TEXT_INDEX => (4, PartMeasure::Distinct),
            _ => (1, PartMeasure::Distinct),
        };
        let count = if measure == PartMeasure::Words { 1 } else { field.count as usize };
        let measure = if Self::is_of_an_enum(names, field.name.as_str()) { PartMeasure::Distinct } else { measure };
        let start = field.offset as usize;
        (0..count).map(|at| MeasuredPart { bytes: start + at * size..start + (at + 1) * size, measure }).collect()
    }

    /// Whether the field `name` belongs to an `enum`: the payloads of the variants share their bytes, so an `enum` is one value that is no
    /// number. It does when one of the names it is under holds a `tag` and, beside it, nothing but variants, whose names start with a
    /// capital: a struct that has a field called `tag` holds others beside it.
    fn is_of_an_enum(names: &[&str], name: &str) -> bool {
        let mut enclosing = std::iter::once("").chain(name.match_indices('.').map(|(at, _)| &name[..=at]));
        enclosing.any(|under| {
            let mut held = names.iter().filter_map(|other| other.strip_prefix(under));
            held.clone().any(|part| part == "tag") && held.all(|part| part == "tag" || part.starts_with(char::is_uppercase))
        })
    }

    /// The change from `held` to `next`, two values of the net: that of its part that changed the most, 1 when it is in no part. `None` when it
    /// is not finite: such a value does not move.
    fn change(&self, held: &[u8], next: &[u8]) -> Option<f64> {
        let of_part = |part: &MeasuredPart| match (held.get(part.bytes.clone()), next.get(part.bytes.clone())) {
            (Some(held), Some(next)) => part.measure.change(held, next),
            _ => 1.0,
        };
        let changes: Vec<f64> = self.parts.iter().map(of_part).collect();
        if changes.iter().any(|size| !size.is_finite()) {
            return None;
        }
        let largest = changes.into_iter().fold(0.0, f64::max);
        // a byte that belongs to no part changed, or the value has no layout
        let told = largest > 0.0 || self.parts.iter().any(|part| held.get(part.bytes.clone()) != next.get(part.bytes.clone()));
        Some(if told { largest } else { 1.0 })
    }
}

/// The measures of the nets a settle phase has committed to, each found once: the layout of a net never changes.
#[derive(Debug, Default)]
pub(crate) struct ChangeMeasures {
    /// The measures, by net.
    nets: HashMap<DigitalNetId, ChangeMeasure>,
}

impl ChangeMeasures {
    /// How much `net` of `plan` changes from `held` to `next`, what the analog side reads of it before and after; `None` when the change is
    /// not finite. The bytes of an array net are those of its elements, one after the other, and the largest change of an element is its
    /// own.
    pub(crate) fn change(&mut self, plan: &DigitalPlan, net: DigitalNetId, held: &[u8], next: &[u8]) -> Option<f64> {
        let measure = self.nets.entry(net).or_insert_with(|| ChangeMeasure::of_net(plan, net));
        let spec = &plan.nets[net.0 as usize];
        let element = if spec.count > 0 { spec.size as usize } else { held.len() }.max(1);
        let changed = held.chunks(element).zip(next.chunks(element)).filter(|(held, next)| held != next);
        changed.map(|(held, next)| measure.change(held, next)).try_fold(0.0, |largest, size| size.map(|size| f64::max(largest, size)))
    }
}

#[cfg(test)]
mod tests {
    use super::ChangeMeasure;
    use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, leaf};

    /// Changes of values of a layout written as its fields, each a name, a leaf, an offset and a count.
    struct Measured;

    impl Measured {
        /// The change from `held` to `next`.
        fn change(fields: &[(&'static str, u32, u32, u32)], held: &[u8], next: &[u8]) -> Option<f64> {
            let fields: Vec<ShapeField<'_>> = fields.iter().map(|&(name, leaf, offset, count)| ShapeField { name: Str::from_static(name), leaf, offset, count }).collect();
            let layout = ShapeLayout { size: held.len() as u32, align: 1, fields: List::from_slice(&fields) };
            ChangeMeasure::of(&layout).change(held, next)
        }

        /// The change of a value that is one number of leaf `leaf`.
        fn number(leaf: u32, held: &[u8], next: &[u8]) -> Option<f64> {
            Measured::change(&[("v", leaf, 0, 1)], held, next)
        }

        /// The change of an integer of two 64-bit words.
        fn wide(held: i128, next: i128) -> Option<f64> {
            Measured::change(&[("v", leaf::U64, 0, 2)], &held.to_le_bytes(), &next.to_le_bytes())
        }
    }

    #[test]
    fn a_number_changes_by_its_difference() {
        assert_eq!(Measured::number(leaf::U8, &[255], &[0]), Some(255.0), "255 to 0, not a step of 1");
        assert_eq!(Measured::number(leaf::I8, &[0xff], &[1]), Some(2.0), "-1 to 1");
        assert_eq!(Measured::number(leaf::I32, &(-1000_i32).to_le_bytes(), &24_i32.to_le_bytes()), Some(1024.0));
        assert_eq!(Measured::number(leaf::I64, &i64::MIN.to_le_bytes(), &i64::MAX.to_le_bytes()), Some(2.0_f64.powi(64)));
        assert_eq!(Measured::number(leaf::F32, &1.5_f32.to_le_bytes(), &(-1.0_f32).to_le_bytes()), Some(2.5));
        assert_eq!(Measured::number(leaf::F64, &2.0_f64.to_le_bytes(), &0.5_f64.to_le_bytes()), Some(1.5));
    }

    #[test]
    fn a_wide_integer_loses_nothing() {
        // over 2^53 an f64 of each value would give a difference of 0
        let u64_max = u64::MAX;
        assert_eq!(Measured::number(leaf::U64, &(u64_max - 1).to_le_bytes(), &u64_max.to_le_bytes()), Some(1.0));
        assert_eq!(Measured::wide(1 << 100, (1 << 100) + 1), Some(1.0));
        assert_eq!(Measured::wide((1 << 64) - 1, 1 << 64), Some(1.0), "a carry between the words");
        assert_eq!(Measured::wide(1 << 64, (1 << 64) - 1000), Some(1000.0), "a borrow");
        assert_eq!(Measured::wide(-1, 1), Some(2.0), "the sign changes");
        assert_eq!(Measured::wide(0, 1 << 70), Some(2.0_f64.powi(70)));
    }

    #[test]
    fn a_value_that_is_no_number_changes_by_1() {
        assert_eq!(Measured::number(leaf::BOOL, &[0], &[1]), Some(1.0));
        assert_eq!(Measured::number(leaf::TEXT_INDEX, &[0, 0, 0, 0], &[9, 0, 0, 0]), Some(1.0), "the ninth text is no farther than the first");
        // an enum of variants with no payload, the fourth then the first
        assert_eq!(Measured::change(&[("tag", leaf::U8, 0, 1)], &[3], &[0]), Some(1.0));
        // an enum with payloads, whose bytes are shared
        let option = [("m.tag", leaf::U8, 0, 1), ("m.Some.0", leaf::F64, 1, 1)];
        let some = |value: f64| [&[1_u8][..], &value.to_le_bytes()].concat();
        assert_eq!(Measured::change(&option, &some(1.0), &some(1000.0)), Some(1.0));
        assert_eq!(Measured::change(&[], &[1], &[2]), Some(1.0), "a value of no layout");
    }

    #[test]
    fn a_field_called_tag_does_not_make_an_enum_of_a_struct() {
        let fields = [("tag", leaf::U8, 0, 1), ("value", leaf::F64, 1, 1)];
        let value = |tag: u8, value: f64| [&[tag][..], &value.to_le_bytes()].concat();
        assert_eq!(Measured::change(&fields, &value(1, 1.0), &value(1, 51.0)), Some(50.0));
        assert_eq!(Measured::change(&fields, &value(1, 1.0), &value(8, 1.0)), Some(7.0));
    }

    #[test]
    fn a_composite_changes_by_its_largest_part() {
        let fields = [("on", leaf::BOOL, 0, 1), ("level", leaf::F64, 1, 1)];
        let value = |on: u8, level: f64| [&[on][..], &level.to_le_bytes()].concat();
        assert_eq!(Measured::change(&fields, &value(0, 1.0), &value(1, 6.0)), Some(5.0));
        assert_eq!(Measured::change(&fields, &value(0, 1.0), &value(1, 1.25)), Some(1.0));
        assert_eq!(Measured::change(&fields, &value(0, 1.0), &value(1, f64::NAN)), None, "a value that is not finite does not move");
    }
}
