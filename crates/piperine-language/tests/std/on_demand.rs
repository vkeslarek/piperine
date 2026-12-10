//! Scope: the standard library loads on demand (§3.6.2, §22 rule 6): a file of `std` is read when a file already read
//! names its namespace, so a namespace no path reaches is not in the POM; the library's own test reaches every
//! namespace; and the elaboration of an empty design and of the `rc` example stays within the bound the feature's baseline states.

use std::path::PathBuf;
use std::time::Duration;

use piperine_language::elaboration::Elaborator;
use piperine_language::msl::parser::SourceParser;
use piperine_language::pom::{CrateGraph, Design, Namespace, StandardLibrary};

/// The elaboration the timing guard measures, in this process: the design built from its sources (read, parsed,
/// resolved) and elaborated from its top (checked, then elaborated), as `piperine check` does for one run.
struct ElaborationTiming;

impl ElaborationTiming {
    /// The runs of each design the median is taken over.
    const RUNS: usize = 5;

    /// The median ratio of the empty design's elaboration to the reference that this guard measured on the commit
    /// before on-demand loading (commit `fca34d585`, as the baseline of the feature records it).
    const EMPTY_BEFORE: f64 = 1.92;

    /// The same ratio for `rc`.
    const RC_BEFORE: f64 = 2.03;

    /// The bound the baseline states: a ratio may grow by a quarter over the one measured before.
    const BOUND: f64 = 1.25;

    /// An empty design: a bench of one empty module and nothing else.
    fn empty() -> Design {
        Design::builder().source("bench.msl", "module Bench() {}\n").build()
    }

    /// The `rc` example: its bench as the root crate over its library.
    fn rc() -> Design {
        let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc");
        let read = |path: &str| std::fs::read_to_string(example.join(path)).unwrap_or_else(|e| panic!("examples/rc/{path}: {e}"));
        let mut graph = CrateGraph::new();
        let bench = graph.add_crate("bench", "bench/step.msl").expect("the bench crate");
        let library = graph.add_crate("rc", "rc/lib.msl").expect("the rc crate");
        graph.add_dependency(bench, "rc", library).expect("the bench depends on rc");
        Design::builder().source("bench/step.msl", read("benches/step.msl")).source("rc/lib.msl", read("src/lib.msl")).crates(graph).build()
    }

    /// The time of one elaboration of `top` of the design `build` makes, which must succeed.
    fn once(build: fn() -> Design, top: &str) -> Duration {
        let start = ElaborationTiming::processor_time();
        let design = build();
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

    /// The library files the prelude reaches, as the reference workload: parsing them measures what the processor gives
    /// this thread at the moment, so a ratio to it is nearly free of the load of the machine, which a time alone is not
    /// (the same median moves from 250 ms to 1.4 s with the other tests of this target and the other builds).
    const REFERENCE_FILES: [&str; 17] = [
        "std/lib.msl", "std/constants.msl", "std/carriers.msl", "std/values.msl", "std/logic.msl", "std/analog.msl", "std/nets.msl",
        "std/convert.msl", "std/io.msl", "std/records.msl", "std/monitor.msl", "std/traits.msl", "std/core.msl", "std/sequences.msl",
        "std/option.msl", "std/numbers.msl", "std/prelude.msl",
    ];

    /// The time of one parse of every reference file.
    fn reference() -> Duration {
        let start = ElaborationTiming::processor_time();
        for path in ElaborationTiming::REFERENCE_FILES {
            let text = StandardLibrary::file(path).unwrap_or_else(|| panic!("the library holds `{path}`"));
            assert!(SourceParser::parse(text).diagnostics.is_empty(), "`{path}` parses");
        }
        ElaborationTiming::processor_time() - start
    }

    /// The median of `runs`.
    fn median<T: PartialOrd + Copy>(mut runs: Vec<T>) -> T {
        runs.sort_by(|a, b| a.partial_cmp(b).expect("no time and no ratio is NaN"));
        runs[runs.len() / 2]
    }

    /// The elaboration of `top` of the design `build` makes, taken between two runs of the reference: its time and its
    /// ratio to the mean of the two, which met the same load.
    fn paired(build: fn() -> Design, top: &str) -> (Duration, f64) {
        let before = ElaborationTiming::reference();
        let elaboration = ElaborationTiming::once(build, top);
        let after = ElaborationTiming::reference();
        (elaboration, elaboration.as_secs_f64() * 2.0 / (before + after).as_secs_f64())
    }

    /// The medians over [`Self::RUNS`] rounds, after one round that is not counted: of the time of the empty design and
    /// of `rc`, and of the ratio of each to the reference around it.
    fn medians() -> ([Duration; 2], [f64; 2]) {
        let (mut times, mut ratios): ([Vec<Duration>; 2], [Vec<f64>; 2]) = Default::default();
        for round in 0..=ElaborationTiming::RUNS {
            let taken = [ElaborationTiming::paired(ElaborationTiming::empty, "Bench"), ElaborationTiming::paired(ElaborationTiming::rc, "Step")];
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
    /// The root.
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
            .std_source("std/lib.msl", SmallLibrary::ROOT)
            .std_source("std/prelude.msl", SmallLibrary::PRELUDE)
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
fn the_elaboration_of_an_empty_design_and_of_rc_stays_within_the_bound() {
    for design in [ElaborationTiming::empty(), ElaborationTiming::rc()] {
        let read = SmallLibrary::read(&design);
        for path in StandardLibrary::paths() {
            let spared = path.starts_with("std/spice/");
            assert_eq!(read.iter().any(|file| file == path), !spared, "`{path}` is read exactly when the prelude reaches it");
        }
    }
    let ([empty, rc], [empty_ratio, rc_ratio]) = ElaborationTiming::medians();
    eprintln!("median elaboration: empty {} ms, rc {} ms, ratios to the reference {empty_ratio:.3} {rc_ratio:.3}", empty.as_millis(), rc.as_millis());
    assert!(empty_ratio <= ElaborationTiming::BOUND * ElaborationTiming::EMPTY_BEFORE, "the empty design: {empty_ratio:.3} of the reference, over {} times {}", ElaborationTiming::BOUND, ElaborationTiming::EMPTY_BEFORE);
    assert!(rc_ratio <= ElaborationTiming::BOUND * ElaborationTiming::RC_BEFORE, "`rc`: {rc_ratio:.3} of the reference, over {} times {}", ElaborationTiming::BOUND, ElaborationTiming::RC_BEFORE);
}
