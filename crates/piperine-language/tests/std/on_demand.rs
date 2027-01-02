//! Scope: the standard library loads on demand (§3.6.2, §22 rule 6): a file of `std` is read when a file already read
//! names its namespace, so a namespace no path reaches is not in the POM; a `mod.msl` that re-exports items of its
//! own namespaces asks for none of their files; the library's own test reaches every
//! namespace; and the elaboration of an empty design and of the `rc` example stays within the bound the feature's baseline states
//! (no more than a quarter over the elaboration with the whole library read eagerly, measured in the same process).

use std::path::PathBuf;
use std::time::Duration;

use piperine_language::elaboration::Elaborator;
use piperine_language::msl::ast::{ItemKind, SyntaxTypeKind};
use piperine_language::msl::parser::SourceParser;
use piperine_language::pom::{CrateGraph, Design, Namespace, Reflect, StandardLibrary};
use piperine_language_fixtures::pom::PomSource;

/// The elaboration the timing guard measures, in this process: the design built from its sources (read, parsed,
/// resolved) and elaborated from its top (checked, then elaborated), as `piperine check` does for one run. Each design is
/// measured twice, on demand and with the whole embedded library read eagerly (what loading did before it was on demand),
/// so the bound compares two runs of the same process under the same profile, load and optimization level.
struct ElaborationTiming;

impl ElaborationTiming {
    /// The runs of each design the median is taken over.
    const RUNS: usize = 5;

    /// The bound the baseline states: on demand may cost a quarter more than the eager read of the whole library.
    const BOUND: f64 = 1.25;

    /// An empty design: a bench of one empty module and nothing else; `eager` is the text that reads the whole library.
    fn empty(eager: &str) -> Design {
        Design::builder().source("bench.msl", format!("{eager}module Bench() {{}}\n")).build()
    }

    /// The `rc` example: its bench as the root crate over its library; `eager` is the text that reads the whole library.
    fn rc(eager: &str) -> Design {
        let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc");
        let read = |path: &str| std::fs::read_to_string(example.join(path)).unwrap_or_else(|e| panic!("examples/rc/{path}: {e}"));
        let mut graph = CrateGraph::new();
        let bench = graph.add_crate("bench", "bench/step.msl").expect("the bench crate");
        let library = graph.add_crate("rc", "rc/lib.msl").expect("the rc crate");
        graph.add_dependency(bench, "rc", library).expect("the bench depends on rc");
        Design::builder().source("bench/step.msl", format!("{eager}{}", read("benches/step.msl"))).source("rc/lib.msl", read("src/lib.msl")).crates(graph).build()
    }

    /// The time of one elaboration of `top` of the design `build` makes with `eager` in front of its root, which must succeed.
    fn once(build: fn(&str) -> Design, eager: &str, top: &str) -> Duration {
        let start = ElaborationTiming::processor_time();
        let design = build(eager);
        let elaborated = Elaborator::new(&design).run(top);
        let elapsed = ElaborationTiming::processor_time() - start;
        assert!(elaborated.is_ok(), "`{top}` elaborates: {:?}", elaborated.err());
        elapsed
    }

    /// The processor time this thread has spent so far: the first field of `/proc/thread-self/schedstat`, in nanoseconds.
    fn processor_time() -> Duration {
        let text = std::fs::read_to_string("/proc/thread-self/schedstat").expect("the guard reads this thread's processor time from /proc");
        let nanoseconds: u64 = text.split_whitespace().next().and_then(|field| field.parse().ok()).expect("schedstat starts with the time on the processor");
        Duration::from_nanos(nanoseconds)
    }

    /// The median of `runs`.
    fn median<T: PartialOrd + Copy>(mut runs: Vec<T>) -> T {
        runs.sort_by(|a, b| a.partial_cmp(b).expect("no time and no ratio is NaN"));
        runs[runs.len() / 2]
    }

