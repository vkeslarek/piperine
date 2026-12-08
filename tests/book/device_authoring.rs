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
    // device-authoring#11 device-authoring#12: the diode, in series with 1 V and 1 kOhm: the junction solves the
    // diode equation, and the noise at the middle node is the shot noise of the current times the square of the
    // parallel resistance of the resistor and the junction (listings::diode::)
    let mut diode = crate::listings::diode::DiodeCircuit::new();
    let voltage = diode.junction_voltage();
    let current = diode.current();
    let (is, thermal_voltage) = (1.0e-14, 0.025_865);
    assert!((current - is * ((voltage / thermal_voltage).exp() - 1.0)).abs() < 1.0e-9, "the resistor and the junction carry the same current: {current}");
    assert!((voltage - 0.629).abs() < 5.0e-4 && (current * 1.0e3 - 0.371).abs() < 5.0e-4, "0.629 V and 0.371 mA: {voltage} V, {current} A");
    let conductance = is * (voltage / thermal_voltage).exp() / thermal_voltage;
    let shot = 2.0 * 1.602_176_634e-19 * current;
    let parallel = 1.0 / (1.0 / crate::listings::diode::DiodeCircuit::RESISTANCE + conductance);
    assert!((shot / 1.19e-22 - 1.0).abs() < 0.005 && (1.0 / conductance - 69.8).abs() < 0.05 && (parallel - 65.2).abs() < 0.05, "{shot:e} A2/Hz, {} ohm, {parallel} ohm", 1.0 / conductance);
    let (density, sources) = diode.noise_at_the_middle_node();
    assert!((density / (shot * parallel * parallel) - 1.0).abs() < 1.0e-4, "the density at the middle node: {density:e} V2/Hz");
    assert!((density / 5.05e-19 - 1.0).abs() < 0.005 && (density.sqrt() * 1.0e9 - 0.71).abs() < 0.005, "5.05e-19 V2/Hz, 0.71 nV: {density:e}");
    assert_eq!(sources, [("diode".to_string(), "shot_noise".to_string())], "one source contributes, the diode's shot noise");

    // device-authoring~8de44000 device-authoring#13: the comparator is high while plus is above minus (listings::comparator::)
    assert_eq!(crate::listings::comparator::ComparatorRun::output(1.0, 0.5), 1, "plus above minus: high");
    assert_eq!(crate::listings::comparator::ComparatorRun::output(0.5, 1.0), 0, "plus below minus: low");

    // device-authoring~51700acd device-authoring~48d693a1 device-authoring~ac56c84b device-authoring#14 device-authoring#15 device-authoring#16 device-authoring#17 device-authoring#18: the counter
    // (listings::counter::): out starts low, toggles at 10 us with the first period of ten counts, then every six
    // counts (100 mV a count, 0.5 V: five), whether or not the solver rejects steps beside it
    for with_rejections in [false, true] {
        let run = crate::listings::counter::CounterRun { with_rejections, reset_half_period: None };
        let outputs: Vec<u8> = [5.0e-6, 12.0e-6, 18.0e-6, 24.0e-6].iter().map(|stop| run.until(*stop).out).collect();
        assert_eq!(outputs, [0, 1, 0, 1], "out at 5, 12, 18 and 24 us, with rejections {with_rejections}");
        if with_rejections {
            assert!(run.until(12.0e-6).rejected_steps > 0, "the analog circuit beside the counter makes the solver reject steps");
        }
        // a reset that rises at 8 us restarts the count: the wake time of the old count is gone, so the wrap that
        // was due at 10 us does not happen, and the new one comes at 18 us
        let reset = crate::listings::counter::CounterRun { with_rejections, reset_half_period: Some(8.0e-6) };
        let outputs: Vec<u8> = [12.0e-6, 20.0e-6].iter().map(|stop| reset.until(*stop).out).collect();
        assert_eq!(outputs, [0, 1], "out at 12 and 20 us after a reset at 8 us, with rejections {with_rejections}");
    }
}

