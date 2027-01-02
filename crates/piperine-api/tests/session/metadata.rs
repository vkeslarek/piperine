//! What `print` can name beyond a node: a param prints its value in every row, and an
//! instance with no potential contribution and one flow contribution prints that flow at each
//! solution; several flow contributions are `E0801`. The designs are written here from their parts.

use piperine_api::{ParamStructure, At, HostValue, ParamSource, TableCell, Failure, RequestOverrides, Project, Session, Table};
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
    let set = RequestOverrides { params: vec![("r1.r".into(), HostValue::Real(2000.0))], ..MetadataRun::op(&["r1.r"]) };
    assert_eq!(MetadataRun::run(set).unwrap_or_else(|f| panic!("{f}")).rows[0][1], TableCell::Real(2000.0));
    let tran = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print_step: Some(5e-7), params: vec![("r1.r".into(), HostValue::Real(2000.0))], print: vec!["r1.r".into(), "mid".into()], ..RequestOverrides::default() };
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
fn a_flow_of_several_contributions_of_two_terminals_is_what_enters_the_first() {
    // `pr` has two terminals and two flow branches, each to ground: `i(pr)` is what enters `a`, 10 V over 1 kOhm, and the
    // other branch is read by its ends. A module of more terminals with several branches is refused (`instance_currents`)
    let table = MetadataRun::run(MetadataRun::op(&["i(pr)", "i(pr.a, gnd)"])).unwrap_or_else(|f| panic!("{f}"));
    assert!(table.rows.iter().all(|row| (RealCell::real(&row[1]) - 10e-3).abs() < 1e-12), "{table:?}");
}

/// A design with a discrete port and a stream: a counter with a bounded param.
const PORTS: &str = "module Counter(in clk: Bit, out q: Bit<u8> = 0) { limit: f64 = 9.0 where limit > 0.0; wide: bool = true; }\ndigital for Counter { on clk.rise() { q <- q + 1; emit(\"tick\", n: q); } }\nmodule Top() {\n    signal clk: Bit = false;\n    signal q: Bit<u8>;\n    let c = Counter(clk, q) { limit: 7.0 };\n}\n";

#[test]
fn metadata_lists_every_param_with_type_value_where_and_structural() {
    // HII-10 AC 1: full path, type, value (a set one shows), `where` text or none, structural, in instance order
    let set = RequestOverrides { params: vec![("r1.r".into(), HostValue::Real(2000.0))], ..MetadataRun::op(&[]) };
    let session = MetadataRun::opened(DESIGN, set);
    let params = session.metadata().params;
    let find = |path: &str| params.iter().find(|p| p.path == path).unwrap_or_else(|| panic!("no {path} in {params:?}"));
    let r1 = find("Top.r1.r");
    assert_eq!((r1.name.as_str(), r1.value_type.as_str(), r1.structure), ("r", "f64", ParamStructure::Free));
    assert_eq!(r1.value, TableCell::Real(2000.0), "a set value shows");
    assert_eq!(r1.check.as_deref(), Some("r > 0.0"));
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
    assert_eq!(ports.iter().map(|p| (p.name.as_str(), p.direction, p.value_type.as_str())).collect::<Vec<_>>(), [("clk", "in", "Bit"), ("q", "out", "Bit<u8>")]);
}

/// A top with one port, two signals of its own and a child whose signal it reads.
const WRITTEN_TYPES: &str = "module Child() { pub signal s: Bit = false; }\n\
module Top(out q: Bit) { pub signal flag: Bit = false; pub signal word: Bit<u8> = 0; let c = Child(); q = c.s; }\n";

