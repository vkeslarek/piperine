//! The C contract of ABI §1 to §3 as `piperine-abi` compiles it: every constant's
//! pinned value, stride-aware list reading and its refusal of a stride below
//! the element, the crate's empty dependency list, a library and a device type
//! that any thread may read, the raw views' private
//! pointer fields, and `unsafe` confined to `raw.rs`, `thunk.rs` and
//! `caller.rs`. The struct layout table (size, alignment, field offsets) is a
//! unit test of `raw.rs`, where the private pointer fields can be named.

use core::mem::{align_of, size_of};
use piperine_abi::raw::*;
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

#[test]
fn every_constant_has_its_pinned_value() {
    let groups: &[(&str, &[(u32, u32)])] = &[
        ("leaf", &[
            (leaf::BOOL, 1), (leaf::U8, 2), (leaf::U16, 3), (leaf::U32, 4), (leaf::U64, 5),
            (leaf::I8, 6), (leaf::I16, 7), (leaf::I32, 8), (leaf::I64, 9), (leaf::F32, 10),
            (leaf::F64, 11), (leaf::TEXT, 12), (leaf::TEXT_INDEX, 13),
        ]),
        ("reaction_flag", &[(reaction_flag::IRREVERSIBLE, 1)]),
        ("status", &[(status::OK, 1), (status::FAULT, 2), (status::RESHAPE, 3), (status::FINISH, 4)]),
    ];
    for (name, pairs) in groups {
        for (got, want) in pairs.iter() {
            assert_eq!(got, want, "{name}: pinned value");
        }
        let values: Vec<u32> = pairs.iter().map(|(v, _)| *v).collect();
        ContractReading::assert_group(name, &values);
    }
    assert_eq!(GROUND, u32::MAX);
    assert_eq!(NO_LEAST_DELAY, SESSION_DEFAULT, u32::MAX - 1);
    assert_ne!(GROUND, SESSION_DEFAULT);
    assert_eq!(NO_LEAST_DELAY, u32::MAX - 2);
    assert_eq!(MAJOR, 1);
    // the contract is unreleased: major 1, edited in place, minor 0 (ABI §11)
    assert_eq!(MINOR, 0);
    assert_eq!(SYMBOL, "piperine_abi_1");
    assert_eq!(RawFailureMessage::TEXT_CAPACITY, 248);
}

#[test]
fn the_commit_queue_has_one_commit() {
    // ABI §8: the reaction's handle on the commit queue is its `size` and its one `commit` entry, which names the
    // element of its target (0 for a single value and for an event pin): no second entry for arrays, so it is 16
    // bytes and the contract is minor 0. Superseded here: the present `Host` was 24 bytes, `commit` and
    // `commit_element`.
    assert_eq!(size_of::<RawCommitQueue>(), 16);
    assert_eq!(core::mem::offset_of!(RawCommitQueue, commit), 8);
    assert_eq!(MINOR, 0);
}