#[test]
fn the_resistor_writes_its_current_and_its_three_partials() {
    // device-authoring~8c51fda4 device-authoring#1 device-authoring#2 device-authoring#3 device-authoring#4 device-authoring#5 device-authoring#6
    // device-authoring#23 (listings::resistor_by_hand::): the function reads p, n and r, writes the current, and
    // hands over the gradient in the order the partials were declared; with 3 V across 1 kOhm and 2 kOhm in series the
    // node between the resistors is at 2 V
    let middle = Divider::middle_node(3.0, 1.0e3, 2.0e3);
    assert!((middle - 2.0).abs() < 1.0e-9, "3 V across 1 kOhm and 2 kOhm: {middle}");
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
    // device-authoring~5e7b4fe2 device-authoring~f0a27d4d: `freeze` refuses a read of a potential as an `f32`
    let mut builder = ShapeBuilder::new();
    let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
    let mut specification = FunctionSpecification::new("probe");
    specification.read::<f32>(Read::continuous_pin_value(p));
    builder.function(specification);
    match builder.freeze() {
        Err(ShapeRefused::ByteLength(mismatch)) => assert_eq!((mismatch.given, mismatch.expected), (4, Some(8)), "an `f32` is 4 bytes, a potential 8"),
        other => panic!("the freeze should refuse a read of the wrong size: {other:?}"),
    }

    // device-authoring~9bf4907c: two ports at position 0 are refused with the rule LinkageRepeated and the name of
    // the second pin
    let mut builder = ShapeBuilder::new();
    builder.continuous_pin(ContinuousPinSpecification::new("first", Linkage::port(0)));
    builder.continuous_pin(ContinuousPinSpecification::new("second", Linkage::port(0)));
    match builder.freeze() {
        Err(ShapeRefused::Validation(refusal)) => assert_eq!((refusal.rule, refusal.name.as_str()), (piperine_abi::validate::Rule::LinkageRepeated, "second")),
        other => panic!("the freeze should refuse two ports at one position: {other:?}"),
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
    // device-authoring#7 device-authoring#8 device-authoring#9 device-authoring#10 (listings::resistor_with_attributes::
    // listings::flip_flop_with_attributes:: listings::flip_flop_by_hand::): the resistor with the attributes, and the one
    // by hand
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
    // clocked by a net that rises at 1 us, with data that rose at 0.9 us: q is low before the edge and high after it
    for device_type in [by_hand, with_attributes] {
        assert_eq!(crate::listings::flip_flop_by_hand::Clocked::output_at(device_type, 0.95e-6), 0, "q before the edge");
        assert_eq!(crate::listings::flip_flop_by_hand::Clocked::output_at(device_type, 1.5e-6), 1, "q after the edge");
    }
}

/// The messages of the ten compile errors, as the attribute crate writes them, with the names it fills in left out.
struct AuthoringMessages;

impl AuthoringMessages {
    /// One fragment of each message, the same words the chapter's table prints.
    const FRAGMENTS: [&'static str; 12] = [
        "is neither read nor written: add #[read(...)], #[write(...)], #[partials(...)] or #[commit_site(...)]",
        "has two ABI attributes; a parameter is one entry of one list",
        "is not a {} parameter of",
        "reads and its type holds",
        "a write is a `&mut T`: the function fills it",
        "a read is taken by value: the frame gives no alignment (ABI §8.1)",
        "a function writes, a reaction commits (ABI §7)",
        "a reaction names the event pins that trigger it: #[reaction(triggering_events(...))]",
        "a function returns Result<(), Fault>",
        "a reaction returns Result<ReactionOutcome, Fault>",
        "an ABI function is a plain method taking &self",
        "unknown key `{key}`; `{attribute}` takes: {allowed}",
    ];
}

#[test]
fn the_compile_errors_the_chapter_prints_are_the_messages_of_the_attribute_crate() {
    // device-authoring~84a50083 device-authoring~d77011d1 device-authoring#19 device-authoring#20 device-authoring#21
    // device-authoring#22: the four blocks are lines of
    // one file, and the message of the first is the one the attribute crate gives a parameter with no attribute
    let book = Book::read();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut lines = Vec::new();
    for id in ["device-authoring#19", "device-authoring#20", "device-authoring#21", "device-authoring#22"] {
        let block = book.blocks().iter().find(|block| block.id().to_string() == id).unwrap_or_else(|| panic!("{id} is a block of the Book"));
        let path = block.attribute("data-held").unwrap_or_else(|| panic!("{id} names its file"));
        assert_eq!(path, "tests/book/listings/compile_errors.txt");
        lines.push(HeldText::read_line_in(root, path, block.text()).unwrap_or_else(|message| panic!("{id}: {message}")));
    }
    let source = std::fs::read_to_string(root.join("crates/piperine-abi-macros/src/authoring_error.rs")).expect("the attribute crate's errors");
    for message in AuthoringMessages::FRAGMENTS {
        assert!(source.contains(message), "the attribute crate says `{message}`");
    }
}
