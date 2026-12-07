//! Scope: chapter 19 of the Book, "Writing a device": the devices the chapter writes in Rust against the authoring
//! surface of `piperine-abi`, by hand and with the attributes of `piperine-abi-macros`. Each `rust` listing of the
//! chapter is a region of a file under `tests/book/listings/`, a module of this target, and each test here builds
//! the device of a listing, runs it and asserts the value the chapter states about it. Each test opens with the
//! inventory ids it holds, from `tests/book/inventory.tsv`. The tests arrive with the sections of the chapter.

use piperine_abi::caller::DeviceHandle;
use piperine_abi::shape::builder::{ShapeBuilder, ShapeRefused};
use piperine_abi::shape::specification::{ContinuousPinSpecification, FunctionSpecification, Linkage, Read, ShapeTables};
use piperine_abi::shape::view::ShapeView;

use crate::listing_guard::{ListingGuard, Planted, Tree};
use crate::listings::resistor_by_hand::{Divider, Resistor};
use crate::support;

use support::book::Book;
use support::rust_listing::{HeldText, RustListing};

#[test]
fn every_rust_listing_is_a_region_of_a_compiled_file() {
    // ABI-18 AC 5: a `rust` listing equals a marked region of a source file that the `book` target compiles, and
    // its test uses that module; a pinned listing is lines of its file, and its test compares them
    let tree = Tree::read();
    ListingGuard::expect_none("every rust listing is a region of a compiled file", tree.guard().listings_that_are_no_region());
    ListingGuard::expect_none("the test of a listing holds it", tree.guard().rows_whose_test_does_not_hold_the_listing());

    let planted = Planted::clean();
    for offences in [planted.judged(&planted.rows, &|guard| guard.listings_that_are_no_region()), planted.judged(&planted.rows, &|guard| guard.rows_whose_test_does_not_hold_the_listing())] {
        assert!(offences.is_empty(), "a clean planted tree breaks no rule: {offences:?}");
    }
    // the Book prints another text than the file, a region the file lacks, a file that is no module, a block that
    // names nothing, a pinned file that does not exist
    let chapter = Planted::CHAPTER
        .replace("    0.5\n}</pre>", "    0.75\n}</pre>")
        .replace("gate.rs#type", "gate.rs#kind")
        .replace("data-lang=\"rust\" data-held=\"golden/gate.expanded.rs\"", "data-lang=\"rust\"")
        .replace("<pre data-lang=\"sh\">cargo test</pre>", "<pre data-lang=\"rust\" data-held=\"golden/none.rs\">x</pre><pre data-lang=\"rust\" data-listing=\"lone.rs#all\">pub struct Lone;</pre>");
    let broken = Planted::with_chapter(&chapter);
    std::fs::write(broken.root.path().join("tests/book/listings/lone.rs"), "// listing all\npub struct Lone;\n// end listing\n").expect("a planted file");
    let found = broken.judged(&broken.rows, &|guard| guard.listings_that_are_no_region());
    assert_eq!(found.len(), 5, "{found:?}");
    assert_eq!(found[0], "demo#3: the `rust` block names no region (`data-listing`) and no pinned file (`data-held`)");
    assert!(found[1].starts_with("demo#1: ") && found[1].ends_with("gate.rs: no line `// listing kind`"), "{}", found[1]);
    assert_eq!(found[2], "demo#2: the block is not the region `gate.rs#level`: line 3: the file has \"    0.5\", the Book has \"    0.75\"");
    assert_eq!(found[3], "demo#4: the pinned file `golden/none.rs` does not exist");
    assert_eq!(found[4], "demo#5: `lone.rs#all` is no module of the `book` target: `tests/book/listings.rs` has no `pub mod lone;`");
    // a test that never names the row, and one that does not use the module or compare the lines
    let mut misheld = planted.rows.clone();
    misheld[1].covered_by = "piperine/book::demo::says_nothing".to_string();
    misheld[2].covered_by = "piperine/book::demo::the_gate_is_half_open".to_string();
    let found = planted.judged(&misheld, &|guard| guard.rows_whose_test_does_not_hold_the_listing());
    assert_eq!(
        found,
        vec![
            "demo#2: its test `piperine/book::demo::says_nothing` never names the row",
            "demo#2: its test `piperine/book::demo::says_nothing` does not use the module its listing is a region of",
            "demo#3: its test `piperine/book::demo::the_gate_is_half_open` never names the row",
            "demo#3: its test `piperine/book::demo::the_gate_is_half_open` does not compare the block with its file through `HeldText`",
        ]
    );
    // a region is the lines between its marks without their common indentation; a region never holds another
    assert_eq!(RustListing::region(Planted::LISTING, "level"), Ok("/// The level.\npub fn level(&self) -> f64 {\n    0.5\n}".to_string()));
    assert_eq!(RustListing::region("// listing a\nx\n", "a"), Err("the region `a` has no `// end listing`".to_string()));
    assert_eq!(RustListing::region("// listing a\n// listing b\n// end listing\n", "a"), Err("the region `a` holds another `// listing b`: a region closes before the next opens".to_string()));
    assert_eq!(RustListing::parse_name("gate.rs#level"), Some(("gate.rs", "level")));
    assert_eq!((RustListing::parse_name("gate#level"), RustListing::parse_name("gate.rs#")), (None, None));
    // pinned lines are consecutive lines of their file, the indentation of each side aside
    assert_eq!(HeldText::line_in("impl Gate {\n    const LEVEL: u32 = 0;\n    fn declare() {}\n}\n", "const LEVEL: u32 = 0;\nfn declare() {}"), Some(2));
    assert_eq!(HeldText::line_in("impl Gate {\n    const LEVEL: u32 = 0;\n\n    fn declare() {}\n}\n", "const LEVEL: u32 = 0;\nfn declare() {}"), None);
    assert_eq!(HeldText::read_line_in(planted.root.path(), "golden/gate.expanded.rs", planted.book.blocks()[2].text()), Ok(2));
}

