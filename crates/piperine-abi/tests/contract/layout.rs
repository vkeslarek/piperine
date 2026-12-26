//! The structs and the constants of the specification, pinned to its text: every listing of `docs/abi/` against the
//! Rust type that stands for it, every table of constants against the constants, and the symbol and the version.

use std::mem::size_of;

use piperine_abi::raw::{List, MAJOR, MINOR, RawTerm, SYMBOL, ShapeField, ShapeLayout, SpecifiedConstants, SpecifiedStructs, Str, leaf, term_operator};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write};
use piperine_abi::shape::view::ShapeView;

use crate::specification_tables::SpecificationTables;

#[test]
fn every_struct_has_the_size_and_offsets_of_the_specification() {
    assert_eq!(size_of::<usize>(), 8, "the listings are for a 64-bit target");
    let specification = SpecificationTables::read();
    let measured = SpecifiedStructs::all();
    let listed: Vec<&str> = specification.structs.iter().map(|listed| listed.name.as_str()).collect();
    let typed: Vec<&str> = measured.iter().map(|rust| rust.name).collect();
    assert_eq!(listed.len(), 32, "the specification lists 32 structs: {listed:?}");
    for name in &listed {
        assert!(typed.contains(name), "the specification lists `{name}` and no Rust type stands for it");
    }
    for name in &typed {
        assert!(listed.contains(name), "a Rust type stands for `{name}` and the specification lists none");
    }
    for rust in &measured {
        let listed = specification.listed(rust.name).expect("listed above");
        if let Some(size) = listed.size {
            assert_eq!(rust.size, size, "size of {}", rust.name);
        }
        let names: Vec<&str> = listed.fields.iter().map(|(field, _)| field.as_str()).collect();
        let fields: Vec<&str> = rust.fields.iter().map(|(field, _)| *field).collect();
        assert_eq!(fields, names, "the fields of {}", rust.name);
        for ((field, offset), (_, listed_offset)) in rust.fields.iter().zip(&listed.fields) {
            if let Some(listed_offset) = listed_offset {
                assert_eq!(offset, listed_offset, "offset of {}.{field}", rust.name);
            }
        }
        assert!(rust.size % rust.alignment == 0, "the size of {} is a multiple of its alignment", rust.name);
    }
}

#[test]
fn every_constant_has_the_value_of_the_specification() {
    let specification = SpecificationTables::read();
    let groups = SpecifiedConstants::groups();
    assert_eq!(groups.len(), 12, "the specification has 12 groups (`delay_interpolation` the twelfth, SM-25)");
    let names: Vec<&str> = groups.iter().map(|group| group.name).collect();
    for listed in specification.groups.keys() {
        assert!(names.contains(&listed.as_str()), "the specification has the group `{listed}` and no Rust group stands for it");
    }
    for group in &groups {
        let listed = specification.groups.get(group.name).unwrap_or_else(|| panic!("the specification has no group `{}`", group.name));
        let rust: std::collections::BTreeMap<String, u64> = group.constants.iter().map(|(name, value)| (name.to_string(), *value)).collect();
        assert_eq!(&rust, listed, "the constants of {}", group.name);
    }
    let named: std::collections::BTreeMap<String, u64> = SpecifiedConstants::named_values().into_iter().map(|(name, value)| (name.to_string(), value)).collect();
    assert_eq!(named, specification.named_values, "GROUND, SESSION_DEFAULT, NO_LEAST_DELAY and WHOLE_ARRAY");
}

#[test]
fn the_symbol_is_piperine_abi_1_at_major_1_minor_0() {
    assert_eq!((SYMBOL, MAJOR, MINOR), ("piperine_abi_1", 1, 0));
    let specification = SpecificationTables::read();
    assert!(specification.part_one.contains("`piperine_abi_1`"), "the specification names the symbol");
    assert!(specification.part_four.contains("at major 1 and minor 0"), "the specification fixes the version");
}

/// A device with one port and one `LAST_ACCEPTED` term whose function writes the value (ABI §6.1.2).
struct LastAcceptedDevice;

impl LastAcceptedDevice {
    /// The device frozen: the port `p`, the term `q` from `p` to ground, and the function that writes the term's value.
    fn frozen() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let pin = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)).origin("memory.msl:1:1"));
        let term = builder.term(TermSpecification::new("q", TermOperator::LastAccepted, TermEnd::Pin(pin), TermEnd::Ground).origin("memory.msl:2:1"));
        let mut value = FunctionSpecification::new("value").origin("memory.msl:3:1");
        value.read::<f64>(Read::continuous_pin_value(pin));
        value.write::<f64>(Write::term_value(term));
        builder.function(value);
        builder.freeze().expect("a last-accepted term freezes")
    }
}

#[test]
fn the_last_accepted_term_has_the_annex_c_layout() {
    // the term kind is the fifth operator; `Term` keeps the size and the offsets of ABI §6, so the one real the solver
    // keeps per instance is no field of the shape (Annex C, "Term histories")
    assert_eq!((term_operator::LAST_ACCEPTED, TermOperator::LastAccepted.value()), (5, 5));
    assert_eq!(size_of::<RawTerm<'static>>(), 64);
    let shape = LastAcceptedDevice::frozen();
    // SAFETY: the pointer stays valid while `shape` lives, which outlives the borrow.
    let raw = unsafe { &*shape.as_raw() };
    let term = raw.terms.get(0).expect("one term");
    assert_eq!(term.operator, 5);
    let view = ShapeView::of(raw).expect("the view reads the shape");
    let (_, read) = view.terms().next().expect("one term");
    assert_eq!(read.operator, TermOperator::LastAccepted);
}

/// A device whose one record stream `s` holds a text index (ABI §1.7).
struct TextRecordDevice;

impl TextRecordDevice {
    /// The shape with the field `v` of leaf `TEXT_INDEX` and `count`, or the refusal of the validator.
    fn frozen(count: u32) -> Result<SharedShape, String> {
        let fields = [ShapeField { name: Str::from_str("v"), leaf: leaf::TEXT_INDEX, offset: 0, count }];
        let layout = ShapeLayout { size: 4 * count, align: 4, fields: List::from_slice(&fields) };
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("s", &layout, Linkage::private()).origin("records.msl:1:1").flag(DiscretePinFlag::RecordStream));
        builder.freeze().map_err(|refused| format!("{refused:?}"))
    }
}

#[test]
fn a_record_text_field_is_a_leaf_index() {
    // the leaf is the thirteenth constant, with the size of a `U32` (ABI §1.6), and a record field of it is one value (§1.7)
    assert_eq!((leaf::TEXT_INDEX, ShapeField::leaf_size(leaf::TEXT_INDEX)), (13, Some(4)));
    let shape = TextRecordDevice::frozen(1).expect("a text field freezes");
    // SAFETY: the pointer stays valid while `shape` lives, which outlives the borrow.
    let raw = unsafe { &*shape.as_raw() };
    let pin = raw.discrete_pins.get(0).expect("the record stream");
    let field = pin.layout.fields.get(0).expect("one field");
    assert_eq!((pin.layout.size, field.leaf, field.offset, field.count), (4, leaf::TEXT_INDEX, 0, 1));
    let refused = TextRecordDevice::frozen(2).err().expect("two text values are no field");
    assert!(refused.contains("text index of count 2"), "{refused}");
}