#[test]
fn a_reaction_reads_the_rate_of_a_term_at_the_accepted_point() {
    // ABI §6.1, §7.3: no reaction reads a term, and none needs to. The rate of a TIME_DERIVATIVE term is the solution of the
    // equation `rate - d/dt(x) = 0` of a private pin, and CONTINUOUS_PIN_VALUE is an aspect a reaction reads: the shape freezes
    // with the read as its producer wrote it.
    let mut builder = ShapeBuilder::new();
    let input = builder.continuous_pin(ContinuousPinSpecification::new("input", Linkage::port(0)));
    let rate = builder.continuous_pin(ContinuousPinSpecification::new("d0.rate", Linkage::private()));
    let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
    let held = builder.term(TermSpecification::new("d0.rate", TermOperator::Direct, TermEnd::Pin(rate), TermEnd::Ground));
    let state = builder.term(TermSpecification::new("d0.state", TermOperator::TimeDerivative, TermEnd::Pin(rate), TermEnd::Ground));
    let mut derivative = FunctionSpecification::new("derivative");
    let (read_input, read_rate) = (derivative.read::<f64>(Read::continuous_pin_value(input)), derivative.read::<f64>(Read::continuous_pin_value(rate)));
    let (write_held, write_state) = (derivative.write::<f64>(Write::term_value(held)), derivative.write::<f64>(Write::term_value(state)));
    derivative.partial(write_held, read_rate);
    derivative.partial(write_state, read_input);
    builder.function(derivative);
    let mut watch = ReactionSpecification::new("watch");
    watch.triggered_by(settle);
    watch.read::<f64>(Read::continuous_pin_value(rate));
    builder.reaction(watch);
    let shape = builder.freeze().expect("a reaction may read the pin that holds a rate");
    // SAFETY: the pointer stays valid while `shape` lives, which outlives the borrow.
    let raw = unsafe { &*shape.as_raw() };
    assert_eq!((raw.terms.get(1).map(|term| (term.operator, term.positive)), raw.terms.get(0).map(|term| (term.operator, term.positive))), (Some((term_operator::TIME_DERIVATIVE, 1)), Some((term_operator::DIRECT, 1))));
    let reaction = raw.reactions.get(0).expect("one reaction");
    assert_eq!(reaction.reads.get(0).map(|read| (read.aspect, read.index)), Some((aspect::CONTINUOUS_PIN_VALUE, 1)));
}

/// A continuous pin as a newer producer compiled it: 16 more bytes after the fields
/// this version knows.
#[repr(C)]
struct WiderPin {
    pin: RawContinuousPin<'static>,
    appended: [u8; 16],
}

#[test]
fn list_reads_by_the_producers_stride() {
    let wide = [
        WiderPin { pin: ContractReading::pin_named("p"), appended: [0xAA; 16] },
        WiderPin { pin: ContractReading::pin_named("n"), appended: [0xBB; 16] },
        WiderPin { pin: ContractReading::pin_named("f"), appended: [0xCC; 16] },
    ];
    assert_eq!(size_of::<WiderPin>(), size_of::<RawContinuousPin>() + 16);
    // SAFETY: `wide` holds three elements `size_of::<RawContinuousPin>() + 16` bytes apart
    // and outlives `list`.
    let list: List<RawContinuousPin> = unsafe { List::from_raw_parts(wide.as_ptr().cast::<RawContinuousPin>(), wide.len(), size_of::<RawContinuousPin>() + 16) };
    let names: Vec<&str> = list.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["p", "n", "f"]);
    assert_eq!(list.get(1).map(|p| p.name.as_str()), Some("n"));
    assert_eq!(list.get(2).map(|p| p.linkage.linkage_kind), Some(linkage_kind::PORT));
    assert!(list.get(3).is_none(), "an index past the end is None");
}

#[test]
fn empty_list_yields_nothing() {
    let list: List<RawContinuousPin> = List::empty();
    assert!(!list.as_pointer().is_null(), "an empty list's pointer is non-null");
    assert_eq!(list.as_pointer() as usize % align_of::<RawContinuousPin>(), 0, "and aligned");
    assert_eq!(list.len(), 0);
    assert!(list.get(0).is_none());
    assert_eq!(list.iter().count(), 0);

    let from_empty: List<RawRead> = List::from_slice(&[]);
    assert!(!from_empty.as_pointer().is_null());
    assert_eq!(from_empty.iter().count(), 0);
    assert_eq!(Str::EMPTY.as_str(), "");
    assert!(Bytes::EMPTY.as_slice().is_empty());
}

