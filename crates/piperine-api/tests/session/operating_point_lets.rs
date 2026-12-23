//! Operating-point variables by path (§21 rules 5 and 6): the host names `Top.g.id`, a named `let` at the top
//! level of the `analog` block of `g` or of its body, and a table column of `op`, `dc`, `transient` and `pss` gives its value at
//! each accepted solution, one of `ac` and `noise` its value at the operating point; a path to a `let` of a nested block or of a type with no `Repr` is `E0801`. The device `G`
//! draws `id = k·v(d, s)²` from the node `a` a source holds at `dc`, so every value has a closed form. A `let` of any type
//! with `Repr` (a `bool`, an integer, a struct, an array, an enum, a tuple) is read by its own decoding, and a body `let`
//! of a body with no `analog` block is read too.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `G` with `k = 2e-3`: its `analog` block binds the closure `half` (an elaboration value) and `id` at its top level and
/// `inner` in a nested block, and its body binds `gain = k·1k`; `Top` holds `a` at 1.5 V.
const SOURCE: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module G(d: Electrical, s: Electrical) { k: f64 = 2e-3; let gain = k * 1k; }
analog for G {
    let half = |x: f64| x * 0.5;
    let id = k * v(d, s) * v(d, s);
    if k > 0.0 { let inner = id * 2.0; i(d, s) +> half(inner); } else { i(d, s) +> id; }
}
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 1.5 };
    let g = G(a, gnd);
}
";

/// A session of `SOURCE` and the table of its run.
struct LetSession;