#[test]
fn metadata_writes_a_carrier_s_type_as_the_source_does_and_lists_no_child_signal_as_a_port() {
    // §21: the items and the carriers carry the type the source writes, as the ports do; a child's signal the top reads is
    // an item of the child and no port of the top
    let metadata = MetadataRun::opened(WRITTEN_TYPES, MetadataRun::op(&[])).metadata();
    let ports: Vec<(&str, &str, &str)> = metadata.ports.iter().map(|p| (p.name.as_str(), p.direction, p.value_type.as_str())).collect();
    assert_eq!(ports, [("q", "out", "Bit")]);
    let items: Vec<(&str, Option<&str>)> = metadata.items.iter().filter(|item| item.kind == "carrier").map(|item| (item.path.as_str(), item.value_type.as_deref())).collect();
    assert_eq!(items, [("Top.flag", Some("Bit")), ("Top.word", Some("Bit<u8>")), ("Top.c.s", Some("Bit"))]);
    for (path, written) in [("Top.q", "Bit"), ("Top.flag", "Bit"), ("Top.word", "Bit<u8>"), ("Top.c.s", "Bit")] {
        let carrier = metadata.carriers.iter().find(|carrier| carrier.path == path).unwrap_or_else(|| panic!("no {path} in {:?}", metadata.carriers));
        assert_eq!(carrier.value_type, written, "{path}");
    }
    // a field of a bundle signal is written as its `struct` writes it
    let bundle = MetadataRun::opened(STREAM, MetadataRun::op(&[])).metadata();
    let fields: Vec<(&str, &str)> = bundle.carriers.iter().filter(|c| c.path.starts_with("Top.s.")).map(|c| (c.path.as_str(), c.value_type.as_str())).collect();
    assert_eq!(fields, [("Top.s.valid", "Bit"), ("Top.s.ready", "Bit"), ("Top.s.data", "Bit<u8>")]);
}

/// A top with a resolved port between an `in` and an `out`, and a resolved signal of its own.
const RESOLVED_PORT: &str = "nature Total;\n\
impl Discrete<f64> for Total {}\n\
impl Resolve<f64> for Total { fn resolve<const N: usize>(d: [f64; N]) -> f64 { d.iter().sum() } }\n\
module Top(in a: Bit<f64>, w: Total, out q: Bit<f64>) { signal inner: Total; inner = a; w = a; q = w; }\n";

