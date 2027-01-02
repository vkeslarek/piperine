//! Scope: chapter 21 of the Book, "From source to solver": the
//! divider the chapter runs and the diode it can be swapped for, run through `piperine::`; the printed
//! intermediate form, the generated Rust and the library the compiled design loads; the three compiler
//! codes a source can raise (`P0001` to `P0003`; `P0004` is an internal error no source raises); the
//! fault a digital `if` on an unknown value gives; and the comparison with ngspice the chapter
//! describes (a twin and a scenario test per circuit, the reverse-bias sweep measured against ngspice).
//! Each test opens with the inventory ids it holds, from `tests/book/inventory.tsv`.

use crate::support;

use std::path::{Path, PathBuf};

use piperine::{TableCell, RequestOverrides, Project, Session};
use piperine_cli::{Cli, Invocation};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;
use piperine_parity::compile_cache::FreshCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::corpus::{Corpus, Twin};
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use support::chapter::Chapter;
use support::faulty::Faulty;
use support::model::Model;
use support::printed::Printed;
use support::refusal::Refusal;

/// The divider of the chapter, laid out as the chapter says: `divider.msl` is the block, `devices.msl`
/// is the library the twin of the same circuit loads.
struct Divider;

impl Divider {
    /// The model: the block `compiler#1` beside the twin's `devices.msl`.
    fn model(chapter: &Chapter) -> Model {
        let devices = std::fs::read_to_string(Corpus::of_repository().twin("divider").directory().join("devices.msl")).expect("the twins' devices.msl");
        Model::written("divider.msl", &format!("{}\n", chapter.text("compiler#1"))).with_source("devices.msl", &devices)
    }

    /// The operating point of the top `Divider`.
    fn operating_point() -> RequestOverrides {
        Faulty::operating_point_of("Divider")
    }
}

/// The files a session built into its own cache directory: the source the compiled design printed and
/// the library it compiled from it.
struct BuiltFiles {
    /// Every file under the cache, by path.
    files: Vec<PathBuf>,
    /// The cache directory, removed when this value is dropped.
    _cache: FreshCache,
}

impl BuiltFiles {
    /// Opens a session of `model` building into a new cache directory.
    fn of(model: &Model, overrides: &RequestOverrides) -> BuiltFiles {
        let cache = FreshCache::seeded();
        let project = Project::file(model.opened_path()).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &RequestOverrides { ..overrides.clone() }).unwrap_or_else(|failure| panic!("{failure}"));
        Session::open(&project, &spec, &cache.settings()).unwrap_or_else(|failure| panic!("{failure}"));
        let mut files = Vec::new();
        Self::collect(cache.path(), &mut files);
        BuiltFiles { files, _cache: cache }
    }

    /// Adds every file under `directory` to `files`.
    fn collect(directory: &Path, files: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(directory).expect("a readable cache directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                Self::collect(&path, files);
            } else {
                files.push(path);
            }
        }
    }

    /// The design's own files, `design.rs` and the library beside it, not the shared ABI crate's.
    fn of_the_design(&self, name: &str) -> Vec<&PathBuf> {
        self.files.iter().filter(|path| path.file_name().is_some_and(|file| file == name) && !path.to_string_lossy().contains("/abi-")).collect()
    }
}

/// The twin of a circuit of the chapter's comparison table, and the command of its scenario.
struct Circuit;

impl Circuit {
    /// The overrides of the twin's `.command`, parsed as the binary parses it.
    fn overrides(twin: &Twin) -> RequestOverrides {
        let line = std::iter::once("piperine".to_string()).chain(twin.command_arguments());
        match Cli::parse(line) {
            Ok(Invocation::Run { overrides, .. }) => overrides,
            Ok(other) => panic!("{}: the command is a `{}`, not a `run`", twin.name(), other.name()),
            Err(error) => panic!("{}: the command does not parse: {error}", twin.name()),
        }
    }