    /// The elaboration of `top` of the design `build` makes, on demand and eagerly, back to back (which met the same
    /// load): the time on demand and its ratio to the time with the whole library read.
    fn paired(build: fn(&str) -> Design, top: &str, whole: &str) -> (Duration, f64) {
        let on_demand = ElaborationTiming::once(build, "", top);
        let eager = ElaborationTiming::once(build, whole, top);
        (on_demand, on_demand.as_secs_f64() / eager.as_secs_f64())
    }

    /// The medians over [`Self::RUNS`] rounds, after one round that is not counted: of the time on demand of the empty
    /// design and of `rc`, and of the ratio of each to its eager elaboration.
    fn medians() -> ([Duration; 2], [f64; 2]) {
        let whole = WholeLibrary::top();
        let (mut times, mut ratios): ([Vec<Duration>; 2], [Vec<f64>; 2]) = Default::default();
        for round in 0..=ElaborationTiming::RUNS {
            let taken = [ElaborationTiming::paired(ElaborationTiming::empty, "Bench", &whole), ElaborationTiming::paired(ElaborationTiming::rc, "Step", &whole)];
            for (index, (time, ratio)) in taken.into_iter().enumerate().filter(|_| round > 0) {
                times[index].push(time);
                ratios[index].push(ratio);
            }
        }
        (times.map(ElaborationTiming::median), ratios.map(ElaborationTiming::median))
    }
}

/// A small `std` of its own, given through `DesignBuilder::std_source`: the prelude reaches `reached`; no path of the
/// library reaches `spared`, which holds a namespace of its own, `inner`, in a file of its own.
struct SmallLibrary;

impl SmallLibrary {
    /// The root, beside the primitives of `core` (`PomSource::inline_core`), which the prelude re-exports.
    const ROOT: &str = "pub mod prelude;\npub mod reached;\npub mod spared;\n";

    /// The prelude, which reaches `reached` and nothing else.
    const PRELUDE: &str = "pub use crate::reached::*;\n";

    /// The namespace the prelude reaches.
    const REACHED: &str = "pub const A: f64 = 1.0;\n";

    /// The namespace no path of the library reaches, and its own namespace.
    const SPARED: &str = "pub mod inner;\npub const B: f64 = 2.0;\n";

    /// The namespace inside `spared`.
    const INNER: &str = "pub const C: f64 = 3.0;\n";

    /// A design of the root file `top.msl` over this library, `spared` written as `spared`.
    fn design(top: &str) -> Design {
        SmallLibrary::design_with_spared(top, SmallLibrary::SPARED)
    }

    /// A design of `top.msl` over this library, with `spared` the text given.
    fn design_with_spared(top: &str, spared: &str) -> Design {
        Design::builder()
            .std_source("std/lib.msl", format!("{}{}", SmallLibrary::ROOT, PomSource::inline_core()))
            .std_source("std/prelude.msl", format!("{}pub use crate::core::*;\n", SmallLibrary::PRELUDE))
            .std_source("std/reached.msl", SmallLibrary::REACHED)
            .std_source("std/spared.msl", spared)
            .std_source("std/spared/inner.msl", SmallLibrary::INNER)
            .source("top.msl", top)
            .build()
    }

    /// The counter: the files of `std` the design read, in the order it read them.
    fn read(design: &Design) -> Vec<String> {
        design.std_crate().files().iter().map(|file| file.path().map(|path| path.display().to_string()).unwrap_or_default()).collect()
    }

    /// The codes of the design's diagnostics.
    fn codes(design: &Design) -> Vec<String> {
        design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect()
    }

    /// The namespace `std::<path>`, as the POM holds it.
    fn namespace<'d>(design: &'d Design, path: &str) -> Namespace<'d> {
        design.std_crate().find(path).and_then(|found| found.as_namespace()).unwrap_or_else(|| panic!("std declares the namespace `{path}`"))
    }
}

/// A small `std` whose namespace `family` re-exports the items of its own two namespaces, one file each.
struct SiblingLibrary;

