//! What `print` can name beyond a node: a param prints its value in every row, and an
//! instance with no potential contribution and one flow contribution prints that flow at each
//! solution; several flow contributions are `E0801`. The designs are written here from their parts.

use piperine_api::{TableCell, Failure, RequestOverrides, Project, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: 10 V over 1 kOhm then 3 kOhm, built from the parts; `Pair` has two flow contributions
/// and no potential one.
const DESIGN: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Pair(a: Electrical, b: Electrical) { g: f64 = 1m; }\nanalog for Pair { i(a) +> v(a) * g; i(b) +> v(b) * g; }\nmodule Top() {\n    signal vin: Electrical;\n    signal mid: Electrical;\n    let v1 = Vsource(vin, gnd) { dc: 10.0 };\n    let r1 = Resistor(vin, mid) { r: 1k };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n    let pr = Pair(vin, mid);\n}\n";

/// A design run with overrides, or opened without running.
struct MetadataRun;

impl MetadataRun {
    fn run(overrides: RequestOverrides) -> Result<Table, Failure> {
        MetadataRun::run_text(DESIGN, overrides)
    }

    /// The table of the design `text` run with `overrides`.
    fn run_text(text: &str, overrides: RequestOverrides) -> Result<Table, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }

    fn op(print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: print.iter().map(|s| s.to_string()).collect(), ..RequestOverrides::default() }
    }

    fn opened(text: &str, overrides: RequestOverrides) -> Session {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }
}

/// The real a cell holds.
struct RealCell;

impl RealCell {
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(v) => *v,
            other => panic!("a real, found {other:?}"),
        }
    }
}

#[test]
fn a_param_prints_its_value_in_every_row() {
    // HII-09 AC 1: `<instance>.<param>` is the value the run used, the elaborated one or a set one,
    // in the operating point and in every row of a transient
    let table = MetadataRun::run(MetadataRun::op(&["r1.r", "Top.r2.r"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows[0], [TableCell::Text("Top.r1.r".into()), TableCell::Real(1000.0)]);
    assert_eq!(table.rows[1], [TableCell::Text("Top.r2.r".into()), TableCell::Real(3000.0)]);
    let set = RequestOverrides { params: vec![("r1.r".into(), 2000.0)], ..MetadataRun::op(&["r1.r"]) };
    assert_eq!(MetadataRun::run(set).unwrap_or_else(|f| panic!("{f}")).rows[0][1], TableCell::Real(2000.0));
    let tran = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print_step: Some(5e-7), params: vec![("r1.r".into(), 2000.0)], print: vec!["r1.r".into(), "mid".into()], ..RequestOverrides::default() };
    let table = MetadataRun::run(tran).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 3);
    for row in &table.rows {
        assert_eq!(RealCell::real(&row[1]), 2000.0, "{row:?}");
    }
}

#[test]
fn the_flow_of_a_single_flow_contribution_prints() {
    // HII-09 AC 2: `r1` has no potential contribution and one flow contribution: `i(r1)` is its
    // flow at the solution, (vin - mid) over 1 kOhm
    let table = MetadataRun::run(MetadataRun::op(&["i(r1)", "i(r2)"])).unwrap_or_else(|f| panic!("{f}"));
    // `pr` also loads `vin` and `mid`, so the expected flows come from the solved `mid`
    let (r1, r2) = (RealCell::real(&table.rows[0][1]), RealCell::real(&table.rows[1][1]));
    assert!(r1 > 0.0 && r2 > 0.0, "{table:?}");
    let (vin, mid) = (10.0, RealCell::real(&MetadataRun::run(MetadataRun::op(&["mid"])).unwrap_or_else(|f| panic!("{f}")).rows[0][1]));
    assert!((r1 - (vin - mid) / 1000.0).abs() < 1e-9, "i(r1) = {r1}");
    assert!((r2 - mid / 3000.0).abs() < 1e-9, "i(r2) = {r2}");
}