#[test]
fn crate_declares_no_dependency() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let manifest = std::fs::read_to_string(path).expect("read the crate manifest");
    let deps = ContractReading::section(&manifest, "dependencies").expect("the manifest has a [dependencies] section");
    let entries: Vec<&str> = deps
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert!(entries.is_empty(), "piperine-abi declares dependencies: {entries:?}");
    assert!(ContractReading::section(&manifest, "build-dependencies").is_none(), "piperine-abi has a [build-dependencies] section");
    let dev = ContractReading::section(&manifest, "dev-dependencies").unwrap_or_default();
    let dev_entries: Vec<&str> = dev.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    assert!(dev_entries.iter().all(|l| l.starts_with("piperine-device-fixtures")), "piperine-abi has a dev-dependency other than the fixtures crate: {dev_entries:?}");
    assert!(
        !manifest.contains("dependencies."),
        "piperine-abi declares a dependency through a dotted table"
    );
}

#[test]
fn a_list_whose_stride_is_below_its_element_is_refused() {
    // An older producer's element is 4 bytes; this consumer's `T` is 8: reading
    // element 3 would run past the producer's 16 bytes.
    let buf: [[u8; 8]; 2] = [[1; 8], [2; 8]];
    // SAFETY: 4 elements of 4 bytes lie in `buf`'s 16 bytes.
    let short: List<[u8; 8]> = unsafe { List::from_raw_parts(buf.as_ptr(), 4, 4) };
    assert!(!short.is_readable());
    assert!(short.get(0).is_none() && short.get(3).is_none(), "no element is read");
    assert_eq!(short.iter().count(), 0);
    // A stride that breaks the element's alignment is refused too.
    let pins = [ContractReading::pin_named("p"), ContractReading::pin_named("n")];
    // SAFETY: one element at `pins`, which outlives the list.
    let odd: List<RawContinuousPin> = unsafe { List::from_raw_parts(pins.as_ptr(), 1, size_of::<RawContinuousPin>() + 1) };
    assert!(!odd.is_readable() && odd.get(0).is_none());
    // A misaligned pointer is refused.
    // SAFETY: the pointer lies inside `pins`; the list is never read (it is refused).
    let skewed: List<RawContinuousPin> =
        unsafe { List::from_raw_parts(pins.as_ptr().cast::<u8>().wrapping_add(4).cast::<RawContinuousPin>(), 1, size_of::<RawContinuousPin>()) };
    assert!(!skewed.is_readable() && skewed.get(0).is_none());
    // The producer's own stride, and a larger one, are read.
    assert!(List::from_slice(&pins).is_readable());
    assert_eq!(List::from_slice(&pins).get(1).map(|p| p.name.as_str()), Some("n"));
    assert!(List::<RawContinuousPin>::empty().is_readable());
}

#[test]
fn raw_views_have_no_public_pointer_field() {
    let raw = ContractReading::raw_sources();
    for field in [
        "pub ptr:", "pub len: usize", "pub stride:", "pub default_shape:", "pub data:", "pub create:", "pub destroy:",
        "pub evaluate:", "pub react:",
    ] {
        let found: Vec<&str> = raw.lines().filter(|l| l.trim_start().starts_with(field)).collect();
        assert!(found.is_empty(), "raw.rs exposes `{field}`: {found:?}");
    }
    let unsafe_constructors = raw.lines().filter(|l| l.contains("pub const unsafe fn from_raw_parts")).count();
    assert_eq!(unsafe_constructors, 4, "Str, Bytes, List and RawDeviceType each have one unsafe constructor");
    // Safe code builds only valid views.
    let s = Str::from_static("abc");
    assert_eq!((s.as_str(), s.len()), ("abc", 3));
    let b = Bytes::from_static(&[1, 2]);
    assert_eq!(b.as_slice(), [1, 2]);
}

#[test]
fn no_unsafe_outside_raw_thunk_and_caller() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for path in ContractReading::source_files_outside_unsafe(&src) {
        seen += 1;
        let found = ContractReading::unsafe_lines(&std::fs::read_to_string(&path).expect("read a source"));
        assert!(found.is_empty(), "{} uses unsafe: {found:?}", path.display());
    }
    assert!(seen >= 6, "the scan saw {seen} files");
    // The scan catches what it forbids and ignores comments.
    assert_eq!(ContractReading::unsafe_lines("    let x = unsafe { *p };").len(), 1);
    assert!(ContractReading::unsafe_lines("    // nothing here is `unsafe`").is_empty());
}

