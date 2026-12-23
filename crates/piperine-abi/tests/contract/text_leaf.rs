//! The leaf `TEXT` (ABI §1.6): UTF-8 bytes, the field's `count` its capacity, zero-padded. A record-stream pin whose
//! layout holds a `TEXT` field validates and freezes through the builder; a `TEXT` field that runs past its layout is
//! refused like any field; a reader of the bytes stops at the first zero.

use piperine_abi::layout::TextLeaf;
use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, ShapeRefused};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, Linkage, ReactionSpecification,
};
use piperine_abi::validate::Rule;

/// The capacity of the serial record's text, in bytes.
const CAPACITY: u32 = 256;

/// Shapes with one record-stream pin of a `TEXT` field, committed by one reaction.
struct TextShapes;

impl TextShapes {
    /// The layout `{ text: TEXT × count }` in `size` bytes, alignment 1.
    fn layout(count: u32, size: u32) -> &'static ShapeLayout<'static> {
        let fields = Vec::leak(vec![ShapeField { name: Str::from_static("text"), leaf: leaf::TEXT, offset: 0, count }]);
        Box::leak(Box::new(ShapeLayout { size, align: 1, fields: List::from_slice(fields) }))
    }

    /// A private record-stream pin `serial` of `layout`, and a reaction `run` triggered at start that commits it whole.
    fn freeze(layout: &'static ShapeLayout<'static>) -> Result<(), ShapeRefused> {
        let mut builder = ShapeBuilder::new();
        let serial = builder.discrete_pin(
            DiscretePinSpecification::new("serial", layout, Linkage::private()).origin("mcu.rs:1:1").flag(DiscretePinFlag::RecordStream),
        );
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()).origin("mcu.rs:2:1"));
        let mut run = ReactionSpecification::new("run").origin("mcu.rs:3:1");
        run.triggered_by(start);
        run.commit_site(CommitSiteSpecification::discrete_pin(serial, 0, layout.size));
        builder.reaction(run);
        builder.freeze().map(|_| ())
    }
}

#[test]
fn text_leaf_validates_in_a_record_layout() {
    assert_eq!(leaf::TEXT, 12, "the leaf TEXT is 12");
    assert_eq!(ShapeField::leaf_size(leaf::TEXT), Some(1), "one byte per element of a TEXT field");
    let frozen = TextShapes::freeze(TextShapes::layout(CAPACITY, CAPACITY));
    assert!(frozen.is_ok(), "a record of TEXT × 256 in 256 bytes freezes: {frozen:?}");
    match TextShapes::freeze(TextShapes::layout(CAPACITY, CAPACITY - 1)) {
        Err(ShapeRefused::Validation(refusal)) => {
            assert_eq!((refusal.rule, refusal.table, refusal.name.as_str()), (Rule::IndexOutOfRange, "discrete_pins", "serial"), "{refusal:?}");
        }
        other => panic!("256 text bytes in a 255-byte layout are refused by V3: {other:?}"),
    }
}

#[test]
fn text_leaf_reads_up_to_the_first_zero() {
    let written = TextLeaf::written("adc=512", CAPACITY as usize);
    assert_eq!(written.len(), CAPACITY as usize, "a written field is its capacity long");
    assert_eq!(&written[..7], b"adc=512");
    assert!(written[7..].iter().all(|byte| *byte == 0), "the rest of the capacity is zero");
    assert_eq!(TextLeaf::of(&written).text(), Ok("adc=512"), "the reader stops at the first zero");

    let mut later = written.clone();
    later[8] = b'x';
    assert_eq!(TextLeaf::of(&later).text(), Ok("adc=512"), "a byte after the first zero is not read");

    assert_eq!(TextLeaf::of(b"full").text(), Ok("full"), "a field with no zero holds text of its whole capacity");
    assert_eq!(TextLeaf::of(&[0, b'a']).text(), Ok(""), "a zero first byte is the empty text");

    // "é" is two bytes: a capacity of 2 cuts "aé" before it, at a character boundary.
    let cut = TextLeaf::written("aé", 2);
    assert_eq!(cut, [b'a', 0]);
    assert_eq!(TextLeaf::of(&cut).text(), Ok("a"));
    assert!(TextLeaf::of(&[0xff, 0]).text().is_err(), "bytes that are not UTF-8 are an error, never a guess");
}
