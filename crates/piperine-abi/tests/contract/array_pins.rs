//! Array pins (ABI §4.2, §7.1): a discrete pin with no element count is one value, an array pin validates its count
//! and its initial value's length, and a read names its element or `WHOLE_ARRAY`.

use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::raw::{RawArrayView, aspect};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, Read, ReactionSpecification};
use piperine_abi::validate::{ValidationRefusal, Rule, Validator};

/// Builds the shapes this target validates: one `Bit` array pin, one reaction that reads it.
struct ArrayShapes;

impl ArrayShapes {
    /// A `count`-element array pin of `Bit` (no element count for 0) carrying `init` as its initial value, and a
    /// reaction that reads `elements` of it (one value read per entry) and commits one byte of it; written without
    /// the checks of `freeze`, so the validator alone judges it.
    fn shape(count: u64, init: &'static [u8], elements: Vec<u64>) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let mut pin = DiscretePinSpecification::new("mem", &BIT, Linkage::port(0)).origin("ram.msl:1:5");
        if count > 0 {
            pin = pin.element_count(count);
        }
        if !init.is_empty() {
            pin = pin.initial_value(init);
        }
        let mem = builder.discrete_pin(pin);
        let tick = builder.event_pin(EventPinSpecification::new("tick", Linkage::private()).origin("ram.msl:2:5"));
        let mut write = ReactionSpecification::new("write").origin("ram.msl:3:5");
        write.triggered_by(tick);
        for element in elements {
            write.read_bytes(Read::discrete_pin_value(mem).element(element), 1);
        }
        write.commit_site(CommitSiteSpecification::discrete_pin(mem, 0, 1));
        builder.reaction(write);
        builder.written_unchecked()
    }

    /// The validator's answer for a shape.
    fn check(shape: &SharedShape) -> Result<(), ValidationRefusal> {
        Validator::check(shape.raw())
    }
}

#[test]
fn array_pins_validate_their_count_and_initial_value() {
    // No element count is one value: the shapes before arrays of carriers stay valid.
    let one = ArrayShapes::check(&ArrayShapes::shape(0, &[], vec![]));
    assert!(one.is_ok(), "no element count is one value: {one:?}");
    // An initial value of one element (`[x; K]`) or of every element (`[a, b, c]`).
    static ONE: [u8; 1] = [1];
    static EACH: [u8; 3] = [0, 1, 1];
    assert!(ArrayShapes::check(&ArrayShapes::shape(3, &ONE, vec![])).is_ok(), "one element repeats");
    assert!(ArrayShapes::check(&ArrayShapes::shape(3, &EACH, vec![])).is_ok(), "every element is given");
    let wrong = ArrayShapes::check(&ArrayShapes::shape(3, &EACH[..2], vec![])).expect_err("two bytes for three elements");
    assert_eq!((wrong.rule, wrong.table, wrong.name.as_str()), (Rule::ValueNotAsRequired, "discrete_pins", "mem"));
    // A read names an element below the count, or WHOLE_ARRAY; one at the count is refused.
    assert!(ArrayShapes::check(&ArrayShapes::shape(4, &[], vec![0, 3, Read::WHOLE_ARRAY])).is_ok());
    let past = ArrayShapes::check(&ArrayShapes::shape(4, &[], vec![4])).expect_err("element 4 of 4");
    assert_eq!((past.rule, past.table, past.name.as_str()), (Rule::IndexOutOfRange, "reactions", "write"));
    // WHOLE_ARRAY on a pin that is no array is refused too.
    let scalar = ArrayShapes::check(&ArrayShapes::shape(0, &[], vec![Read::WHOLE_ARRAY])).expect_err("WHOLE_ARRAY of one value");
    assert_eq!(scalar.rule, Rule::IndexOutOfRange);
    assert_eq!(HIGH.len(), LOW.len(), "a BIT is one byte");
}

#[test]
fn a_whole_array_read_holds_an_array_view() {
    // The bytes of a WHOLE_ARRAY read are the view's own bytes (ABI §14.1): a lens reads an element through it.
    let rows = [[0u8], [1], [0]];
    let view = RawArrayView { context: rows.as_ptr().cast(), element_count: 3, element_size: 1, read: ArrayViews::read };
    let read_back = RawArrayView::from_bytes(view.as_bytes()).expect("a view's bytes hold a view");
    assert_eq!(read_back.element(1, aspect::DISCRETE_PIN_VALUE), Some(&[1u8][..]));
    assert_eq!(read_back.element(3, aspect::DISCRETE_PIN_VALUE), None, "an element at count is past the end");
    assert!(RawArrayView::from_bytes(&[0u8; 3]).is_none(), "too few bytes hold no view");
}

/// The element reader of the array views these tests build.
struct ArrayViews;

impl ArrayViews {
    /// The bytes of a WHOLE_ARRAY read are the view's own bytes (ABI §14.1): a lens reads an element through it.
    unsafe extern "C" fn read(data: *const std::ffi::c_void, element: u64, _aspect: u32) -> *const u8 {
        // SAFETY: `data` is the `[[u8; 1]; 3]` the test passed as the view's data and `element` is below 3.
        unsafe { data.cast::<[u8; 1]>().add(element as usize).cast::<u8>() }
    }
}
