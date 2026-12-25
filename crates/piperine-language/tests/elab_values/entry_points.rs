//! Scope: the entry point of `piperine_language::elaboration`: `Elaborator::run` returns the
//! front-end and type-check diagnostics unchanged and no `Ir`, refuses an unknown top
//! with one diagnostic naming it, and returns a checked `Ir` for a clean top. The M1 corpus (the
//! six twins of `tests/e2e/twins/`) elaborates with no diagnostic to the IR pinned in
//! `tests/fixtures/elab/*.txt`; elaboration is deterministic, leaves the design unchanged, and
//! every diagnostic carries a code, a span inside its source and, about an instance, its path.


use std::path::PathBuf;

use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::arena_paths::ArenaPaths;
use piperine_language_fixtures::charge_locals::ChargeLocals;
use piperine_language_fixtures::observable_lines::ObservableLines;

/// The six twins of `tests/e2e/twins/` and the module each places.
const TWINS: &[(&str, &str)] = &[("divider", "Divider"), ("diode_iv", "DiodeIv"), ("diode_series", "DiodeSeries"), ("ac_rc", "AcRc"), ("tran_rc", "TranRc"), ("isrc_r", "IsrcR")];

/// Files read from disk by the tests of this target.
struct Disk;

impl Disk {
    fn twin(file: &str) -> Design {
        let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "tests", "e2e", "twins", &format!("{file}.msl")].iter().collect();
        Design::builder().root_file(path).build()
    }

    fn read(parts: &[&str]) -> String {
        let path: PathBuf = std::iter::once(env!("CARGO_MANIFEST_DIR")).chain(parts.iter().copied()).collect();
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }
}

#[test]
fn front_end_diagnostics_are_returned_without_an_ir() {
    // The design itself holds a diagnostic (a malformed param): handed back as it is.
    let design = SourceElaboration::design("module Top() { x: f64 = ; }");
    assert!(!design.diagnostics().is_empty(), "the source must hold a diagnostic");
    let err = Elaborator::new(&design).run("Top").expect_err("no Ir for a design with diagnostics");
    assert_eq!(err, design.diagnostics().to_vec());

    // The design is clean, the type check is not: its diagnostic comes back, and no Ir.
    let design = SourceElaboration::design("module Top() { x: f64 = true; }");
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let err = Elaborator::new(&design).run("Top").expect_err("a bool default of an f64 param");
    assert_eq!(SourceElaboration::codes(&err), ["E0180"]);
}

#[test]
fn an_unknown_top_is_one_diagnostic() {
    let design = SourceElaboration::design("module Top() { }");
    let err = Elaborator::new(&design).run("Missing").expect_err("no such module");
    assert_eq!(err.len(), 1);
    assert!(err[0].diagnostic.message.contains("Missing"), "{}", err[0].diagnostic.message);
}

#[test]
fn an_empty_top_is_one_body_and_one_instance() {
    let ir = SourceElaboration::ir("module Top() { }", "Top");
    assert_eq!(ir.bodies().count(), 1);
    assert_eq!(ir.instances().count(), 1);
    assert_eq!(ir.top().path(), "Top");
}

#[test]
fn the_twins_elaborate_without_diagnostics() {
    for (file, top) in TWINS {
        let design = Disk::twin(file);
        assert!(design.diagnostics().is_empty(), "{file}: {:?}", SourceElaboration::codes(design.diagnostics()));
        let ir = Elaborator::new(&design).run(top).unwrap_or_else(|d| panic!("{file}: {d:?}"));
        assert_eq!(ir.top().path(), *top, "{file}");
    }
}