impl SiblingLibrary {
    /// The files read by every design here before any of `family`'s own namespaces.
    const SHARED: [&'static str; 3] = ["std/lib.msl", "std/prelude.msl", "std/family/mod.msl"];

    /// A design of the root file `top` over this library.
    fn design(top: &str) -> Design {
        Design::builder()
            .std_source("std/lib.msl", format!("pub mod prelude;\npub mod family;\n{}", PomSource::inline_core()))
            .std_source("std/prelude.msl", "pub use crate::core::*;\n")
            .std_source("std/family/mod.msl", "pub mod one;\npub mod two;\npub use one::A;\npub use two::{B, C as Third};\n")
            .std_source("std/family/one.msl", "pub const A: f64 = 1.0;\n")
            .std_source("std/family/two.msl", "pub const B: f64 = 2.0;\npub const C: f64 = 3.0;\n")
            .source("top.msl", top)
            .build()
    }

    /// Assert that `top` is accepted and reads, after the shared files, exactly the files of the namespaces `read`.
    fn reads(top: &str, read: &[&str]) {
        let design = SiblingLibrary::design(top);
        assert_eq!(SmallLibrary::codes(&design), Vec::<String>::new(), "{top}: {:?}", design.diagnostics());
        let expected: Vec<String> = SiblingLibrary::SHARED.iter().map(|path| path.to_string()).chain(read.iter().map(|name| format!("std/family/{name}.msl"))).collect();
        assert_eq!(SmallLibrary::read(&design), expected, "{top}");
    }
}

/// The embedded library, every namespace of it reached: the library's own test reads every file through it, so an error
/// in a file no design reaches is still found.
pub(crate) struct WholeLibrary;

impl WholeLibrary {
    /// The path of the namespace whose file is `path` (`std/spice/mod.msl` is `std::spice`), none for the root.
    fn namespace_of(path: &str) -> Option<String> {
        let inside = path.strip_prefix("std/")?.strip_suffix(".msl")?;
        let inside = inside.strip_suffix("/mod").unwrap_or(inside);
        (inside != "lib").then(|| format!("std::{}", inside.replace('/', "::")))
    }

