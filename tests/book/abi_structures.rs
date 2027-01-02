//! Scope: the section "The data types" of chapter 18, "The device ABI". Each `rust` block of the section is a region of
//! the source of `piperine-abi` (`src/raw`), so it compiles with the crate; these tests hold what the section states
//! about the structures to the crate: that the blocks print the structures the specification measures, field by field,
//! in the order of the specification, and that the conventions the section lists hold for every structure and every
//! constant. Each test opens with the inventory ids it holds, from `tests/book/inventory.tsv`.

use std::path::Path;

use piperine_abi::caller::{CallStatus, DeviceHandle};
use piperine_abi::layout::F64;
use piperine_abi::raw::{self, RawLibrary, ShapeField, SpecifiedConstants, SpecifiedStruct, SpecifiedStructs};
use piperine_device_fixtures::digital::BitFaulty;
use piperine_device_fixtures::mixed_design::Finisher;

use crate::support;

use support::chapter::Chapter;
use support::rust_listing::RustListing;

/// The structures of one `rust` block of the section, as the block prints them.
#[derive(Debug, PartialEq, Eq)]
struct PrintedStructure {
    /// The name of the structure, with its `Raw` prefix.
    name: String,
    /// The names of its fields, in the order they are printed.
    fields: Vec<String>,
}

/// The `rust` blocks of the section "The data types" and what they print.
struct PrintedStructures;

impl PrintedStructures {
    /// The blocks of the section, with the region of the crate each prints.
    const BLOCKS: [(&'static str, &'static str); 6] = [
        ("abi#6", "crates/piperine-abi/src/raw/library.rs#library"),
        ("abi#15", "crates/piperine-abi/src/raw/shape.rs#shape"),
        ("abi#8", "crates/piperine-abi/src/raw/pins.rs#pins"),
        ("abi#9", "crates/piperine-abi/src/raw/analog_tables.rs#analog_tables"),
        ("abi#10", "crates/piperine-abi/src/raw/code.rs#code"),
        ("abi#16", "crates/piperine-abi/src/raw/frames.rs#frames"),
    ];

    /// The structures a block prints: each `pub struct` and the `pub` fields that follow it.
    fn of(text: &str) -> Vec<PrintedStructure> {
        let mut structures: Vec<PrintedStructure> = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix("pub struct ") {
                let name = rest.split(|character: char| !character.is_alphanumeric()).next().unwrap_or_default();
                structures.push(PrintedStructure { name: name.to_string(), fields: Vec::new() });
            } else if let Some(rest) = line.strip_prefix("pub ").or_else(|| line.strip_prefix("pub(crate) ")) {
                if let (Some(current), Some((field, _))) = (structures.last_mut(), rest.split_once(':')) {
                    current.fields.push(field.to_string());
                }
            }
        }
        structures
    }

    /// The specification's measure of the structure that a printed `Raw` name stands for.
    fn specified(name: &str) -> SpecifiedStruct {
        let wanted = name.trim_start_matches("Raw");
        SpecifiedStructs::all().into_iter().find(|specified| specified.name == wanted).unwrap_or_else(|| panic!("the specification has no structure {wanted}"))
    }
}

#[test]
fn the_blocks_print_the_structures_of_the_crate_as_the_specification_measures_them() {
    // abi#6 abi#15 abi#8 abi#9 abi#10 abi#16 (run): each block is a region of `piperine_abi::raw::` and prints every
    // structure of it with the fields of the specification in its order; the sizes below are the ones the chapter's
    // reader finds in the specification (ABI §2 to §8)
    let chapter = Chapter::read();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sizes = [
        ("RawLibrary", 64), ("RawDeviceType", 64), ("RawShape", 272), ("RawContinuousPin", 88), ("RawDiscretePin", 128), ("RawEventPin", 48), ("RawLinkage", 12),
        ("RawTerm", 64), ("RawLimit", 32), ("RawSmallSignalSource", 40), ("RawCrossing", 48), ("RawOperatingPointVariable", 64), ("RawTrace", 64),
        ("RawRead", 16), ("RawWrite", 8), ("RawPartial", 16), ("RawFunction", 112), ("RawReaction", 112), ("RawCommitSite", 24),
        ("RawFunctionFrame", 48), ("RawReactionFrame", 40), ("RawCommitQueue", 16),
    ];
    let mut printed_names = Vec::new();
    for (id, listing) in PrintedStructures::BLOCKS {
        let region = RustListing::read(root, listing).unwrap_or_else(|message| panic!("{id}: {message}"));
        assert_eq!(chapter.text(id), region.text(), "{id}: the block is the region");
        for structure in PrintedStructures::of(region.text()) {
            let specified = PrintedStructures::specified(&structure.name);
            let names: Vec<&str> = specified.fields.iter().map(|(field, _)| *field).collect();
            assert_eq!(structure.fields, names, "{id}: {} prints the fields of the specification, in order", structure.name);
            let size = sizes.iter().find(|(name, _)| *name == structure.name).map(|(_, size)| *size);
            assert_eq!(Some(specified.size), size, "{id}: the size of {}", structure.name);
            printed_names.push(structure.name);
        }
    }
    assert_eq!(printed_names.len(), sizes.len(), "every structure of the section is printed once: {printed_names:?}");
}