#[test]
fn the_worked_examples_give_the_values_the_chapter_states() {
    // device-authoring#1 device-authoring#2 device-authoring#6 device-authoring#7 device-authoring#8 device-authoring#9:
    // the whole resistor, placed twice under a 3 V source; device-authoring~ba2a245e (holds): the divider of 3 V, 1 kOhm and
    // 2 kOhm; device-authoring~a73d5e7e (holds): "the node between the resistors is at 2 V"
    let middle = crate::listings::resistor_by_hand::Divider::middle_node(3.0, 1.0e3, 2.0e3);
    assert!((middle - 2.0).abs() < 1.0e-9, "3 V across 1 kOhm and 2 kOhm: {middle}");
    let skewed = Divider::middle_node(3.0, 2.0e3, 1.0e3);
    assert!((skewed - 1.0).abs() < 1.0e-9, "the other way round: {skewed}");

    // device-authoring#17 device-authoring#18 device-authoring#19 device-authoring#20 device-authoring#21 device-authoring#22 device-authoring#23 device-authoring#24 device-authoring#25: the flip-flop, by hand and with the attributes, clocked by a net that
    // rises at 1 us and given data that rose at 0.9 us: low before the edge, high after it
    for (name, device_type) in [
        ("by hand", crate::listings::flip_flop_by_hand::FlipFlop::device_type()),
        ("with the attributes", crate::listings::flip_flop_with_attributes::FlipFlop::device_type()),
    ] {
        assert_eq!(crate::listings::flip_flop_by_hand::Clocked::output_at(device_type, 0.95e-6), 0, "{name}: q before the edge");
        assert_eq!(crate::listings::flip_flop_by_hand::Clocked::output_at(device_type, 1.5e-6), 1, "{name}: q after the edge");
    }
}