    /// The twin's model run as its command asks: the twin's own `.msl` and `devices.msl`, copied.
    fn model(twin: &Twin) -> Model {
        let model = std::fs::read_to_string(twin.model()).expect("the twin's model");
        let devices = std::fs::read_to_string(twin.directory().join("devices.msl")).expect("the twins' devices.msl");
        let file = twin.model().file_name().map(|name| name.to_string_lossy().into_owned()).expect("a file name");
        Model::written(&file, &model).with_source("devices.msl", &devices)
    }
}

#[test]
fn the_divider_puts_mid_at_7_5_volts_and_ngspice_prints_the_same() {
    // compiler#1 (run): the divider, a 10 V source over 1k and 3k; compiler~05f756b4 "Its operating point
    // puts mid at 7.5 V, the same number ngspice prints for the same circuit."
    let chapter = Chapter::read();
    let ran = Divider::model(&chapter).run(Divider::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    let mid = ran.signal("Divider.mid");
    assert!((mid - 7.5).abs() < 1e-9, "10 V * 3k / (1k + 3k): {mid}");
    match Ngspice::from_environment().run("divider") {
        NgspiceReference::Golden(golden) => {
            let wanted = golden.printed("v(mid)");
            assert!((wanted - 7.5).abs() < 1e-9, "ngspice prints the same number: {wanted}");
            ToleranceContract::DC_VOLTAGE.assert(&Point::new("divider", "v(mid)", Coordinate::OperatingPoint), wanted, mid);
        }
        NgspiceReference::Skipped => {}
    }
}

#[test]
fn the_diode_with_a_limited_junction_settles_where_the_junction_equation_says() {
    // compiler#7 (run): `Diode`, `limit(..)`, `gmin()` and the `ddt` of the charge `cj0 * vd`: fed from 5 V through 1k, its
    // node settles where the current of the resistor is the junction's (is = 1e-14, n = 1, 300.15 K)
    let chapter = Chapter::read();
    let before = "module Vdc(p: Electrical) { dc: f64 = 1.0; }\nanalog for Vdc { v(p) +> dc; }\nmodule R(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for R { i(p, n) +> v(p, n) / r; }\nmodule Diode(a: Electrical, k: Electrical) { n: f64 = 1.0; is: f64 = 1e-14; cj0: f64 = 0.0; signal q: Charge; }\n";
    let after = "module Top() { signal s: Electrical; signal a: Electrical; let v = Vdc(s) { dc: 5.0 }; let r = R(s, a); let d = Diode(a, gnd); }\n";
    let ran = chapter.wrapped("diode.msl", before, "compiler#7", after).run(Faulty::operating_point_of("Top")).unwrap_or_else(|failure| panic!("{failure}"));
    let a = ran.signal("Top.a");
    let thermal = 1.380649e-23 * 300.15 / 1.602176634e-19;
    let through_resistor = (5.0 - a) / 1000.0;
    let through_junction = 1e-14 * ((a / thermal).exp() - 1.0) + 1e-12 * a;
    assert!((through_resistor - through_junction).abs() <= 0.01 * through_resistor, "{through_resistor:e} A through the resistor, {through_junction:e} A through the junction at {a} V");
}

#[test]
fn the_compiled_design_prints_one_source_file_and_loads_the_library_it_builds() {
    // compiler~931761f9 "The Rust backend prints the whole design as one Rust source file, compiles it
    // with the rustc it finds on the machine, and loads the library through the device ABI."; compiler~b2ec4139 "The block is generic over a number type, and it returns the current together with its two
    // derivatives."
    let chapter = Chapter::read();
    let built = BuiltFiles::of(&Divider::model(&chapter), &Divider::operating_point());
    let sources = built.of_the_design("design.rs");
    assert_eq!(sources.len(), 1, "one source file for the whole design: {:?}", built.files);
    assert_eq!(built.of_the_design("libdesign.so").len(), 1, "and the library compiled from it, beside it");
    let source = std::fs::read_to_string(sources[0]).expect("the generated source");
    assert!(source.contains("use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};"), "the library is loaded through the device ABI");
    assert!(source.contains("// Resistor.analog, the constants and slopes of its affine terms @ devices.msl:4:1"), "every item names the MSL it came from, as the listing of compiler#3 says");
    assert!(source.contains("// contribution to i(p, n), branch b0 @ devices.msl:8:34"), "and the position of the contribution inside it");
    assert!(source.contains("fn terms_affine_block<R: RuntimeReal>(p: R, n: R, r: R) -> ([R; 1], [R; 2]) {"), "the block is generic over a number type and returns the current with its derivatives");
    assert!(source.contains("let b0_flow_ = (p - n) / r;"), "the current of the resistor, over any number type");
    assert!(source.contains("let b0_flow_dn0_ = R::constant(1.0) / r;") && source.contains("let b0_flow_dn1_ = R::constant(1.0) / r * R::constant(-1.0);"), "the two derivatives are written out from the equation");
}

#[test]
fn a_compiler_code_says_what_the_chapter_says() {
    // compiler~79f44db1 "P0001": valid MSL the compiler cannot run yet, naming the construct;
    // (`P0002`, a value of the wrong type, is gone: a mismatch is `E0180` of chapter 11, PI-06.)
    // compiler~79f44fb1 "P0003": the top module asked for does not exist. (compiler~79f44ab1 "P0004" is
    // a bug of Piperine no source raises: a `prose` row.)
    // the example is an `extern` module, valid MSL the compiler refuses by name until `foreign-models` runs it; a param of a function type was
    // the example until `spec-closure` T853 ran it, a `str` param until T287, an array of module templates
    // until `generics` phase E ran it, a bundle until `resolved-nets-bundles` ran it, a module template as a value (`R { r: 2.0 }`, §8.4) until `generics` phase D ran it, and a generic module until phase C
    let foreign = "#[link(\"x.osdi\", model = \"x\")]\nextern \"osdi\" module X(a: Electrical) { }\nmodule Top() { signal a: Electrical; let x = X(a); }\n";
    let given = Refusal::of(Model::written("m.msl", foreign).run(Faulty::operating_point_of("Top")), "compiler~79f44db1");
    assert!(given.iter().any(|(code, message)| code == "P0001" && message == "`extern \"osdi\" module` is not supported yet"), "P0001 names the construct it cannot run: {given:?}");
    Refusal::expect(Model::written("m.msl", "module Top() { }\n").run(Faulty::operating_point_of("Nope")), "compiler~79f44fb1", "P0003", "`Nope` is not a module of the root crate");
}

#[test]
fn a_digital_if_runs_the_arm_its_condition_selects_and_only_that_arm_commits() {
    // compiler chapter, "Digital code reads the same way: a reaction is a function whose commits go out
    // together when it ends, and an if runs one arm, the one its condition selects, and only that arm
    // commits." (`d` is false: the arm that commits `true` to `q` does not run, so `q` keeps the `false`
    // it started at; with `d` true the arm runs and `q` reads true)
    let run = |first: &str| {
        let source = format!("module Top() {{ signal d: Bit = {first}; signal q: Bit = false; }}\ndigital for Top {{ on at(1u) {{ if d {{ q <- true; }} }} }}\n");
        let ran = Model::written("m.msl", &source).run(Faulty::transient_of_top(3e-6, None)).unwrap_or_else(|failure| panic!("{failure:#}"));
        let column = ran.table.columns.iter().position(|name| name == "Top.q").expect("the table shows q");
        ran.table.rows.last().expect("a last row")[column].clone()
    };
    assert_eq!(run("false"), TableCell::Bool(false), "the arm did not run");
    assert_eq!(run("true"), TableCell::Bool(true), "the arm ran");
}

#[test]
fn the_intermediate_form_prints_in_a_stable_form() {
    // compiler~696ad77d "It is an object model, not a text format, but it prints in a stable form for
    // reading and for tests.": the same source prints the same text, in two elaborations
    let chapter = Chapter::read();
    let model = Divider::model(&chapter);
    let print = || {
        let design = Design::load(model.opened_path());
        assert!(design.diagnostics().is_empty(), "the divider is sound: {:?}", design.diagnostics().iter().map(|found| &found.diagnostic.message).collect::<Vec<_>>());
        let ir = Elaborator::new(&design).run("Divider").unwrap_or_else(|failure| panic!("{failure:?}"));
        ir.print_structural()
    };
    let first = print();
    assert!(first.contains("Resistor") && first.contains("Vsource"), "the print names the bodies: {first}");
    assert_eq!(first, print(), "the same text twice");
}

#[test]
fn every_circuit_of_the_comparison_table_has_a_twin_and_a_scenario_test() {
    // compiler~0f9a1fec "Every circuit the path runs has a twin written for ngspice, and a test runs both and
    // compares every printed number.": the six circuits of the table, each a twin with its netlist and the
    // command that runs it, and a test of `tests/scenarios.rs` named after it
    let scenarios = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scenarios.rs")).expect("tests/scenarios.rs");
    for name in ["divider", "isrc_r", "diode_series", "diode_iv", "diode_rev", "ac_rc", "tran_rc"] {
        let twin = Corpus::of_repository().twin(name);
        for file in [twin.model(), twin.netlist(), twin.command()] {
            assert!(file.is_file(), "{name}: {} is missing", file.display());
        }
        assert!(scenarios.contains(&format!("fn {name}() {{")), "{name}: no scenario test compares it with ngspice");
    }
}

#[test]
fn the_reverse_bias_sweep_goes_down_to_minus_20_volts() {
    // compiler~a16be3e7 "Diode under reverse bias to −20 V": the twin sweeps the source from -1 V to -20 V
    let twin = Corpus::of_repository().twin("diode_rev");
    let ran = Circuit::model(&twin).run(Circuit::overrides(&twin)).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(ran.table.rows.len(), 20, "-1 V to -20 V in steps of 1 V");
    assert_eq!(ran.cell(0, "DiodeRev.v1.dc"), &TableCell::Real(-1.0));
    assert_eq!(ran.cell(19, "DiodeRev.v1.dc"), &TableCell::Real(-20.0));
}

#[test]
fn the_reverse_sweep_worst_difference_is_the_one_the_book_prints() {
    // compiler~9a4d0af4 "2.4 × 10−15 A": the table gives the worst difference of the reverse-bias sweep
    // from ngspice, measured with the harness; it stays inside the 1 pA floor of the chapter's tolerance.
    // compiler~0e2e4942 compiler~0322d60c: the difference is ngspice's rounding: against the closed form of the circuit,
    // `(is + gmin |v|) / (1 + gmin)` through 1 ohm, Piperine is within 1e-18 A and ngspice off by the whole difference
    let twin = Corpus::of_repository().twin("diode_rev");
    let ran = Circuit::model(&twin).run(Circuit::overrides(&twin)).unwrap_or_else(|failure| panic!("{failure}"));
    let NgspiceReference::Golden(golden) = Ngspice::from_environment().run("diode_rev") else { return };
    let wanted = golden.real("diode_rev_sweep");
    assert_eq!(wanted.len(), ran.table.rows.len(), "one row per sweep value");
    let worst = wanted.iter().enumerate().map(|(row, (_, current))| (current - ran.real(row, "i(DiodeRev.v1)")).abs()).fold(0.0, f64::max);
    Printed::holds("2.4e-15", worst, "the worst difference of the reverse-bias sweep, in amperes");
    assert!(worst <= ToleranceContract::DC_CURRENT.floor(), "the worst difference {worst:e} A is inside the floor");
    let largest = |errors: Vec<f64>| errors.into_iter().fold(0.0, f64::max);
    let exact = |volts: f64| (1e-14 + 1e-12 * volts.abs()) / (1.0 + 1e-12);
    let own = largest((0..wanted.len()).map(|row| (ran.real(row, "i(DiodeRev.v1)") - exact(ran.real(row, "DiodeRev.v1.dc"))).abs()).collect());
    let reference = largest(wanted.iter().map(|(volts, current)| (current - exact(*volts)).abs()).collect());
    assert!(own < 1e-18, "Piperine is {own:e} A from the closed form");
    Printed::holds("2.4e-15", reference, "ngspice's distance from the closed form, in amperes");
}