#[test]
fn the_conventions_of_the_section_hold_for_every_structure_and_constant() {
    // abi~1fcfffb5: each field starts after the one before it, the first at 0, and a structure's size is a multiple of
    // its alignment; abi~b9bb04be: an index is a 32-bit unsigned number counted from 0; abi~76fec9c3: an enumeration
    // is a 32-bit number with named constants and its first constant is 1; abi~5d4f9a29: a layout's field is a leaf of
    // thirteen kinds, of 1, 2, 4 or 8 bytes; abi~7d8ba977: of the fourteen linkages three are the pin's own nets and eleven
    // are session nets
    for specified in SpecifiedStructs::all().into_iter().filter(|specified| !specified.fields.is_empty()) {
        let offsets: Vec<usize> = specified.fields.iter().map(|(_, offset)| *offset).collect();
        assert_eq!(offsets.first(), Some(&0), "{}: the first field is at offset 0", specified.name);
        assert!(offsets.windows(2).all(|pair| pair[0] < pair[1]), "{}: each field starts after the one before: {offsets:?}", specified.name);
        assert!(offsets.last().is_some_and(|last| *last < specified.size) && specified.size % specified.alignment == 0, "{}: the size {} fits the alignment {}", specified.name, specified.size, specified.alignment);
    }

    let read = raw::RawRead { aspect: 0, index: 0, element: 0 };
    assert_eq!(std::mem::size_of_val(&read.index), 4, "an index is stored in 32 bits");
    let resistor = crate::listings::resistor_by_hand::Resistor::device_type().default_shape();
    let term = resistor.terms.iter().next().expect("the resistor's term");
    assert_eq!((term.positive, term.negative), (0, 1), "the term's pins are the positions of p and n in the table of continuous pins, counted from 0");
    assert!(raw::GROUND != 0 && raw::SESSION_DEFAULT != 0, "the two named values that stand for a missing index are no index of a shape's first entry");

    let groups = SpecifiedConstants::groups();
    for group in &groups {
        assert_eq!(group.constants.iter().map(|(_, value)| *value).min(), Some(1), "{}: the first constant is 1, never 0", group.name);
    }
    let leaf = groups.iter().find(|group| group.name == "leaf").expect("the leaf group");
    assert_eq!(leaf.constants.len(), 13, "a boolean, four unsigned and four signed integers, two reals, text and the index of a text, as the chapter lists: {:?}", leaf.constants);
    let sizes: Vec<usize> = leaf.constants.iter().map(|(_, value)| ShapeField::leaf_size(*value as u32).expect("a leaf has a size")).collect();
    assert!(sizes.iter().all(|size| [1, 2, 4, 8].contains(size)), "a leaf is of 1, 2, 4 or 8 bytes: {sizes:?}");
    assert_eq!(ShapeField::leaf_size(0), None, "a zero where an enumeration is expected is never valid");

    let linkages = groups.iter().find(|group| group.name == "linkage_kind").expect("the linkage_kind group");
    let names: Vec<&str> = linkages.constants.iter().map(|(name, _)| *name).collect();
    assert_eq!(names.len(), 14, "fourteen linkages");
    assert_eq!(&names[..3], ["PRIVATE", "PORT", "PARAMETER"], "the three nets of the pin's own");
    assert_eq!(&names[3..], ["TEMPERATURE", "TEMPERATURE_GIVEN", "RESOLUTION", "ANALYSIS_DC", "ANALYSIS_TRANSIENT", "ANALYSIS_AC", "ANALYSIS_NOISE", "START", "SETTLE", "SESSION_PARAMETER", "ANALYSIS_DC_SWEEP"], "the eleven session nets");
}