#[test]
fn the_resistor_writes_its_current_and_its_three_partials() {
    // device-authoring#3 device-authoring#4 device-authoring#5: the function reads p, n and r, writes the current, and
    // hands over the gradient in the order the partials were declared
    let handle = DeviceHandle::create(crate::listings::resistor_by_hand::Resistor::device_type(), &[]).unwrap_or_else(|error| panic!("{error}"));
    let (p, n, r) = (3.0_f64, 1.0_f64, 2.0e3_f64);
    let (p_bytes, n_bytes, r_bytes) = (p.to_le_bytes(), n.to_le_bytes(), r.to_le_bytes());
    let mut current = [0u8; 8];
    let mut partials = [0.0_f64; 3];
    handle.evaluate(0, &[&p_bytes, &n_bytes, &r_bytes], &mut [&mut current], &[1, 1, 1], &mut partials).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(f64::from_le_bytes(current), (p - n) / r);
    assert_eq!(partials, [1.0 / r, -1.0 / r, -(p - n) / (r * r)]);
    let device_type = Resistor::device_type();
    assert_eq!(device_type.name().as_str(), "Resistor");
}

#[test]
fn a_read_of_the_wrong_size_is_refused_when_the_shape_is_frozen() {
    // device-authoring~f892b685 (holds): `freeze` refuses a read of a potential as an `f32`
    let mut builder = ShapeBuilder::new();
    let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
    let mut specification = FunctionSpecification::new("probe");
    specification.read::<f32>(Read::continuous_pin_value(p));
    builder.function(specification);
    match builder.freeze() {
        Err(ShapeRefused::ByteLength(mismatch)) => assert_eq!((mismatch.given, mismatch.expected), (4, Some(8)), "an `f32` is 4 bytes, a potential 8"),
        other => panic!("the freeze should refuse a read of the wrong size: {other:?}"),
    }
}

/// Two devices read side by side: their shapes and what their function answers.
struct DeviceText;

impl DeviceText {
    /// Whether the tables of the shapes of new instances of the two device types are equal, entry by entry. The origin
    /// an attribute stamps is the one thing the two forms need not share.
    fn same_tables(first: &'static piperine_abi::raw::RawDeviceType, second: &'static piperine_abi::raw::RawDeviceType) -> bool {
        let (first, second) = (DeviceHandle::create(first, &[]).unwrap_or_else(|error| panic!("{error}")), DeviceHandle::create(second, &[]).unwrap_or_else(|error| panic!("{error}")));
        let (first, second) = (ShapeView::of(first.shape()).unwrap_or_else(|error| panic!("{error}")), ShapeView::of(second.shape()).unwrap_or_else(|error| panic!("{error}")));
        Self::without_origins(first.tables()) == Self::without_origins(second.tables())
    }

    /// The tables with the origin of every row blanked.
    fn without_origins<'a>(tables: &ShapeTables<'a>) -> ShapeTables<'a> {
        let mut blanked = tables.clone();
        blanked.continuous_pins.iter_mut().for_each(|row| row.origin = "");
        blanked.discrete_pins.iter_mut().for_each(|row| row.origin = "");
        blanked.event_pins.iter_mut().for_each(|row| row.origin = "");
        blanked.terms.iter_mut().for_each(|row| row.origin = "");
        blanked.limits.iter_mut().for_each(|row| row.origin = "");
        blanked.small_signal_sources.iter_mut().for_each(|row| row.origin = "");
        blanked.crossings.iter_mut().for_each(|row| row.origin = "");
        blanked.operating_point_variables.iter_mut().for_each(|row| row.origin = "");
        blanked.traces.iter_mut().for_each(|row| row.origin = "");
        blanked.functions.iter_mut().for_each(|row| row.origin = "");
        blanked.reactions.iter_mut().for_each(|row| row.origin = "");
        blanked
    }

    /// The commits reaction 0 of a new instance makes when it reads the data `data`, one line each, and what it asks of
    /// the analysis.
    fn commits(device_type: &'static piperine_abi::raw::RawDeviceType, data: u8) -> Vec<String> {
        let mut handle = DeviceHandle::create(device_type, &[]).unwrap_or_else(|error| panic!("{error}"));
        let mut lines = Vec::new();
        let outcome = handle.react(0, &[&[data]], &mut |commit| {
            lines.push(format!("{commit:?}"));
            piperine_abi::raw::status::OK
        });
        lines.push(format!("{:?}", outcome.unwrap_or_else(|error| panic!("{error}"))));
        lines
    }

    /// What function 0 of a new instance writes and differentiates at the potentials `positive` and `negative` and the
    /// resistance `resistance`: the bytes of the current and the bits of the three partials.
    fn answer(device_type: &'static piperine_abi::raw::RawDeviceType, positive: f64, negative: f64, resistance: f64) -> (Vec<u8>, Vec<u64>) {
        let handle = DeviceHandle::create(device_type, &[]).unwrap_or_else(|error| panic!("{error}"));
        let (positive, negative, resistance) = (positive.to_le_bytes(), negative.to_le_bytes(), resistance.to_le_bytes());
        let mut current = [0u8; 8];
        let mut partials = [0.0_f64; 3];
        handle.evaluate(0, &[&positive, &negative, &resistance], &mut [&mut current], &[1, 1, 1], &mut partials).unwrap_or_else(|error| panic!("{error}"));
        (current.to_vec(), partials.iter().map(|partial| partial.to_bits()).collect())
    }
}