#[test]
fn a_twin_elaborates_to_a_checked_ir() {
    for (file, top) in TWINS {
        let design = Disk::twin(file);
        let ir = Elaborator::new(&design).run(top).unwrap_or_else(|d| panic!("{file}: {d:?}"));
        assert!(ir.check().is_empty(), "{file}: {:?}", ir.check());
        let golden = Disk::read(&["tests", "fixtures", "elab", &format!("{file}.txt")]);
        assert_eq!(ir.print_structural(), golden, "{file}: the printed IR differs from tests/fixtures/elab/{file}.txt");
    }
    // `r#out` is a held node (§16 H1): its initial potential is 0 and no other node has one.
    let design = Disk::twin("tran_rc");
    let ir = Elaborator::new(&design).run("TranRc").unwrap_or_else(|d| panic!("{d:?}"));
    let out = ir.node_at("TranRc.out").expect("the node `out`");
    assert_eq!(out.initial_value().map(|r| r.get()), Some(0.0));
    assert_eq!(ir.node_at("TranRc.vin").expect("the node `vin`").initial_value(), None);
}

#[test]
fn the_design_is_unchanged_by_elaboration() {
    for (file, top) in TWINS {
        let design = Disk::twin(file);
        let before = design.dump();
        let diagnostics = design.diagnostics().to_vec();
        Elaborator::new(&design).run(top).unwrap_or_else(|d| panic!("{file}: {d:?}"));
        assert_eq!(design.dump(), before, "{file}");
        assert_eq!(design.diagnostics(), diagnostics.as_slice(), "{file}");
    }
}

#[test]
fn elaborating_twice_prints_the_same_text() {
    for (file, top) in TWINS {
        let design = Disk::twin(file);
        let first = Elaborator::new(&design).run(top).unwrap_or_else(|d| panic!("{file}: {d:?}"));
        let second = Elaborator::new(&design).run(top).unwrap_or_else(|d| panic!("{file}: {d:?}"));
        assert_eq!(first.print_structural(), second.print_structural(), "{file}");
        assert_eq!(first.to_string(), second.to_string(), "{file}: the full text, origins included");
    }
}

#[test]
fn device_bodies_match_the_ir_goldens() {
    let devices = Disk::read(&["..", "..", "tests", "e2e", "twins", "devices.msl"]);
    let top = "mod devices;\nuse devices::*;\nmodule Top() {\n    signal a: Electrical;\n    let r = Resistor { r: 1k }(a, gnd);\n    let c = Capacitor { c: 1e-12 }(a, gnd);\n    let v = Vsource { dc: 1.0 }(a, gnd);\n    let i = Isource { }(a, gnd);\n    let d = Diode { }(a, gnd);\n}\n";
    let design = Design::builder().source("top.msl", top).source("devices.msl", devices).build();
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let ir = Elaborator::new(&design).run("Top").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let (text, observables) = ObservableLines::split(&ir.print_structural());
    assert_eq!(observables, ObservableLines::devices(), "the charge of the capacitor, the named `let`s of the diode and its charge");
    // a reference to the type arena is compared by the path of its type: the design holds the types of `std` its nets read
    // before the `Option<f64>` of the diode, the hand-built golden only that one (T250, C148)
    let text = ArenaPaths::named(&text);
    let blocks = |text: &str| -> std::collections::BTreeMap<String, String> {
        let mut out = std::collections::BTreeMap::new();
        let mut head = String::new();
        for line in text.lines() {
            if line.starts_with("body ") || line.starts_with("fn ") || line.starts_with("nature ") {
                head = line.split('(').next().unwrap_or(line).to_string();
            } else if !line.starts_with("  ") {
                head.clear();
            }
            if !head.is_empty() {
                let entry: &mut String = out.entry(head.clone()).or_default();
                entry.push_str(line);
                entry.push('\n');
            }
        }
        out
    };
    let ours = blocks(&text);
    for file in ["resistor", "capacitor", "vsource", "isource", "diode"] {
        let golden = ArenaPaths::named(&ChargeLocals::named(&Disk::read(&["..", "piperine-ir", "tests", "golden", &format!("{file}.txt")])));
        let theirs = blocks(&golden);
        assert!(!theirs.is_empty(), "{file}");
        for (head, block) in &theirs {
            assert_eq!(ours.get(head), Some(block), "`{head}` of {file}.txt");
        }
    }
}