#[test]
fn a_flow_of_several_contributions_is_e0801() {
    // HII-09 AC 3: `pr` has two flow contributions and no potential one: E0801 naming the instance
    // and its contributions
    let Err(Failure::Host { code, message }) = MetadataRun::run(MetadataRun::op(&["i(pr)"])) else { panic!("several flow contributions are refused") };
    assert_eq!(code, "E0801");
    assert!(message.contains("Top.pr") && message.contains("b0.flow") && message.contains("b1.flow"), "{message}");
}

/// A design with a discrete port and a stream: a counter with a bounded param.
const PORTS: &str = "module Counter(in clk: Bit, out q: Bit<u8> = 0) { limit: f64 = 9.0 where limit > 0.0; wide: bool = true; }\ndigital for Counter { on clk.rise() { q <- q + 1; emit(\"tick\", n: q); } }\nmodule Top() {\n    signal clk: Bit = false;\n    signal q: Bit<u8>;\n    let c = Counter(clk, q) { limit: 7.0 };\n}\n";

#[test]
fn metadata_lists_every_param_with_type_value_where_and_structural() {
    // HII-10 AC 1: full path, type, value (a set one shows), `where` text or none, structural, in instance order
    let set = RequestOverrides { params: vec![("r1.r".into(), 2000.0)], ..MetadataRun::op(&[]) };
    let session = MetadataRun::opened(DESIGN, set);
    let params = session.metadata().params;
    let find = |path: &str| params.iter().find(|p| p.path == path).unwrap_or_else(|| panic!("no {path} in {params:?}"));
    let r1 = find("Top.r1.r");
    assert_eq!((r1.name.as_str(), r1.value_type.as_str(), r1.structural), ("r", "f64", false));
    assert_eq!(r1.value, TableCell::Real(2000.0), "a set value shows");
    assert!(r1.check.as_deref().is_some_and(|c| c.contains('r') && c.contains("0.0")), "{:?}", r1.check);
    assert_eq!(find("Top.r2.r").value, TableCell::Real(3000.0));
    assert_eq!(find("Top.v1.dc").check, None, "no `where` is none");
    assert_eq!(find("Top.v1.dc").value, TableCell::Real(10.0));
    let order: Vec<&str> = params.iter().map(|p| p.path.as_str()).collect();
    assert!(order.iter().position(|p| *p == "Top.v1.dc") < order.iter().position(|p| *p == "Top.r1.r"), "instance order: {order:?}");
}

#[test]
fn metadata_lists_ports_and_streams() {
    // HII-10 AC 2: the top's ports with direction and type in declaration order, and every stream
    // with its fields and types
    let session = MetadataRun::opened(PORTS, MetadataRun::op(&[]));
    let metadata = session.metadata();
    let counter: Vec<&str> = metadata.params.iter().filter(|p| p.path.starts_with("Top.c.")).map(|p| p.path.as_str()).collect();
    assert_eq!(counter, ["Top.c.limit", "Top.c.wide"]);
    assert_eq!(metadata.params[0].value, TableCell::Real(7.0));
    assert_eq!((metadata.params[1].value_type.as_str(), &metadata.params[1].value), ("bool", &TableCell::Bool(true)));
    assert!(metadata.params[0].check.is_some());
    assert_eq!(metadata.streams.len(), 1, "{:?}", metadata.streams);
    assert_eq!(metadata.streams[0].path, "Top.c.tick");
    assert_eq!(metadata.streams[0].fields, [("n".to_string(), "u8".to_string())]);
    // the top of this design declares no port: its list is empty; a port is listed for `Counter` as a top
    assert!(metadata.ports.is_empty(), "{:?}", metadata.ports);
    let as_top = RequestOverrides { top: Some("Counter".into()), ..MetadataRun::op(&[]) };
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, PORTS).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &RequestOverrides { ..as_top }).unwrap_or_else(|f| panic!("{f}"));
    let session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let ports = session.metadata().ports;
    assert_eq!(ports.iter().map(|p| (p.name.as_str(), p.direction, p.value_type.as_str())).collect::<Vec<_>>(), [("clk", "in", "bool"), ("q", "out", "u8")]);
}