/// The thread marks of a type, held when the target compiles.
struct ThreadMarks;

impl ThreadMarks {
    /// Compiles only for a type that threads may share.
    fn sync<T: Sync>() {}

    /// Compiles only for a type that may move to another thread.
    fn send<T: Send>() {}
}

// SMO-17, ABI §12.4: a shape, a library and a device type may be read from any thread, so a `&'static` to one crosses
// threads. The marks of the library and of the shape follow from their fields; the device type states its own.
#[test]
fn smo17_a_library_and_a_device_type_are_sync() {
    ThreadMarks::sync::<RawLibrary>();
    ThreadMarks::sync::<RawDeviceType>();
    ThreadMarks::sync::<RawShape<'static>>();
    ThreadMarks::send::<&'static RawLibrary>();
    ThreadMarks::send::<&'static RawDeviceType>();
}

/// Reads the contract's sources and constants for the tests.
pub struct ContractReading;

impl ContractReading {
    /// Every source file under `directory`, subdirectories included, that may not hold `unsafe`.
    fn source_files_outside_unsafe(directory: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(directory).expect("read a source directory") {
            let path = entry.expect("dir entry").path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            if ["raw.rs", "raw", "thunk.rs", "caller.rs"].contains(&name.as_str()) {
                continue;
            }
            if path.is_dir() {
                files.extend(Self::source_files_outside_unsafe(&path));
            } else {
                files.push(path);
            }
        }
        files
    }

    /// The text of `raw.rs` and of every file of `raw/`, one after the other.
    fn raw_sources() -> String {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut text = std::fs::read_to_string(src.join("raw.rs")).expect("read raw.rs");
        let mut parts: Vec<_> = std::fs::read_dir(src.join("raw")).expect("read raw/").map(|e| e.expect("entry").path()).collect();
        parts.sort();
        for part in parts {
            text.push_str(&std::fs::read_to_string(part).expect("read a raw section"));
        }
        text
    }

    /// A group of constants: no member is 0 and no two are equal.
    fn assert_group(name: &str, group: &[u32]) {
        for (i, a) in group.iter().enumerate() {
            assert_ne!(*a, 0, "{name}: a constant is 0");
            for b in &group[i + 1..] {
                assert_ne!(a, b, "{name}: duplicate value {a}");
            }
        }
    }

    /// The pin named helper `pin_named`.
    fn pin_named(name: &'static str) -> RawContinuousPin<'static> {
        RawContinuousPin {
            name: Str::from_static(name),
            origin: Str::from_static("t.msl:1:1"),
            unit: Str::EMPTY,
            linkage: RawLinkage { linkage_kind: linkage_kind::PORT, port_position: 0, flags: 0 },
            present: 0,
            hold_potential: 0.0,
            potential_tolerance: 0.0,
            flow_tolerance: 0.0,
        }
    }

    /// The text of one `[section]` of a manifest, `None` when the header is absent.
    fn section(manifest: &str, name: &str) -> Option<String> {
        let header = format!("[{name}]");
        let mut out = None;
        for line in manifest.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                if t == header {
                    out = Some(String::new());
                } else if out.is_some() {
                    break;
                }
                continue;
            }
            if let Some(text) = out.as_mut() {
                text.push_str(line);
                text.push('\n');
            }
        }
        out
    }

    /// Code lines (comments aside) of `text` that use `unsafe`.
    fn unsafe_lines(text: &str) -> Vec<String> {
        text.lines()
            .map(str::trim_start)
            .filter(|l| !l.starts_with("//") && l.contains("unsafe"))
            .map(str::to_string)
            .collect()
    }
}