impl LetSession {
    /// The session of `SOURCE` under `overrides`, its top `Top`.
    fn open(overrides: RequestOverrides) -> Result<Session, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The table of a run of `analysis` printing `print`.
    fn table(overrides: RequestOverrides) -> Table {
        let mut session = LetSession::open(overrides).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The real of `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("not a real: {other:?}"),
        }
    }

    /// `id` of `G` at the potential `v`: `k·v²`.
    fn id_at(v: f64) -> f64 {
        2e-3 * v * v
    }

    /// `a` and `b` agree to the last few bits.
    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * b.abs()
    }
}

#[test]
fn sm03_ac1_host_names_top_g_id_id_named() {
    // `op`: the rows are the signals named; `Top.g.id` is `k·1.5²`, the body's `Top.g.gain` is `k·1k`
    let print = vec!["a".to_string(), "Top.g.id".to_string(), "g.gain".to_string()];
    let table = LetSession::table(RequestOverrides { analysis: Some("op".into()), print: print.clone(), ..RequestOverrides::default() });
    let labels: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    assert_eq!(labels, [&TableCell::Text("Top.a".into()), &TableCell::Text("Top.g.id".into()), &TableCell::Text("Top.g.gain".into())]);
    assert_eq!(table.rows[0][1], TableCell::Real(1.5));
    assert!(LetSession::close(LetSession::real(&table.rows[1][1]), LetSession::id_at(1.5)), "{:?}", table.rows[1]);
    assert!(LetSession::close(LetSession::real(&table.rows[2][1]), 2.0), "{:?}", table.rows[2]);

    // `dc`: one row per point of `v1.dc`, the column `Top.g.id` the value at that point
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("v1.dc".into()), from: Some(0.5), to: Some(2.0), step: Some(0.5), print: print.clone(), ..RequestOverrides::default() };
    let table = LetSession::table(sweep);
    assert_eq!(table.columns, ["Top.v1.dc", "Top.a", "Top.g.id", "Top.g.gain"]);
    assert_eq!(table.rows.len(), 4);
    for row in &table.rows {
        let v = LetSession::real(&row[0]);
        assert!(LetSession::close(LetSession::real(&row[2]), LetSession::id_at(v)), "{row:?}");
    }

    // `transient`: the column holds the value at every accepted step
    let run = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print, ..RequestOverrides::default() };
    let table = LetSession::table(run);
    assert_eq!(table.columns, ["time", "Top.a", "Top.g.id", "Top.g.gain"]);
    assert!(table.rows.len() > 1, "{table:?}");
    for row in &table.rows {
        assert!(LetSession::close(LetSession::real(&row[2]), LetSession::id_at(LetSession::real(&row[1]))), "{row:?}");
    }
}

#[test]
fn sm03_ac2_path_names_let_nested_block_let_elaboration() {
    // `inner` is a `let` of a nested block and `half` a `let` of a closure, a type with no `Repr`; `Top.g.nope` names no
    // `let`: none is listed, and the session refuses each before anything compiles
    for entry in ["Top.g.inner", "g.inner", "Top.g.half", "Top.g.nope"] {
        let overrides = RequestOverrides { analysis: Some("op".into()), print: vec![entry.to_string()], ..RequestOverrides::default() };
        match LetSession::open(overrides) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(&format!("`{entry}`")), "{message}"),
            Err(other) => panic!("E0801 for `{entry}`, found {other}"),
            Ok(_) => panic!("`{entry}` names no operating-point variable"),
        }
    }
}

/// The named `let`s of every type with `Repr`, of the `analog` block and of a body with no `analog` block (§21 rule 5 and
/// §21 rule 6): `H` binds a `bool`, an `i32`, a struct, an array and a unit enum at the top level of its block and a tuple in its
/// body; `Wrap` has no `analog` block and binds `w = r / 2` beside the `H` it places. `Top` holds `a` at 1.5 V.
const TYPED_SOURCE: &str = "#[derive(Repr, PartialEq)]
struct Pt { x: f64, n: i32 }
struct Plain { x: f64 }
#[derive(Repr, PartialEq)]
enum Mode { Low, High }
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module H(d: Electrical) { k: f64 = 2.0; g: Option<f64> = Some(4.0); let pair = (k, k > 1.0); let held = Some(k); let late = 2.0 * delay(v(d), 1n); }
analog for H {
    let up = v(d) > 1.0;
    let opt = if v(d) > 1.0 { Some(v(d)) } else { None };
    let given = g;
    let absent: Option<f64> = None;
    let plain = Plain { x: 1.5 };
    let count: i32 = -7;
    let pt = Pt { x: v(d), n: 4 };
    let arr = [v(d), 2.0 * v(d)];
    let mode = if up { Mode::High } else { Mode::Low };
    i(d, gnd) +> 1e-3 * v(d);
}
pub module Wrap(d: Electrical) { r: f64 = 4.0; let w = r * 0.5; let h = H(d); }
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 1.5 };
    let x = Wrap(a);
}
";

/// A session of `TYPED_SOURCE`.
struct TypedLets;

impl TypedLets {
    /// The table of a run of `TYPED_SOURCE` under `overrides`.
    fn table(overrides: RequestOverrides) -> Table {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("typed.msl");
        std::fs::write(&file, TYPED_SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The leaves of a composite cell, by their dotted paths.
    fn leaves(cell: &TableCell) -> Vec<(String, TableCell)> {
        match cell {
            TableCell::Composite(composite) => composite.leaves(),
            other => panic!("not a composite: {other:?}"),
        }
    }
}

#[test]
fn sm03_ac1_a_let_of_every_type_with_repr_is_read_by_path() {
    let print: Vec<String> = ["x.h.up", "x.h.count", "x.h.pt", "x.h.arr", "x.h.mode", "x.h.pair", "x.w"].iter().map(|entry| entry.to_string()).collect();
    let table = TypedLets::table(RequestOverrides { analysis: Some("op".into()), print: print.clone(), ..RequestOverrides::default() });
    let value = |k: usize| &table.rows[k][1];
    assert_eq!(value(0), &TableCell::Bool(true), "`up`: 1.5 > 1");
    assert_eq!(value(1), &TableCell::Integer(-7), "`count`");
    assert_eq!(TypedLets::leaves(value(2)), [("x".to_string(), TableCell::Real(1.5)), ("n".to_string(), TableCell::Integer(4))]);
    assert_eq!(TypedLets::leaves(value(3)), [("[0]".to_string(), TableCell::Real(1.5)), ("[1]".to_string(), TableCell::Real(3.0))]);
    assert_eq!(value(4), &TableCell::Text("High".into()), "`mode`: a unit enum is its variant's name");
    assert_eq!(TypedLets::leaves(value(5)), [("0".to_string(), TableCell::Real(2.0)), ("1".to_string(), TableCell::Bool(true))]);
    // an `Option` is its payload when it is `Some` and none when `None`, an analog `let` and a body `let` alike
    let options: Vec<String> = ["x.h.opt", "x.h.given", "x.h.absent", "x.h.held"].iter().map(|entry| entry.to_string()).collect();
    let table = TypedLets::table(RequestOverrides { analysis: Some("op".into()), print: options, ..RequestOverrides::default() });
    assert_eq!(TypedLets::leaves(&table.rows[0][1]), [(String::new(), TableCell::Text("Some".into())), ("Some.0".to_string(), TableCell::Real(1.5))], "`opt`: Some(1.5): {:?}", table.rows[0]);
    assert_eq!(TypedLets::leaves(&table.rows[1][1]), [(String::new(), TableCell::Text("Some".into())), ("Some.0".to_string(), TableCell::Real(4.0))], "`given` copies the param: {:?}", table.rows[1]);
    assert_eq!(TypedLets::leaves(&table.rows[2][1])[0], (String::new(), TableCell::Text("None".into())), "`absent`: None: {:?}", table.rows[2]);
    assert_eq!(TypedLets::leaves(&table.rows[3][1]), [(String::new(), TableCell::Text("Some".into())), ("Some.0".to_string(), TableCell::Real(2.0))], "`held` (a body let): {:?}", table.rows[3]);
    // `w` is a body `let` of `Wrap`, which has no `analog` block: its own `operating_point` writes it
    assert_eq!(value(6), &TableCell::Real(2.0), "`w` = r / 2");

    // a transient keeps each at every accepted step
    let run = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print, ..RequestOverrides::default() };
    let table = TypedLets::table(run);
    assert!(table.rows.len() > 1, "{table:?}");
    for row in &table.rows {
        assert_eq!((&row[1], &row[2], &row[7]), (&TableCell::Bool(true), &TableCell::Integer(-7), &TableCell::Real(2.0)), "{row:?}");
    }
}

#[test]
fn sm03_ac1_ac_noise_and_pss_give_the_variable_its_operating_point_value() {
    // §21 rule 6: in `Ac` and `Noise` the variable holds its value at the operating point the run is linearized at, the
    // column `<path>` beside the phasors and the densities; a kept step of a periodic orbit holds it at that step
    let frequencies = RequestOverrides { from: Some(1.0), to: Some(1e3), per_decade: Some(1), ..RequestOverrides::default() };
    let ac = LetSession::table(RequestOverrides { analysis: Some("ac".into()), print: vec!["a".into(), "g.id".into()], ..frequencies.clone() });
    assert_eq!(ac.columns, ["freq", "mag(Top.a)", "phase(Top.a)", "Top.g.id"]);
    let noise = LetSession::table(RequestOverrides { analysis: Some("noise".into()), output: Some("a".into()), print: vec!["g.id".into()], ..frequencies });
    assert_eq!(noise.columns.last().map(String::as_str), Some("Top.g.id"), "{:?}", noise.columns);
    let periodic = RequestOverrides { analysis: Some("pss".into()), period: Some(1e-6), tstab: Some(0.0), print: vec!["g.id".into()], ..RequestOverrides::default() };
    let pss = LetSession::table(periodic);
    assert_eq!(pss.columns, ["time", "Top.g.id"]);
    for (table, at) in [(&ac, 3), (&noise, noise.columns.len() - 1), (&pss, 1)] {
        assert!(!table.rows.is_empty());
        for row in &table.rows {
            assert!(LetSession::close(LetSession::real(&row[at]), LetSession::id_at(1.5)), "{row:?}");
        }
    }
}

#[test]
fn sm03_ac1_a_let_that_reads_an_array_of_carriers_is_read_by_path() {
    // §21 rule 5, ABI §7.3 condition 3: the variable's writer is an analog function and reads no array pin, so each element is
    // read through its mirror. `first` reads a constant element, `chosen` the element the carrier `at` names, `word` an element
    // of one carrier that holds an array, `all` the whole array
    let source = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
        pub module Reader() { signal mem: [Bit<u8>; 3] = [3, 5, 7]; signal at: Bit<u2> = 2; signal bus: Bit<[u8; 2]> = [9, 4];\n\
        let first = mem[0]; let chosen = mem[at]; let word = bus[1]; let all = mem; }\n\
        module Top() { signal a: Electrical; let v1 = Vsource(a, gnd); let r = Reader(); }\n";
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("reader.msl");
    std::fs::write(&file, source).expect("write");
    let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let print = ["r.first", "r.chosen", "r.word", "r.all"].map(String::from).to_vec();
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print, ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
    let value = |k: usize| &table.rows[k][1];
    assert_eq!((value(0), value(1), value(2)), (&TableCell::Integer(3), &TableCell::Integer(7), &TableCell::Integer(4)), "{table:?}");
    let all = [("[0]".to_string(), TableCell::Integer(3)), ("[1]".to_string(), TableCell::Integer(5)), ("[2]".to_string(), TableCell::Integer(7))];
    assert_eq!(TypedLets::leaves(value(3)), all);
}

#[test]
fn sm03_ac2_a_struct_that_derives_no_repr_is_no_operating_point_variable() {
    // §21 rule 5: only a value with a `Repr` is a variable; `plain` is a `Plain { x: 1.5 }` whose struct derives none, so its path names nothing
    let overrides = RequestOverrides { analysis: Some("op".into()), print: vec!["x.h.plain".into()], ..RequestOverrides::default() };
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("typed.msl");
    std::fs::write(&file, TYPED_SOURCE).expect("write");
    let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
    match Session::open(&project, &spec, &CompileCache::shared().settings()) {
        Err(Failure::Host { code: "E0801", message }) => assert!(message.contains("x.h.plain"), "{message}"),
        Err(other) => panic!("E0801 for `x.h.plain`, found {other}"),
        Ok(_) => panic!("`x.h.plain` has no `Repr`"),
    }
}

#[test]
fn sm03_ac2_sens_refuses_an_operating_point_variable_and_tf_and_pz_refuse_a_print_entry() {
    // a `sens` run differentiates nodes and flows; an operating-point variable among the printed signals is `P0010`
    let sens = RequestOverrides { analysis: Some("sens".into()), with_respect_to: vec!["v1.dc".into()], print: vec!["g.id".into()], ..RequestOverrides::default() };
    match LetSession::open(sens) {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("Top.g.id"), "{message}"),
        Err(other) => panic!("P0010 for the variable in `sens`, found {other}"),
        Ok(_) => panic!("`sens` differentiates no operating-point variable"),
    }
    // a `tf` and a `pz` run report their transfer and their poles: a printed entry is refused, never dropped
    for analysis in ["tf", "pz"] {
        let overrides = RequestOverrides { analysis: Some(analysis.into()), input: Some("v1".into()), output: Some("a".into()), print: vec!["g.id".into()], ..RequestOverrides::default() };
        match LetSession::open(overrides) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("g.id") && message.contains(analysis), "{message}"),
            Err(other) => panic!("P0010 for a printed entry of `{analysis}`, found {other}"),
            Ok(_) => panic!("`{analysis}` prints no probe"),
        }
    }
}

#[test]
fn sm03_ac2_a_body_let_that_places_a_delay_is_p0001_by_name_never_names_nothing() {
    // GAPS.md L105: `late = 2.0 * delay(v(d), 1n)` places a site, so it is not listed; the path is refused by name
    let overrides = RequestOverrides { analysis: Some("op".into()), print: vec!["x.h.late".into()], ..RequestOverrides::default() };
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("typed.msl");
    std::fs::write(&file, TYPED_SOURCE).expect("write");
    let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
    match Session::open(&project, &spec, &CompileCache::shared().settings()) {
        Err(Failure::Host { code: "P0001", message }) => assert!(message.contains("x.h.late") && message.contains("L105"), "{message}"),
        Err(other) => panic!("P0001 for `x.h.late`, found {other}"),
        Ok(_) => panic!("`x.h.late` places a delay"),
    }
}

/// `Top`: a source of 1 V at `a`, and `x`, whose body `let viaload = 2.0 * Load(d);` places a module with a result inside an
/// expression.
const VIA_LOAD_SOURCE: &str = "pub module Load(p: Electrical) -> f64 { r: f64 = 1k; v(p) / r }\n\
    pub module VoltageSource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for VoltageSource { v(p, n) +> dc; }\n\
    pub module H(d: Electrical) { let viaload = 2.0 * Load(d); let l = Load(d); let viacast = (Load(d)); }\nanalog for H { i(d, gnd) +> 1e-3 * viaload; }\n\
    module Top() {\n    signal a: Electrical;\n    let v1 = VoltageSource(a, gnd);\n    let x = H(a);\n}\n";

#[test]
fn sm03_ac2_a_body_let_that_places_a_module_with_a_result_is_p0001_naming_the_module() {
    // GAPS.md L104: `Load` is a user module with a result, inlined into `H` with no instance of its own, so `viaload` is not
    // listed; the path is refused by name, and the text names the module, never a primitive
    ViaLoad::assert_refused("viaload");
}

#[test]
fn sm03_ac2_a_body_let_bound_to_a_placement_of_a_module_with_a_result_is_p0001_naming_the_module() {
    // GAPS.md L104 and §21 rule 5: `let l = Load(d);` binds the placement itself, plain or in parentheses; its path is refused by
    // name as `viaload` is, never `E0801`
    ViaLoad::assert_refused("l");
    ViaLoad::assert_refused("viacast");
}

/// The design of `VIA_LOAD_SOURCE`, opened with one path printed.
struct ViaLoad;

impl ViaLoad {
    /// Asserts that printing `x.<name>` is `P0001` naming `Top.x.<name>`, the module `Load` and L104, never a primitive.
    fn assert_refused(name: &str) {
        let path = format!("x.{name}");
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec![path.clone()], ..RequestOverrides::default() };
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("via_load.msl");
        std::fs::write(&file, VIA_LOAD_SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        match Session::open(&project, &spec, &CompileCache::shared().settings()) {
            Err(Failure::Host { code: "P0001", message }) => {
                assert!(message.contains(&format!("Top.{path}")) && message.contains("the module `Load`") && message.contains("L104"), "{message}");
                assert!(!message.contains("primitive"), "{message}");
            }
            Err(other) => panic!("P0001 for `{path}`, found {other}"),
            Ok(_) => panic!("`{path}` places a module"),
        }
    }
}

/// `R` with the param `rd = 2` and the body `let gain = 2 rd`; its `analog` block binds `rd = rd · v(a)`, which shadows the
/// param, and `id = v(a) / 4`, which shadows nothing. `Top` holds `a` at 1.5 V.
const SHADOW_SOURCE: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module R(a: Electrical) { rd: f64 = 2.0; let gain = rd * 2.0; }
analog for R {
    let rd = rd * v(a);
    let id = v(a) / 4.0;
    i(a, gnd) +> id;
}
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 1.5 };
    let r = R(a);
}
";

/// The runs of `SHADOW_SOURCE`.
struct ShadowSession;

impl ShadowSession {
    /// The session of `SHADOW_SOURCE` printing `print` in an `op`.
    fn open(print: &[&str]) -> Result<Session, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("shadow.msl");
        std::fs::write(&file, SHADOW_SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let print = print.iter().map(|entry| entry.to_string()).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The rows `(label, value)` of an `op` printing `print`.
    fn rows(print: &[&str]) -> Vec<(TableCell, TableCell)> {
        let mut session = ShadowSession::open(print).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().map(|row| (row[0].clone(), row[1].clone())).collect()
    }
}

#[test]
fn sm24_ac1_shadowing_analog_let_is_read_under_analog() {
    // SM-24 AC 1: `Top.r.rd` is the param, 2; `Top.r.analog.rd` and the relative `r.analog.rd` are the `analog` `let`,
    // `2 · 1.5` = 3
    let rows = ShadowSession::rows(&["Top.r.rd", "Top.r.analog.rd", "r.analog.rd"]);
    assert_eq!(
        rows,
        [
            (TableCell::Text("Top.r.rd".into()), TableCell::Real(2.0)),
            (TableCell::Text("Top.r.analog.rd".into()), TableCell::Real(3.0)),
            (TableCell::Text("Top.r.analog.rd".into()), TableCell::Real(3.0)),
        ]
    );
}

#[test]
fn sm24_ac2_an_analog_let_that_shadows_nothing_reads_the_same_under_both_paths() {
    // SM-24 AC 2: `id` shadows nothing: `Top.r.id` and `Top.r.analog.id` are both `1.5 / 4`
    let rows = ShadowSession::rows(&["Top.r.id", "Top.r.analog.id"]);
    assert_eq!(
        rows,
        [(TableCell::Text("Top.r.id".into()), TableCell::Real(0.375)), (TableCell::Text("Top.r.analog.id".into()), TableCell::Real(0.375))]
    );
}

#[test]
fn sm24_ac3_analog_path_with_no_let_is_e0801() {
    // SM-24 AC 3: `analog` names the top-level `let`s of the `analog` blocks alone: no `let` `nope`, and `gain` is a body `let`
    for entry in ["Top.r.analog.nope", "Top.r.analog.gain"] {
        match ShadowSession::open(&[entry]) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(&format!("`{entry}`")), "{message}"),
            Err(other) => panic!("E0801 for `{entry}`, found {other}"),
            Ok(_) => panic!("`{entry}` names no operating-point variable"),
        }
    }
}