#[test]
fn metadata_lists_a_resolved_port_as_inout_of_its_nature() {
    // §21: the top's ports with their direction and type, in declaration order; a port of a resolved nature is one of them,
    // and a resolved signal of the body is none
    let ports = MetadataRun::opened(RESOLVED_PORT, MetadataRun::op(&[])).metadata().ports;
    let listed: Vec<(&str, &str, &str)> = ports.iter().map(|p| (p.name.as_str(), p.direction, p.value_type.as_str())).collect();
    assert_eq!(listed, [("a", "in", "Bit<f64>"), ("w", "inout", "Total"), ("q", "out", "Bit<f64>")]);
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
        [("tx.valid", "out", "Bit"), ("tx.ready", "in", "Bit"), ("tx.data", "out", "Bit<u8>")]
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

#[test]
fn a_param_is_given_with_the_suffixes_of_a_literal() {
    // Appendix A.2: the text a host gives a number is read as the language reads a literal, an SI suffix and a type suffix too
    assert_eq!(HostValue::number("3.3k").and_then(Result::ok), Some(3300.0));
    assert_eq!(HostValue::number("-2u").and_then(Result::ok), Some(-2e-6));
    assert_eq!(HostValue::number("1_000f64").and_then(Result::ok), Some(1000.0));
    assert!(HostValue::number("3kk").is_none(), "no literal");
    assert!(HostValue::number("3u8").is_none(), "a literal of another type than a real");
    let set = RequestOverrides { params: vec![("r2.r".into(), HostValue::Text("3.3k".into()))], ..MetadataRun::op(&[]) };
    let params = MetadataRun::opened(DESIGN, set).metadata().params;
    assert_eq!(params.iter().find(|param| param.path == "Top.r2.r").map(|param| &param.value), Some(&TableCell::Real(3300.0)));
}

#[test]
fn a_param_inside_a_template_is_refused_by_the_name_written() {
    // §8.1.19: a template is bound in the source. The refusal names what the host wrote and says how to reach the number,
    // and shows nothing of the compiler's own types
    let text = "use std::spice::source::VoltageSource;\nuse std::spice::source::waveform::pulse;\nuse std::spice::passive::Resistor;\nmodule Top() { signal x: Electrical; let source = VoltageSource(x, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, td: 1u, tr: 10n, tf: 10n, pw: Some(2u) } }; let r = Resistor(x, gnd) { r: 1k }; }\n";
    let given = RequestOverrides { params: vec![("source.waveform.v2".into(), HostValue::number("0.1").and_then(Result::ok).map(HostValue::Real).expect("a number"))], ..MetadataRun::op(&[]) };
    let Err(Failure::Diagnostics { found, .. }) = MetadataRun::run_text(text, given) else { panic!("a param inside a template is refused") };
    let message = &found[0].diagnostic.message;
    assert_eq!(found[0].diagnostic.code, "E0803", "{message}");
    assert!(message.starts_with("`Top.source.waveform.v2` cannot be set: `Top.source.waveform` is a param of a module or a function type"), "{message}");
    assert!(!message.contains("Text(") && !message.contains("Number("), "{message}");
}

#[test]
fn elab09_ac3_fix_param_elaboration_value_type_elaboration_metadata() {
    // ELAB-09 AC 3, §23.1 rule 7: a `str` param is listed with its text and as not settable, it prints that text, and a
    // `set` of it, before or during a run, is E0803
    let text = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Tagged(a: Electrical) { label: str = \"slow\"; }\nanalog for Tagged { i(a) +> v(a) * 1m; }\nmodule Top() { signal vin: Electrical; let v1 = Vsource(vin, gnd) { dc: 1.0 }; let t = Tagged(vin) { label: \"fast\" }; }\n";
    let table = MetadataRun::run_text(text, MetadataRun::op(&["t.label"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows[0], [TableCell::Text("Top.t.label".into()), TableCell::Text("fast".into())]);
    let mut session = MetadataRun::opened(text, MetadataRun::op(&["t.label"]));
    let label = session.metadata().params.into_iter().find(|param| param.path == "Top.t.label").expect("the param is listed");
    assert_eq!((label.value_type.as_str(), label.value, label.structure), ("str", TableCell::Text("fast".into()), ParamStructure::Whole));
    for refused in [session.set("t.label", HostValue::Real(1.0), At::Start).err(), session.set("t.label", HostValue::Text("slow".into()), At::Start).err()] {
        assert!(matches!(refused, Some(Failure::Host { code: "E0803", .. })), "{refused:?}");
    }
    let given = RequestOverrides { params: vec![("Top.t.label".into(), HostValue::Text("slow".into()))], ..MetadataRun::op(&["t.label"]) };
    match MetadataRun::run_text(text, given) {
        Err(Failure::Diagnostics { found, .. }) => assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0803"], "{found:?}"),
        other => panic!("E0803 from elaboration, found {other:?}"),
    }
}

/// A design whose param `q` chooses which of two driven nodes `Pick` probes: 1 V on `a`, 2 V on `b`.
const CHOSEN_PROBE: &str = "module Pick(a: Electrical, b: Electrical, o: Electrical) { q: f64 = 1.0; }\nanalog for Pick { v(o) +> v(if q > 0.0 { a } else { b }); }\nmodule Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    signal o: Electrical;\n    let va = Vsource(a, gnd) { dc: 1.0 };\n    let vb = Vsource(b, gnd) { dc: 2.0 };\n    let pick = Pick(a, b, o);\n}\n";

#[test]
fn elab02_ac6_param_only_chooses_node_probe_reads_v() {
    // ELAB-02 AC 6: a param that only chooses which node a probe reads is no structure, so `info` says so and a host sets it; the
    // probe reads the node the value set chooses
    let session = MetadataRun::opened(CHOSEN_PROBE, MetadataRun::op(&[]));
    let params = session.metadata().params;
    let q = params.iter().find(|p| p.path == "Top.pick.q").unwrap_or_else(|| panic!("no Top.pick.q in {params:?}"));
    assert_eq!(q.structure, ParamStructure::Free, "`q` stays settable");
    for (value, read) in [(1.0, 1.0), (-1.0, 2.0)] {
        let set = RequestOverrides { params: vec![("pick.q".into(), HostValue::Real(value))], ..MetadataRun::op(&["o"]) };
        let table = MetadataRun::run_text(CHOSEN_PROBE, set).unwrap_or_else(|f| panic!("{f}"));
        let found = RealCell::real(&table.rows[0][1]);
        assert!((found - read).abs() < 1e-9, "q = {value}: v(o) = {found}");
    }
}

/// A design whose children have items of every kind, `pub` and not: a node, a `let` and a carrier each, and one `emit` site.
const ITEMS: &str = "module Cell(a: Electrical) { pub signal sn: Electrical; signal hid: Electrical; pub let gain = 2.0; let secret = 3.0; }\n\
analog for Cell { v(sn, gnd) +> 1.0; v(hid, gnd) +> 4.0; i(a, gnd) +> v(a, gnd) * 1m; }\n\
module Count(in clk: Bit) { pub signal n: Bit<u8> = 3; signal m: Bit<u8> = 4; }\n\
digital for Count { on clk.rise() { n <- n + 1; emit(\"tick\", n: n, note: \"up\"); } }\n\
module Top() { signal a: Electrical; signal clk: Bit = false; pub let c = Cell(a); let d = Count(clk); }\n\
";

#[test]
fn gen02_ac3_let_host_reach_item_metadata_pub_not() {
    // GEN-02 AC 3 (C301), §21 rule 5: the host reads every item of a child, `pub` or not; the values are the ones the design
    // writes (the nodes held at 1 V and 4 V, the `let`s 2 and 3, the carriers at their initial 3 and 4)
    let print = ["c.sn", "c.hid", "c.gain", "c.secret", "d.n", "d.m"];
    let table = MetadataRun::run_text(ITEMS, MetadataRun::op(&print)).unwrap_or_else(|f| panic!("{f}"));
    let names: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    let wanted: Vec<TableCell> = print.iter().map(|name| TableCell::Text(format!("Top.{name}"))).collect();
    assert_eq!(names, wanted.iter().collect::<Vec<_>>());
    for (row, value) in table.rows.iter().zip([1.0, 4.0, 2.0, 3.0]) {
        assert!((RealCell::real(&row[1]) - value).abs() < 1e-9, "{row:?}");
    }
    assert_eq!((&table.rows[4][1], &table.rows[5][1]), (&TableCell::Integer(3), &TableCell::Integer(4)));
    let Err(Failure::Host { code, .. }) = MetadataRun::run_text(ITEMS, MetadataRun::op(&["c.nothing"])) else { panic!("a name of no item is refused") };
    assert_eq!(code, "E0801");
    // §21's table: the `pub` items and the `emit` sites are listed, in the order of the instances; an item's type is the one
    // the source writes, as a port's is (`signal n: Bit<u8>`, listed as `u8` before)
    let metadata = MetadataRun::opened(ITEMS, MetadataRun::op(&[])).metadata();
    let items: Vec<(&str, &str, Option<&str>)> = metadata.items.iter().map(|item| (item.path.as_str(), item.kind, item.value_type.as_deref())).collect();
    assert_eq!(items, [("Top.c", "instance", Some("Cell")), ("Top.c.sn", "node", Some("Electrical")), ("Top.c.gain", "let", Some("f64")), ("Top.d.n", "carrier", Some("Bit<u8>"))]);
    assert_eq!(metadata.sites.len(), 1, "{:?}", metadata.sites);
    assert_eq!(metadata.sites[0].stream, "Top.d.tick");
    assert_eq!(metadata.sites[0].fields, [("n".to_string(), "u8".to_string()), ("note".to_string(), "str".to_string())]);
    assert_eq!(metadata.streams[0].fields, metadata.sites[0].fields, "a stream is the union of the fields of its sites (§19 rule 12), a text a site writes among them");
}

/// Two devices `g1` and `g2` of a module whose body binds `conducting` and whose `analog` block binds `id`.
const VARIABLES: &str = "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule G(d: Electrical, s: Electrical) { k: f64 = 2e-3; let conducting = k > 0.0; }\nanalog for G { let id = k * v(d, s) * v(d, s); i(d, s) +> id; }\nmodule Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.5 };\n    let g1 = G(a, gnd);\n    let g2 = G(a, gnd);\n}\n";

/// A device whose `analog` block defines three signals and an element of an array, and no `let`: `own` and the element 1 read themselves,
/// so the solver holds an unknown for them, and `held`, `last` and the element 0 are their expressions. `x`, a node with a flow, is defined
/// by no block.
const DEFINED: &str = "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Cap(a: Electrical) {\n    signal held: Tracked;\n    pub signal own: Tracked;\n    signal row: [Tracked; 2];\n    pub signal last: Tracked;\n}\nanalog for Cap {\n    potential(own) +> 0.5 * potential(own) + v(a);\n    potential(held) +> 2.0 * v(a);\n    potential(row[1]) +> 0.5 * potential(row[1]) + v(a);\n    potential(row[0]) +> v(a);\n    potential(last) +> 4.0 * v(a);\n    i(a) +> 1u * ddt(held);\n}\nmodule Top() {\n    signal x: Electrical;\n    let v1 = Vsource(x, gnd) { dc: 1.5 };\n    let c = Cap(x);\n}\n";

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
fn a_signal_the_analog_block_defines_is_listed() {
    // §21, the operating-point variables: every signal an `analog` block defines, in the order of the source, whether the solver holds an
    // unknown for it or not, and a `print` reads each: with 1.5 V, `x = x / 2 + 1.5` is 3
    let wanted = [("Top.c.held", 3.0), ("Top.c.own", 3.0), ("Top.c.row[0]", 1.5), ("Top.c.row[1]", 3.0), ("Top.c.last", 6.0)];
    assert_eq!(ListedVariables::of(DEFINED), wanted.map(|(path, _)| (path.to_string(), "f64".to_string())));
    let table = MetadataRun::run_text(DEFINED, MetadataRun::op(&wanted.map(|(path, _)| path))).unwrap_or_else(|f| panic!("{f}"));
    for (row, (path, value)) in table.rows.iter().zip(wanted) {
        assert_eq!(row[0], TableCell::Text(path.into()));
        assert!((RealCell::real(&row[1]) - value).abs() < 1e-9, "{path}: {row:?}");
    }
}

#[test]
fn the_netlist_lists_a_signal_whether_it_has_an_unknown_or_not() {
    // §21: every node, by the instance that declares it, the branch that defines each signal, and the `pub` ones as nodes
    let found = MetadataRun::opened(DEFINED, MetadataRun::op(&[])).metadata();
    let nodes: Vec<(&str, &str)> = found.nodes.iter().map(|node| (node.path.as_str(), node.nature.as_str())).collect();
    assert_eq!(nodes, [("Top.x", "Electrical"), ("Top.c.held", "Tracked"), ("Top.c.own", "Tracked"), ("Top.c.row[0]", "Tracked"), ("Top.c.row[1]", "Tracked"), ("Top.c.last", "Tracked")]);
    let mut defined: Vec<&str> = found.branches.iter().filter(|branch| branch.instance == "Top.c" && branch.minus == "gnd" && branch.kind == "potential").map(|branch| branch.plus.as_str()).collect();
    defined.sort_unstable();
    assert_eq!(defined, ["Top.c.held", "Top.c.last", "Top.c.own", "Top.c.row[0]", "Top.c.row[1]"]);
    let mut items: Vec<(&str, &str, Option<&str>)> = found.items.iter().map(|item| (item.path.as_str(), item.kind, item.value_type.as_deref())).collect();
    items.sort_unstable();
    assert_eq!(items, [("Top.c.last", "node", Some("Tracked")), ("Top.c.own", "node", Some("Tracked"))]);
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
    // HAN-10 AC 5: the parts of the design bind no `let` and define no signal in their bodies or their `analog` blocks
    let session = MetadataRun::opened(DESIGN, MetadataRun::op(&[]));
    assert_eq!(session.metadata().operating_point_variables, []);
}

/// One doc comment on each kind of thing the metadata keeps them for, and a netlist of one of each item.
const DOCUMENTED: &str = "/// The resistor.\n\
module Res(\n\
    /// First end.\n\
    a: Electrical,\n\
    b: Electrical,\n\
) {\n\
    /// Resistance in ohms.\n\
    r: f64 = 1.0 where r > 0.0;\n\
}\n\
analog for Res {\n\
    /// The current through it.\n\
    let through = v(a, b) / r;\n\
    i(a, b) +> through;\n\
}\n\
module Src(a: Electrical) { dc: f64 = 1.0; }\n\
analog for Src { v(a) +> dc; }\n\
/// A copy of the input.\n\
module Copy(in x: Bit, out y: Bit) {\n\
    /// Follows the input.\n\
    y = x;\n\
}\n\
/// What watches the copy.\n\
digital for Copy {\n\
    /// Each rise.\n\
    on x.rise() { }\n\
}\n\
/// The load.\n\
alias Load = Res { r: 2.0 };\n\
module Top() {\n\
    /// The output node.\n\
    signal mid: Electrical;\n\
    /// The clock.\n\
    signal clk: Bit = false;\n\
    signal copied: Bit;\n\
    /// The source,\n\
    #[doc = \"of one volt.\"]\n\
    let s = Src(mid);\n\
    /// The load resistor.\n\
    pub let load = Load(mid, gnd);\n\
    /// Twice the node.\n\
    pub let twice = 2.0 * v(mid);\n\
    let c = Copy(clk, copied);\n\
}\n";

#[test]
fn every_item_of_the_metadata_carries_its_doc_comments_as_written() {
    // §21, A.4 rule 2: the text after the marker, in the order written, `#[doc = ".."]` among them
    let found = MetadataRun::opened(DOCUMENTED, MetadataRun::op(&[])).metadata();
    let param = found.params.iter().find(|param| param.path == "Top.load.r").expect("the param");
    assert_eq!((param.docs.as_slice(), param.default.as_deref()), ([" Resistance in ohms.".to_string()].as_slice(), Some("1.0")));
    assert_eq!(param.check.as_deref(), Some("r > 0.0"));
    assert!(param.settable);
    let instance = |path: &str| found.instances.iter().find(|instance| instance.path == path).expect(path).docs.clone();
    assert_eq!(instance("Top.s"), [" The source,", "of one volt."]);
    assert_eq!(instance("Top.load"), [" The load resistor."]);
    assert_eq!(instance("Top.c"), Vec::<String>::new());
    assert_eq!(found.nodes.iter().find(|node| node.path == "Top.mid").expect("the node").docs, [" The output node."]);
    assert_eq!(found.carriers.iter().find(|carrier| carrier.path == "Top.clk").expect("the carrier").docs, [" The clock."]);
    assert_eq!(found.operating_point_variables.iter().find(|variable| variable.path == "Top.twice").expect("the let").docs, [" Twice the node."]);
    assert_eq!(found.items.iter().find(|item| item.path == "Top.twice").expect("the pub let").docs, [" Twice the node."]);
    assert_eq!(found.aliases.iter().find(|alias| alias.path == "Load").expect("the alias").docs, [" The load."]);
    assert_eq!(found.drives.iter().find(|drive| drive.path == "Top.c.y").expect("the definition").docs, [" Follows the input."]);
    let documented = |kind: &str| found.documentation.iter().filter(|item| item.kind == kind).flat_map(|item| item.docs.clone()).collect::<Vec<_>>();
    assert_eq!(documented("Module"), [" The resistor.", " A copy of the input."]);
    assert_eq!(documented("Behavior"), [" What watches the copy."]);
    assert_eq!(documented("Reaction"), [" Each rise."]);
    assert_eq!(documented("Definition"), [" Follows the input."]);
    assert_eq!(documented("Port"), [" First end."]);
}

#[test]
fn each_let_is_documented_under_its_own_name() {
    // §21 rule 5, A.4 rule 2: a named `let` is listed under the name it binds, one of an `analog` block included
    let found = MetadataRun::opened(DOCUMENTED, MetadataRun::op(&[])).metadata();
    let lets: Vec<(&str, &str)> = found.documentation.iter().filter(|item| item.kind == "Let").map(|item| (item.name.as_str(), item.docs[0].as_str())).collect();
    assert_eq!(lets, [("analog for Res.through", " The current through it."), ("Top.s", " The source,"), ("Top.load", " The load resistor."), ("Top.twice", " Twice the node.")]);
    assert_eq!(found.operating_point_variables.iter().find(|variable| variable.path == "Top.load.through").expect("the analog let").docs, [" The current through it."]);
}

#[test]
fn the_netlist_lists_every_instance_node_branch_carrier_and_definition() {
    // §21: the elaborated netlist, each item by the path the host reads it by
    let found = MetadataRun::opened(DOCUMENTED, MetadataRun::op(&[])).metadata();
    let mut instances: Vec<(&str, &str)> = found.instances.iter().map(|instance| (instance.path.as_str(), instance.module.as_str())).collect();
    instances.sort_unstable();
    assert_eq!(instances, [("Top", "Top"), ("Top.c", "Copy"), ("Top.load", "Res"), ("Top.s", "Src")]);
    assert_eq!(found.nodes.iter().map(|node| (node.path.as_str(), node.nature.as_str())).collect::<Vec<_>>(), [("Top.mid", "Electrical")]);
    let mut branches: Vec<(&str, &str, &str, &str)> = found.branches.iter().map(|branch| (branch.instance.as_str(), branch.plus.as_str(), branch.minus.as_str(), branch.kind)).collect();
    branches.sort_unstable();
    assert_eq!(branches, [("Top.load", "Top.mid", "gnd", "flow"), ("Top.s", "Top.mid", "gnd", "potential")]);
    assert_eq!(found.drives.iter().map(|drive| drive.path.as_str()).collect::<Vec<_>>(), ["Top.c.y"]);
    assert!(found.carriers.iter().any(|carrier| carrier.path == "Top.copied" && carrier.value_type == "Bit"), "{:?}", found.carriers);
}

/// A `str` param, an elaboration-value type.
const TEXT_PARAM: &str = "module Tag(a: Electrical) { label: str = \"x\"; }\n\
analog for Tag { v(a) +> 0.0; }\n\
module Top() { signal a: Electrical; let t = Tag(a); }\n";

#[test]
fn a_param_of_an_elaboration_value_type_is_listed_as_not_settable() {
    // §23.1 rule 7: fixed at elaboration
    let found = MetadataRun::opened(TEXT_PARAM, MetadataRun::op(&[])).metadata();
    let param = found.params.iter().find(|param| param.path == "Top.t.label").expect("the param");
    assert!(!param.settable);
}

/// A chain of live defaults (`g = 1 / r`, `g2 = 2 g`): `fed` takes `r` from the top's `k`, `both` binds nothing.
const LIVE_DEFAULTS: &str = "module R(a: Electrical) {\n    r: f64 = 2.0 where r > 0.0;\n    g: f64 = 1.0 / r where g < 10.0;\n    g2: f64 = 2.0 * g;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g2; }\n\nmodule Top() {\n    k: f64 = 4.0;\n    signal x: Electrical;\n    let fed = R(x) { r: k };\n    let own = R(x) { g: 0.25 };\n    let both = R(x);\n}\nanalog for Top { i(x, gnd) +> -1.0; }\n";

/// What the metadata of a session lists for one param: its value, its origin and whether it is structural.
struct ListedParam;

impl ListedParam {
    fn of(session: &Session, path: &str) -> (TableCell, ParamSource, bool) {
        let params = session.metadata().params;
        let found = params.iter().find(|param| param.path == path).unwrap_or_else(|| panic!("no {path} in {params:?}"));
        (found.value.clone(), found.origin.clone(), found.structure != ParamStructure::Free)
    }

    /// The four params of the chain that a default makes a host write reach, none of which is structural.
    fn assert_none_structural(session: &Session) {
        for path in ["Top.k", "Top.fed.r", "Top.fed.g", "Top.both.r"] {
            assert!(!ListedParam::of(session, path).2, "{path} is structural");
        }
    }
}

#[test]
fn a_set_of_a_default_held_param_is_taken_and_its_origin_is_host() {
    // LPD-08 AC 5: `both.g` holds its default (0.5); the host's 1.0 is taken and the param is the host's
    let mut session = MetadataRun::opened(LIVE_DEFAULTS, MetadataRun::op(&[]));
    assert_eq!(ListedParam::of(&session, "Top.both.g"), (TableCell::Real(0.5), ParamSource::Default, false));
    session.set("Top.both.g", HostValue::Real(1.0), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(ListedParam::of(&session, "Top.both.g"), (TableCell::Real(1.0), ParamSource::Host, false));
    ListedParam::assert_none_structural(&session);
}

#[test]
fn a_recomputed_default_lists_its_new_value_and_the_origin_default() {
    // LPD-08 AC 6: `r = 4` gives `g = 1/4`, which nothing but its default set
    let mut session = MetadataRun::opened(LIVE_DEFAULTS, MetadataRun::op(&[]));
    session.set("Top.both.r", HostValue::Real(4.0), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(ListedParam::of(&session, "Top.both.r"), (TableCell::Real(4.0), ParamSource::Host, false));
    assert_eq!(ListedParam::of(&session, "Top.both.g"), (TableCell::Real(0.25), ParamSource::Default, false));
    assert_eq!(ListedParam::of(&session, "Top.both.g2"), (TableCell::Real(0.5), ParamSource::Default, false));
    ListedParam::assert_none_structural(&session);
}