#[test]
fn every_diagnostic_has_code_span_and_path() {
    // One negative source per rule of ELAB-02 to ELAB-06 that names an instance or not: each
    // diagnostic has a code, a span inside the source and, about an instance, its path.
    let leaf = "module Leaf() { r: f64 where r > 0.0; }\n";
    let cases: [(&str, String, Option<&str>); 6] = [
        ("E0317", format!("{leaf}module Top() {{ let r1 = Leaf {{ r: -1.0 }}(); }}"), Some("Top.r1.r")),
        ("E0319", "module Leaf() { r: f64; }\nmodule Top() { let l = Leaf { }(); }".to_string(), Some("Top.l")),
        ("E0341", "module Loop() { let again = Loop { }(); }\nmodule Top() { let l = Loop { }(); }".to_string(), Some("Top.l.again")),
        // a template outside a placement is a value now (GN-21), so the unsupported pin is another form: an `extern` module
        ("P0001", "#[link(\"x.osdi\", model = \"x\")]\nextern \"osdi\" module X(p: Electrical) { }\nmodule Top() { signal a: Electrical; let x = X(a); }".to_string(), None),
        ("E0241", "module M(p: Electrical) { }\nanalog for M { i(p, p) +> 1.0; }\nmodule Top() { signal s: Electrical; let m = M { }(s); }".to_string(), None),
        ("E0415", "module M(p: Electrical, n: Electrical) { }\nanalog for M { i(p, n) +> 1.0; v(p, n) +> 1.0; }\nmodule Top() { signal s: Electrical; let m = M { }(s, gnd); }".to_string(), None),
    ];
    for (code, src, path) in &cases {
        let err = SourceElaboration::run(src, "Top").expect_err(code);
        assert!(err.iter().any(|d| d.diagnostic.code == *code), "{code}: {:?}", SourceElaboration::codes(&err));
        for d in &err {
            let span = d.diagnostic.span();
            assert!(span.start < span.end && span.end <= src.len(), "{code}: a span inside the source, got {span:?}");
            assert!(!d.diagnostic.code.is_empty() && !d.diagnostic.message.is_empty(), "{code}");
        }
        if let Some(path) = path {
            let d = err.iter().find(|d| d.diagnostic.code == *code).expect("the diagnostic");
            assert!(d.diagnostic.message.contains(path), "{code}: `{}` names no `{path}`", d.diagnostic.message);
        }
    }
}

/// An RC whose input is the top's node port, over the twins' devices.
struct RcTop;

impl RcTop {
    /// The source of the top: an RC with its input the top's node port.
    const SOURCE: &'static str = "mod devices;\nuse devices::*;\nmodule Top(vin: Electrical) {\n    signal r#out: Electrical;\n    let r1 = Resistor { r: 1000.0 }(vin, r#out);\n    let c1 = Capacitor { c: 1e-9 }(r#out, gnd);\n}\n";

    /// The design of `SOURCE` with the twins' devices, which must have no diagnostics.
    fn design() -> Design {
        let devices = Disk::read(&["..", "..", "tests", "e2e", "twins", "devices.msl"]);
        let design = Design::builder().source("top.msl", Self::SOURCE).source("devices.msl", devices).build();
        assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
        design
    }
}

#[test]
fn a_function_lowered_after_the_sources_of_a_top_with_ports_reads_its_own_expressions() {
    // §8.6: any module is a top. The sources of its ports enter the IR before the functions of a layout written by hand are lowered, and
    // what these add is counted after what the sources added
    let source = "\
enum Side { Left, Right }
impl Repr for Side {
    const WIDTH: u32 = 1;
    fn encode(self) -> [bool; 1] { [match self { Side::Left => false, Side::Right => true }] }
    fn decode(levels: [bool; 1]) -> Option<Side> { Some(if levels[0] { Side::Right } else { Side::Left }) }
}
fn level(side: Side) -> f64 { match side { Side::Left => 1.0, Side::Right => 2.0 } }
module Leaf(p: Electrical) { side: Side = Side::Right; }
analog for Leaf { v(p, gnd) +> level(side); }
";
    let ir = SourceElaboration::ir(source, "Leaf");
    assert_eq!(ir.check(), vec![], "a top with ports elaborates to a well-formed IR:\n{ir}");
}