#[test]
fn metadata_runs_no_analysis() {
    // HII-10 AC 3: the session answers before `run`, and a run afterwards still gives its table
    let mut session = MetadataRun::opened(DESIGN, MetadataRun::op(&["mid"]));
    let before = session.metadata();
    assert!(!before.params.is_empty());
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 1);
}

/// A design with a bundle: a producer holds `valid` high and `data` at 5, and the top declares one `Stream` signal, joins the
/// producer to it and a consumer that holds `ready` low.
const STREAM: &str = "struct Stream { out valid: Bit, in ready: Bit, out data: Bit<u8> }\n\
module Prod(tx: Stream) { tx.valid = true; tx.data = 5; }\n\
module Cons(rx: flip Stream) { rx.ready = false; }\n\
module Top() { signal s: Stream; let p = Prod(s); let c = Cons(s); }\n";

#[test]
fn a_bundle_field_is_named_by_its_dotted_path() {
    // BN-07 AC 1, §7 rule 12: a field of a bundle is a carrier named by its path under the instance, so `s.valid` prints as
    // `Top.s.valid`, its value as the carrier holds it, and the top's own bundle port lists one port per field by path
    let table = MetadataRun::run_text(STREAM, MetadataRun::op(&["s.valid", "Top.s.data", "s.ready"])).unwrap_or_else(|f| panic!("{f}"));
    let names: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    assert_eq!(names, [&TableCell::Text("Top.s.valid".into()), &TableCell::Text("Top.s.data".into()), &TableCell::Text("Top.s.ready".into())]);
    assert_eq!(table.rows[0][1], TableCell::Bool(true), "the producer's `valid`");
    assert_eq!(table.rows[1][1], TableCell::Integer(5), "the producer's `data`");
    assert_eq!(table.rows[2][1], TableCell::Bool(false), "the consumer's `ready`");
    // the top of this design is `Prod`, its port `tx`: one entry per field, by path, with the direction the view gives
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, STREAM).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &RequestOverrides { top: Some("Prod".into()), ..MetadataRun::op(&[]) }).unwrap_or_else(|f| panic!("{f}"));
    let ports = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")).metadata().ports;
    assert_eq!(
        ports.iter().map(|p| (p.name.as_str(), p.direction, p.value_type.as_str())).collect::<Vec<_>>(),
        [("tx.valid", "out", "bool"), ("tx.ready", "in", "bool"), ("tx.data", "out", "u8")]
    );
}

/// A design with arrays of bundles: two lanes, lane 0 raised and lane 1 lowered, each echoed, and two taps of a node each,
/// held at 1 V and 2 V.
const LANES: &str = "struct Lane { out a: Bit, in b: Bit }\n\
struct Tap { p: Electrical }\n\
module Raise(tx: Lane) { level: bool = true; tx.a = level; }\n\
module Echo(rx: flip Lane) { rx.b = rx.a; }\n\
module Hold(t: Tap) { volts: f64 = 1.0; }\n\
analog for Hold { v(t.p) +> volts; }\n\
module Top() { signal lanes: [Lane; 2]; signal taps: [Tap; 2]; let r = Raise(lanes[0]) { level: true }; let q = Raise(lanes[1]) { level: false }; \
for k in 0..2 { let e = Echo(lanes[k]); } let h = Hold(taps[0]) { volts: 1.0 }; let g = Hold(taps[1]) { volts: 2.0 }; }\n";

#[test]
fn a_field_of_an_element_of_an_array_of_bundles_is_named_element_first() {
    // BN-07 AC 1, §7 rules 11 and 12: the field of an element is named as the source writes it, `lanes[1].a`, whether it is a
    // carrier (the element `1` of the array net `lanes.a`, struct of arrays) or a node (`taps[1].p`), relative or in full
    let entries = ["lanes[0].a", "Top.lanes[1].a", "lanes[1].b", "taps[1].p", "Top.taps[0].p"];
    let table = MetadataRun::run_text(LANES, MetadataRun::op(&entries)).unwrap_or_else(|f| panic!("{f}"));
    let names: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    let written = ["Top.lanes[0].a", "Top.lanes[1].a", "Top.lanes[1].b", "Top.taps[1].p", "Top.taps[0].p"].map(|name| TableCell::Text(name.into()));
    assert_eq!(names, written.iter().collect::<Vec<_>>());
    assert_eq!(table.rows[0][1], TableCell::Bool(true), "lane 0 is raised");
    assert_eq!(table.rows[1][1], TableCell::Bool(false), "lane 1 is lowered");
    assert_eq!(table.rows[2][1], TableCell::Bool(false), "the echo of lane 1 follows its `a`");
    assert!((RealCell::real(&table.rows[3][1]) - 2.0).abs() < 1e-9, "tap 1 is held at 2 V: {:?}", table.rows[3][1]);
    assert!((RealCell::real(&table.rows[4][1]) - 1.0).abs() < 1e-9, "tap 0 is held at 1 V: {:?}", table.rows[4][1]);
}