    /// A root file that imports every namespace of the embedded library, each under a name of its own.
    pub(crate) fn top() -> String {
        StandardLibrary::paths()
            .filter_map(WholeLibrary::namespace_of)
            .enumerate()
            .map(|(index, namespace)| format!("use {namespace} as namespace_{index};\n"))
            .collect()
    }
}

#[test]
fn a_design_that_names_no_item_of_a_namespace_does_not_read_its_file() {
    let design = SmallLibrary::design("const X: f64 = A;\n");
    assert_eq!(SmallLibrary::codes(&design), Vec::<String>::new());
    assert_eq!(SmallLibrary::read(&design), ["std/lib.msl", "std/prelude.msl", "std/reached.msl"], "the counter: three files read, `spared` not");
    let spared = SmallLibrary::namespace(&design, "spared");
    assert!(spared.source_file().is_none(), "the `mod spared;` item is in the POM as written, with no file");
    assert!(spared.items().is_empty(), "an item of a file not read is not in the POM");
    assert!(design.std_crate().find("spared::B").is_none());
}

#[test]
fn a_path_into_a_namespace_reads_its_file_and_not_the_files_of_its_own_namespaces() {
    for top in ["const X: f64 = std::spared::B;\n", "use std::spared::B;\nconst X: f64 = B;\n", "use std::spared as s;\nconst X: f64 = s::B;\n"] {
        let design = SmallLibrary::design(top);
        assert_eq!(SmallLibrary::codes(&design), Vec::<String>::new(), "{top}");
        assert_eq!(SmallLibrary::read(&design), ["std/lib.msl", "std/prelude.msl", "std/reached.msl", "std/spared.msl"], "{top}");
        assert!(SmallLibrary::namespace(&design, "spared::inner").source_file().is_none(), "{top}");
    }
    let design = SmallLibrary::design("use std::spared::inner::C;\nconst X: f64 = C;\n");
    assert_eq!(SmallLibrary::codes(&design), Vec::<String>::new());
    assert_eq!(SmallLibrary::read(&design), ["std/lib.msl", "std/prelude.msl", "std/reached.msl", "std/spared.msl", "std/spared/inner.msl"]);
    assert_eq!(design.std_crate().find("spared::inner::C").and_then(|c| c.as_const()).and_then(|c| c.value()).map(|v| v.text().to_string()).as_deref(), Some("3.0"));
}

#[test]
fn an_error_in_a_file_is_reported_when_a_path_reaches_the_file_and_only_then() {
    let broken = "pub const B: f64 = 2.0;\npub const D: f64 = ;\n";
    let unreached = SmallLibrary::design_with_spared("const X: f64 = A;\n", broken);
    assert_eq!(SmallLibrary::codes(&unreached), Vec::<String>::new(), "a file not read has no diagnostic");
    let reached = SmallLibrary::design_with_spared("const X: f64 = std::spared::B;\n", broken);
    let in_spared: Vec<&str> = reached.diagnostics().iter().map(|d| reached.files()[d.file.index()].name()).collect();
    assert!(!in_spared.is_empty() && in_spared.iter().all(|name| *name == "spared.msl"), "the parse error is reported in `std/spared.msl`: {:?}", reached.diagnostics());
}

#[test]
fn the_library_test_reaches_every_namespace_of_the_embedded_library() {
    let design = Design::builder().source("top.msl", WholeLibrary::top()).build();
    assert_eq!(SmallLibrary::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    let read = SmallLibrary::read(&design);
    let embedded: Vec<&str> = StandardLibrary::paths().collect();
    assert_eq!(read, embedded, "every embedded file is read, in the order of the library's `mod` items");
}

#[test]
fn a_tool_that_asks_for_the_whole_library_finds_and_lists_a_module_no_source_names() {
    let on_demand = Design::builder().source("top.msl", "module Bench() {}\n").build();
    assert!(on_demand.module("Resistor").is_none(), "no source names `std::spice`, so its modules are not read");
    let whole = Design::builder().source("top.msl", "module Bench() {}\n").whole_library().build();
    assert_eq!(SmallLibrary::codes(&whole), Vec::<String>::new(), "{:?}", whole.diagnostics());
    assert!(whole.module("Resistor").is_some(), "a module no source names is found by name");
    let named = Design::builder().source("top.msl", WholeLibrary::top()).build();
    let listed = |design: &Design| design.std_crate().modules().iter().map(|module| module.name().unwrap_or_default().to_string()).collect::<Vec<_>>();
    assert_eq!(listed(&whole), listed(&named), "the listing is that of a design whose sources name every namespace");
    assert!(listed(&whole).len() > listed(&on_demand).len());
}

#[test]
fn the_elaboration_of_an_empty_design_and_of_rc_stays_within_the_bound() {
    for design in [ElaborationTiming::empty(""), ElaborationTiming::rc("")] {
        let read = SmallLibrary::read(&design);
        for path in StandardLibrary::paths() {
            // `complex` is `#[on_demand]` and the prelude re-exports none of `spice`, `mcu` and `bus`: no design here names one (§3.6.2)
            let spared = ["std/spice/", "std/mcu/", "std/bus/"].iter().any(|outside| path.starts_with(outside)) || path == "std/complex.msl";
            assert_eq!(read.iter().any(|file| file == path), !spared, "`{path}` is read exactly when the design reaches it");
        }
    }
    let ([empty, rc], [empty_ratio, rc_ratio]) = ElaborationTiming::medians();
    eprintln!("median elaboration on demand: empty {} ms, rc {} ms, ratios to the eager read of the whole library {empty_ratio:.3} {rc_ratio:.3}", empty.as_millis(), rc.as_millis());
    assert!(empty_ratio <= ElaborationTiming::BOUND, "the empty design: {empty_ratio:.3} of the eager elaboration, over {}", ElaborationTiming::BOUND);
    assert!(rc_ratio <= ElaborationTiming::BOUND, "`rc`: {rc_ratio:.3} of the eager elaboration, over {}", ElaborationTiming::BOUND);
}

/// `passive/mod.msl` re-exports the resistors, capacitors and inductors: each file is read only for its own names.
#[test]
fn a_design_that_names_a_spice_capacitor_reads_its_file_and_no_other_model_file() {
    let design = Design::builder().source("top.msl", "use std::spice::passive::Capacitor;\nmodule Bench() { signal a: Electrical; let c1 = Capacitor { c: 1n }(a, gnd); }\n").build();
    assert_eq!(SmallLibrary::codes(&design), Vec::<String>::new());
    let mut spice: Vec<String> = SmallLibrary::read(&design).into_iter().filter(|path| path.starts_with("std/spice/")).collect();
    spice.sort();
    assert_eq!(spice, ["std/spice/constants.msl", "std/spice/mod.msl", "std/spice/multiplicity.msl", "std/spice/passive/capacitor.msl", "std/spice/passive/mod.msl", "std/spice/temperature.msl"], "the shared namespaces and the capacitor file only");
}

#[test]
fn a_reexport_reads_its_file_only_when_one_of_its_names_is_written() {
    SiblingLibrary::reads("use std::family::A;\nconst X: f64 = A;\n", &["one"]);
    SiblingLibrary::reads("const X: f64 = std::family::B;\n", &["two"]);
    SiblingLibrary::reads("use std::family::{Third};\nconst X: f64 = Third;\n", &["two"]);
    SiblingLibrary::reads("use std::family::one::A as X;\nconst Y: f64 = X;\n", &["one"]);
    SiblingLibrary::reads("use std::family;\n", &["one", "two"]);
}

#[test]
fn a_namespace_imported_whole_reads_every_file_it_reexports_from() {
    for top in [
        "use std::family::*;\nconst X: f64 = A + B + Third;\n",
        "use std::family as f;\nconst X: f64 = f::Third;\n",
        "use std::{family};\nconst X: f64 = family::A;\n",
        "use std::family::{self};\nconst X: f64 = family::B;\n",
        "use std::family as f;\nuse f::*;\nconst X: f64 = A;\n",
    ] {
        SiblingLibrary::reads(top, &["one", "two"]);
    }
}

#[test]
fn one_spice_model_reads_the_file_of_no_other_model_of_its_family() {
    let design = Design::builder().source("top.msl", "use std::spice::bsim::Bsim4;\n").build();
    assert_eq!(SmallLibrary::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    let read = SmallLibrary::read(&design);
    let models: Vec<&String> = read.iter().filter(|path| path.starts_with("std/spice/bsim/")).collect();
    assert_eq!(models, ["std/spice/bsim/mod.msl", "std/spice/bsim/bulk.msl", "std/spice/bsim/bsim4.msl"]);
}

/// A file read only for one of its re-exported names must give no meaning to a design that writes none: every
/// implementation in the files of a family of `std::spice` is of a type its own file declares, so it is reached only with the type.
#[test]
fn every_implementation_of_a_spice_model_file_is_of_a_type_the_file_declares() {
    for path in StandardLibrary::paths().filter(|path| path.starts_with("std/spice/") && path.split('/').count() == 4 && !path.ends_with("/mod.msl")) {
        let parsed = SourceParser::parse_bytes(StandardLibrary::file(path).expect("an embedded file").as_bytes());
        let declared: Vec<&str> = parsed
            .file
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                ItemKind::Struct(found) => Some(found.name.name.as_str()),
                ItemKind::Enum(found) => Some(found.name.name.as_str()),
                ItemKind::Module(found) => Some(found.name.name.as_str()),
                ItemKind::Nature(found) => Some(found.name.name.as_str()),
                ItemKind::Fn(found) => Some(found.name.name.as_str()),
                _ => None,
            })
            .collect();
        for item in &parsed.file.items {
            let ItemKind::Impl(block) = &item.kind else { continue };
            let SyntaxTypeKind::Path(named) = &block.self_value_type.kind else { panic!("{path}: an implementation of an unnamed type") };
            let name = named.segments.last().expect("a path has a segment").identifier.name.as_str();
            assert!(declared.contains(&name), "{path}: implements for `{name}`, which the file does not declare");
        }
    }
}
