//! The impl index of a design: the impls of a type answered by key, as the scan of every declaration answers
//! them, in declaration order; built by one pass, whatever the count of questions; a side table that leaves the
//! authored tree as it was; and complete for the modules the standard library loads on demand.

use piperine_language_fixtures::source_rebuild::SourceRebuild;
use piperine_language::elaboration::Elaborator;
use piperine_language::msl::print::SyntaxPrinter;
use piperine_language::pom::{DeclarationId, DeclarationKind, Design};
use piperine_language_fixtures::implementations::ImplementationScan;
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::spec_corpus::{BlockClass, SpecCorpus};

/// The designs the index is held on, and how they are read.
struct IndexedDesigns;

impl IndexedDesigns {
    /// A root file that imports every namespace of the embedded library, so every file of it is read.
    fn whole_library() -> Design {
        let top: String = piperine_language::pom::StandardLibrary::paths()
            .filter_map(|path| {
                let inside = path.strip_prefix("std/")?.strip_suffix(".msl")?;
                let inside = inside.strip_suffix("/mod").unwrap_or(inside);
                (inside != "lib").then(|| format!("std::{}", inside.replace('/', "::")))
            })
            .enumerate()
            .map(|(index, namespace)| format!("use {namespace} as namespace_{index};\n"))
            .collect();
        Design::builder().source("top.msl", top).build()
    }

    /// The design of each block of the specification that builds (valid and refused blocks; fragments are no file).
    fn corpus() -> Vec<(String, Design)> {
        SpecCorpus::corpus()
            .into_iter()
            .filter(|block| block.class != BlockClass::Fragment)
            .map(|block| (format!("{}:{}", block.file, block.line), Design::builder().source("top.msl", block.text.as_str()).build()))
            .collect()
    }

    /// Every declaration of `design`.
    fn declarations(design: &Design) -> impl Iterator<Item = DeclarationId> {
        (0..design.declaration_count()).map(|at| DeclarationId(at as u32))
    }

    /// The design as text: its serialized form and the printed source of each file.
    fn printed(design: &Design) -> String {
        let files: Vec<String> = design.files().iter().map(|file| SyntaxPrinter::print(&file.to_ast())).collect();
        format!("{}\n{}", serde_json::to_string(design).expect("a design serializes"), files.join("\n"))
    }

    /// Holds the index of `design` to the scan for every declaration; the count of non-empty answers.
    fn compare(at: &str, design: &Design) -> usize {
        let scan = ImplementationScan::new(design);
        let mut answered = 0;
        for target in IndexedDesigns::declarations(design) {
            let expected = scan.impls_of(target);
            assert_eq!(design.implementations().of(target), expected.as_slice(), "{at}: the impls of declaration {target:?}");
            answered += usize::from(!expected.is_empty());
        }
        answered
    }
}

#[test]
fn the_impl_index_answers_what_the_scan_answers() {
    let library = IndexedDesigns::whole_library();
    assert!(library.diagnostics().is_empty(), "{:?}", library.diagnostics());
    let in_library = IndexedDesigns::compare("the standard library", &library);
    assert!(in_library > 0, "some types of the library have impls");
    let mut in_corpus = 0;
    for (at, design) in IndexedDesigns::corpus() {
        in_corpus += IndexedDesigns::compare(&at, &design);
    }
    assert!(in_corpus > in_library, "the corpus adds impls of its own: {in_corpus} answered");
}

#[test]
fn the_declarations_are_visited_once_for_any_count_of_questions() {
    for questions in [1, 1_000] {
        let design = IndexedDesigns::whole_library();
        let targets: Vec<DeclarationId> = IndexedDesigns::declarations(&design).collect();
        for target in targets.iter().cycle().take(questions) {
            let _ = design.implementations().of(*target);
        }
        assert_eq!(design.implementations().declarations_visited(), design.declaration_count(), "{questions} questions visit each declaration once");
    }
}

#[test]
fn the_printed_pom_is_the_same_before_and_after_the_indexes() {
    for (at, design) in IndexedDesigns::corpus() {
        let before = IndexedDesigns::printed(&design);
        for target in IndexedDesigns::declarations(&design) {
            let _ = design.implementations().of(target);
        }
        assert_eq!(IndexedDesigns::printed(&design), before, "{at}: the index changed the authored design");
    }
    let source = "module T(in clk: Bit, out q: Bit = false) {}\ndigital for T {\n    on clk.rise() {\n        q <- !q;\n    }\n}\n\nmodule Top() {\n    signal clk: Bit = false;\n    signal q: Bit;\n    let t = T(clk, q);\n}\n";
    let design = Design::builder().source("top.msl", source).build();
    let before = IndexedDesigns::printed(&design);
    if let Err(refused) = Elaborator::new(&design).run("Top") {
        panic!("the flop elaborates: {refused:?}");
    }
    assert!(design.implementations().declarations_visited() > 0, "the elaboration built the index");
    assert_eq!(IndexedDesigns::printed(&design), before, "the elaboration and its indexes changed the authored design");
}

#[test]
fn a_module_loaded_on_demand_is_in_the_index() {
    let design = Design::builder()
        .std_source("std/lib.msl", format!("pub mod prelude;\npub mod spared;\n{}", PomSource::inline_core()))
        .std_source("std/prelude.msl", "pub use crate::core::*;\n")
        .std_source("std/spared.msl", "pub struct Point {\n    pub x: f64,\n}\n\nimpl Point {\n    pub fn first(self) -> f64 {\n        self.x\n    }\n}\n")
        .source("top.msl", "const P: f64 = std::spared::Point { x: 1.0 }.first();\n")
        .build();
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let point = design.std_crate().find("spared::Point").expect("the namespace was read on demand").id();
    let impls = design.implementations().of(point);
    assert_eq!(impls.len(), 1, "the impl of the struct read on demand is in the index");
    assert!(matches!(design.declaration_data(impls[0]).kind, DeclarationKind::Impl(_)));
    assert_eq!(impls, ImplementationScan::new(&design).impls_of(point).as_slice());
}

#[test]
fn a_type_without_impls_has_an_empty_answer() {
    let design = Design::builder().source("top.msl", "pub struct Lonely {\n    pub x: f64,\n}\n").build();
    assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
    let lonely = design.root_crate().find("Lonely").expect("the struct").id();
    assert!(design.implementations().of(lonely).is_empty());
    assert!(ImplementationScan::new(&design).impls_of(lonely).is_empty());
}