/// Two devices `g1` and `g2` of a module whose body binds `conducting` and whose `analog` block binds `id`.
const VARIABLES: &str = "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule G(d: Electrical, s: Electrical) { k: f64 = 2e-3; let conducting: bool = k > 0.0; }\nanalog for G { let id = k * v(d, s) * v(d, s); i(d, s) +> id; }\nmodule Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.5 };\n    let g1 = G(a, gnd);\n    let g2 = G(a, gnd);\n}\n";

/// A device whose `analog` block binds a `let` with the name of one of its params.
const SHADOWED: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\npub module G(d: Electrical, s: Electrical) { gm: f64 = 1e-3; }\nanalog for G { let gm = 2.0 * v(d, s); i(d, s) +> gm * 1e-3; }\nmodule Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.5 };\n    let g = G(a, gnd);\n}\n";

/// A diode of the standard library behind a source.
const DIODE: &str = "use std::spice::diode::Diode;\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 0.6 };\n    let d1 = Diode(a, gnd);\n}\n";

/// The operating-point variables a session of a design lists.
struct ListedVariables;

impl ListedVariables {
    /// The path and type of each variable `text` lists, in the order listed.
    fn of(text: &str) -> Vec<(String, String)> {
        let session = MetadataRun::opened(text, MetadataRun::op(&[]));
        session.metadata().operating_point_variables.into_iter().map(|variable| (variable.path, variable.value_type)).collect()
    }
}

#[test]
fn operating_point_variables_are_listed_in_instance_order_with_their_types() {
    // HAN-10 AC 1: instance order, then the order the body lists them: its body `let`s, then those of `analog`
    let want = [("Top.g1.conducting", "bool"), ("Top.g1.id", "f64"), ("Top.g2.conducting", "bool"), ("Top.g2.id", "f64")];
    assert_eq!(ListedVariables::of(VARIABLES), want.map(|(path, ty)| (path.to_string(), ty.to_string())));
}

#[test]
fn a_shadowing_analog_let_is_listed_under_analog() {
    // HAN-10 AC 2: `Top.g.gm` is the param, so the `let` is `Top.g.analog.gm`
    assert_eq!(ListedVariables::of(SHADOWED), [("Top.g.analog.gm".to_string(), "f64".to_string())]);
}

#[test]
fn every_listed_operating_point_variable_prints() {
    // HAN-10 AC 4: each listed path, named by `print`, is a row of the operating point
    for design in [VARIABLES, SHADOWED, DIODE] {
        let paths: Vec<String> = ListedVariables::of(design).into_iter().map(|(path, _)| path).collect();
        assert!(!paths.is_empty(), "{design}");
        let print: Vec<&str> = paths.iter().map(String::as_str).collect();
        let table = MetadataRun::run_text(design, MetadataRun::op(&print)).unwrap_or_else(|f| panic!("{f}"));
        let printed: Vec<TableCell> = table.rows.iter().map(|row| row[0].clone()).collect();
        assert_eq!(printed, paths.iter().cloned().map(TableCell::Text).collect::<Vec<_>>(), "{design}");
    }
}

#[test]
fn a_design_without_variables_lists_none() {
    // HAN-10 AC 5: the parts of `tran_rc` bind no `let` in their bodies or their `analog` blocks
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/tran_rc.msl");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("TranRc".into()), ..MetadataRun::op(&[]) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.metadata().operating_point_variables, []);
}