#[test]
fn the_two_forms_of_a_device_are_one_device() {
    // device-authoring#10 device-authoring#11 device-authoring#12: the resistor with the attributes, and the one by hand
    assert!(DeviceText::same_tables(Resistor::device_type(), crate::listings::resistor_with_attributes::Resistor::device_type()), "equal shapes, entry by entry");
    for (positive, negative, resistance) in [(3.0, 1.0, 2.0e3), (0.7, -0.2, 47.0), (-5.0, 5.0, 1.0e6)] {
        let (hand_current, hand_partials) = DeviceText::answer(Resistor::device_type(), positive, negative, resistance);
        let (attribute_current, attribute_partials) = DeviceText::answer(crate::listings::resistor_with_attributes::Resistor::device_type(), positive, negative, resistance);
        assert_eq!((hand_current, hand_partials), (attribute_current, attribute_partials), "equal answers at {positive}, {negative}, {resistance}");
    }

    // the flip-flop in its two forms, shape row by row and the commit its
    // reaction makes for each data bit
    let (by_hand, with_attributes) =
        (crate::listings::flip_flop_by_hand::FlipFlop::device_type(), crate::listings::flip_flop_with_attributes::FlipFlop::device_type());
    assert!(DeviceText::same_tables(by_hand, with_attributes), "equal shapes, entry by entry");
    for data in [0, 1] {
        let commits = DeviceText::commits(by_hand, data);
        assert_eq!(commits.len(), 2, "one commit and the outcome: {commits:?}");
        assert_eq!(commits, DeviceText::commits(with_attributes, data), "equal commits for the data {data}");
    }
}

#[test]
fn the_expansion_the_chapter_prints_is_the_file_of_the_attribute_crate() {
    // device-authoring#13 device-authoring#14 device-authoring#15 device-authoring#16: the four blocks of the expansion
    // are consecutive lines of the golden file, in the order of the file
    let book = Book::read();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut lines = Vec::new();
    for id in ["device-authoring#13", "device-authoring#14", "device-authoring#15", "device-authoring#16"] {
        let block = book.blocks().iter().find(|block| block.id().to_string() == id).unwrap_or_else(|| panic!("{id} is a block of the Book"));
        let path = block.attribute("data-held").unwrap_or_else(|| panic!("{id} names its file"));
        assert_eq!(path, "crates/piperine-abi-macros/tests/expansion/twin_resistor.expanded.rs");
        lines.push(HeldText::read_line_in(root, path, block.text()).unwrap_or_else(|message| panic!("{id}: {message}")));
    }
    assert_eq!(lines, [11, 79, 120, 137], "the lines of the golden file at which each block starts");
}