#[test]
fn a_top_node_port_gets_one_host_source_instance() {
    // PI-07 AC 1-4, design D8: one instance of the IR body `HostSource` per node port, at
    // `<top>.<port>.source`, its node the port's node `Top.vin`; the body is a potential source to
    // `gnd` with the params of one segment and an `ac_stim` site
    let design = RcTop::design();
    let ir = Elaborator::new(&design).run("Top").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let sources: Vec<_> = ir.instances().filter(|i| i.body().name() == "HostSource").collect();
    assert_eq!(sources.len(), 1, "one source per node port");
    let source = &sources[0];
    assert_eq!(source.path(), "Top.vin.source");
    assert_eq!(source.parent().map(|p| p.path()), Some("Top"));
    assert_eq!(source.node(0).map(|n| n.path()), Some("Top.vin"));
    let names: Vec<&str> = source.body().params().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["mag", "phase", "t0", "v0", "t1", "v1"]);
    assert_eq!(source.body().stimuli().len(), 1, "the AC stimulus is one site");
    assert_eq!(source.body().contributions().len(), 1, "the potential across the port and gnd");
    assert_eq!(ir.top().node(0).map(|n| n.path()), Some("Top.vin"), "the top's port is a node of the design");
    // a top with no node port gets none
    let plain = SourceElaboration::ir("module Top() { }", "Top");
    assert!(plain.instances().all(|i| i.body().name() != "HostSource"));
}

#[test]
fn a_top_value_input_is_e0811() {
    // PI-07 AC 6, §23.1 rule 1: an operand of a top (a module with a result) has no host source; E0811 names it, at its name.
    // A top with no result lists carriers only, so a value type in its list is `E0324` before elaboration (CALL-06 AC 1).
    let src = "module Top(x: f64) -> f64 { x }";
    let err = SourceElaboration::run(src, "Top").expect_err("an operand on the top");
    assert_eq!(SourceElaboration::codes(&err), ["E0811"]);
    assert!(err[0].diagnostic.message.contains("`x`"), "{}", err[0].diagnostic.message);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "x");
    // with no operand to name, the refusal stands at the module's name
    let src = "module ramp() -> f64 { 1.0 }";
    let err = SourceElaboration::run(src, "ramp").expect_err("a top with a result");
    assert_eq!(SourceElaboration::codes(&err), ["E0811"]);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "ramp");
    let src = "module Top(x: f64) { }";
    let err = SourceElaboration::run(src, "Top").expect_err("a value type in the list of a top with no result");
    assert_eq!(SourceElaboration::codes(&err), ["E0324"]);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "f64");
}

#[test]
fn a_top_with_a_result_and_no_value_input_is_e0811() {
    // §8.1.14, §23.1 rule 1: a module with a result is an operator, no top, whatever its operands are: with only nodes or with none
    // `E0811` stands at its name, and no internal error (`P0004`) follows
    for src in ["module Peak(a: Electrical) -> f64 { v(a) }", "module Peak() -> f64 { 1.0 }"] {
        let err = SourceElaboration::run(src, "Peak").expect_err("an operator as the top");
        assert_eq!(SourceElaboration::codes(&err), ["E0811"], "{src}");
        assert!(err[0].diagnostic.message.contains("`Peak` has a result"), "{}", err[0].diagnostic.message);
        assert_eq!(&src[err[0].diagnostic.span().range()], "Peak", "{src}");
    }
}

#[test]
fn the_pom_keeps_a_top_with_node_ports_as_written() {
    // MD-25, PI-07: the source instance is IR only; the POM is the declarations as written
    let design = RcTop::design();
    let before = design.dump();
    let ir = Elaborator::new(&design).run("Top").expect("elaborates");
    assert!(ir.instances().any(|i| i.path() == "Top.vin.source"));
    assert_eq!(design.dump(), before, "elaboration leaves the POM as it was");
    assert!(before.contains(" vin "), "the authored port is there");
    assert!(!before.contains("HostSource") && !before.contains(" source "), "no source in the POM:\n{before}");
}