#[test]
fn a_library_carries_its_size_and_minor_and_a_frame_is_what_the_chapter_says() {
    // abi~e25039a7: a library holds the size of its structure and its minor version (the loader's refusal of a
    // shorter or a newer one is held by `crates/piperine-transpile/tests/compile/load.rs`); abi~389343fe: the read
    // buffers of a call carry no alignment, a real that starts at an odd address is read, and a buffer of another
    // length than the shape gives is refused; abi~4a0aca54: the partials the caller wants are the reals the call
    // fills; abi~531e4327 abi~743f9dc1: a device that fails writes a code and a line of text, and the statuses are
    // OK, FAULT, RESHAPE and FINISH; abi~9a4258b5: a library's build string names the revision of the contract or
    // names none (the loader's refusal of another revision and of none is held by
    // `crates/piperine-transpile/tests/compile/external_library.rs` and
    // `crates/piperine-abi-conformance/tests/conformance/c_device.rs`)
    assert_eq!(RawLibrary::build_revision(raw::REVISION_BUILD), Some(raw::REVISION));
    assert_eq!(RawLibrary::build_revision("a C compiler"), None);
    let library = RawLibrary::of("book", "test", &[]);
    assert_eq!((library.size as usize, library.minor), (std::mem::size_of::<RawLibrary>(), raw::MINOR));

    let resistor = DeviceHandle::create(crate::listings::resistor_by_hand::Resistor::device_type(), &[]).unwrap_or_else(|error| panic!("{error}"));
    let mut bytes = vec![0u8; 1 + 24];
    for (at, value) in [3.0_f64, 1.0, 2.0e3].into_iter().enumerate() {
        bytes[1 + at * 8..9 + at * 8].copy_from_slice(&value.to_le_bytes());
    }
    let reads: Vec<&[u8]> = (0..3).map(|at| &bytes[1 + at * 8..9 + at * 8]).collect();
    assert!(reads.iter().all(|read| read.as_ptr() as usize % 2 == 1), "the buffers start at odd addresses");
    let (mut current, mut partials) = ([0u8; 8], [0.0_f64; 3]);
    resistor.evaluate(0, &reads, &mut [&mut current], &[1, 0, 1], &mut partials).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(f64::from_le_bytes(current), 1.0e-3, "(3 - 1) / 2 kOhm, read from odd addresses");
    assert_eq!((partials[0], partials[2]), (1.0 / 2.0e3, -2.0 / 4.0e6), "the wanted partials are the reals of `partials`");
    let short: [&[u8]; 3] = [&bytes[1..8], reads[1], reads[2]];
    assert!(resistor.evaluate(0, &short, &mut [&mut current], &[1, 1, 1], &mut partials).is_err(), "a read of another length than the shape gives is refused");
    assert_eq!(F64.size, 8, "and the shape gives the layout F64 eight bytes");

    let faulty = DeviceHandle::create(BitFaulty::module(), &[]).unwrap_or_else(|error| panic!("{error}"));
    let fault = faulty.evaluate(0, &[&[1]], &mut [&mut [0]], &[], &mut []).expect_err("a known high `a` fails");
    assert_eq!((fault.call_status(), fault.code, fault.message.as_str()), (Some(CallStatus::Fault), 7, "boom"), "a code of the device's own choosing and a line of text");
    let reshape = faulty.evaluate(0, &[&[0]], &mut [&mut [0]], &[], &mut []).expect_err("a known low `a` asks for another shape");
    assert_eq!(reshape.call_status(), Some(CallStatus::Reshape));
    let mut finisher = DeviceHandle::create(Finisher::module(), &[]).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(finisher.react(0, &[], &mut |_| 0).unwrap_or_else(|error| panic!("{error}")), piperine_abi::device::ReactionOutcome::Finish, "a reaction may end the analysis");
    assert_eq!([CallStatus::Ok, CallStatus::Fault, CallStatus::Reshape, CallStatus::Finish].map(CallStatus::value), [1, 2, 3, 4], "OK 1, FAULT 2, RESHAPE 3, FINISH 4");
}
