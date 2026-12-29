//! `Probe` over elaborated MSL (spec edge 3): the default columns, the three
//! kinds of entry in full or relative spelling, the column names, and an entry that names
//! nothing, refused by `Session::open` before any analysis. The divider is the twin
//! `tests/e2e/twins/divider.msl`; the mixed top is written by the test.

use std::path::{Path, PathBuf};

use piperine_api::{Column, Failure, RequestOverrides, Probe, Project, Session, Table, TableCell, Advanced};
use piperine_ir::{Ir, ValueType};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The designs whose probes are listed: the divider and the mixed one.
struct ProbeDesign;

impl ProbeDesign {
    fn divider() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/divider.msl")
    }

    /// `top` of the file `path`, elaborated.
    fn elaborated(path: &Path, top: &str) -> Ir {
        let design = Design::load(path);
        assert_eq!(design.diagnostics(), &[], "{}", path.display());
        Elaborator::new(&design).run(top).unwrap_or_else(|d| panic!("{d:?}"))
    }

    fn mixed() -> (tempfile::TempDir, Ir) {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("mixed.msl");
        std::fs::write(&file, MIXED).expect("write");
        let ir = ProbeDesign::elaborated(&file, "Top");
        (dir, ir)
    }
}

/// A session of a probe design, printing the probes asked.
struct ProbeSession;

impl ProbeSession {
    /// A session of the divider, compiled, printing `print`.
    fn divider_session(print: &[&str]) -> Result<Session, Failure> {
        let project = Project::file(&ProbeDesign::divider()).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            analysis: Some("op".into()),
            print: print.iter().map(|s| s.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    fn bench_session(dir: &tempfile::TempDir) -> Session {
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, BENCH).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }
}

/// The labels of a list of probes.
struct ProbeLabels;

impl ProbeLabels {
    fn labels(probes: &[Probe]) -> Vec<String> {
        probes.iter().map(Probe::label).collect()
    }
}

/// A top with a discrete port, a node and a discrete signal, in that order, over a resistor.
const MIXED: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\nmodule Top(in en: Bit) {\n    signal a: Electrical;\n    signal flag: Bit = false;\n    let r1 = Resistor(a, gnd) { r: 1k };\n}\n";

/// A top that reads a `let` of a child's `analog` block, and one with a node nothing connects.
const READ_LET: &str = "\
module Vs(p: Electrical) {} analog for Vs { v(p) +> 2.0; }
module Amm(p: Electrical) {} analog for Amm { let cur = i(p, gnd); v(p) +> 0.0; }
module Top() { signal a: Electrical; let source = Vs(a); signal b: Electrical; let m = Amm(b); signal x: Electrical; }
analog for Top { v(x) +> m.analog.cur; v(a, b) +> 100.0 * m.analog.cur; }
";

#[test]
fn the_default_table_shows_no_node_that_holds_a_childs_let() {
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("read.msl");
    std::fs::write(&file, READ_LET).expect("write");
    let ir = ProbeDesign::elaborated(&file, "Top");
    assert_eq!(ProbeLabels::labels(&Probe::defaults(&ir, "Top")), ["Top.a", "Top.b", "Top.x"]);
}

#[test]
fn a_node_nothing_connects_is_named_in_the_refusal_of_a_singular_matrix() {
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("lone.msl");
    std::fs::write(&file, "module Vs(p: Electrical) {} analog for Vs { v(p) +> 2.0; }\nmodule Top() { signal a: Electrical; let source = Vs(a); signal lone: Electrical; }\n").expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let failure = session.run(&mut Ignore).map(|_| ()).expect_err("a singular matrix").to_string();
    assert!(failure.contains("E0503") && failure.contains("node Top.lone"), "{failure}");
}

#[test]
fn the_default_is_the_tops_own_signals_in_order() {
    // CLI-05 AC 3: divider.msl declares `vin` then `mid`; the nodes of `v1`, `r1` and `r2` are
    // the top's, and no child's own signal is listed
    let ir = ProbeDesign::elaborated(&ProbeDesign::divider(), "Divider");
    assert_eq!(ProbeLabels::labels(&Probe::defaults(&ir, "Divider")), ["Divider.vin", "Divider.mid"]);
    // ports and signals together, in declaration order: `en`, then `a`, then `flag`
    let (_dir, ir) = ProbeDesign::mixed();
    assert_eq!(ProbeLabels::labels(&Probe::defaults(&ir, "Top")), ["Top.en", "Top.a", "Top.flag"]);
    // the session takes them when the run has no `print`
    let session = ProbeSession::divider_session(&[]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(ProbeLabels::labels(session.probes()), ["Divider.vin", "Divider.mid"]);
}

#[test]
fn a_node_a_net_and_a_flow_resolve_relative_or_full() {
    // CLI-05 AC 4
    let ir = ProbeDesign::elaborated(&ProbeDesign::divider(), "Divider");
    let resolve = |entry: &str| Probe::resolve(&ir, "Divider", entry).unwrap_or_else(|f| panic!("{entry}: {f}"));
    let mid = resolve("mid");
    assert!(matches!(&mid, Probe::Node { path, .. } if path == "Divider.mid"), "{mid:?}");
    assert_eq!(resolve("Divider.mid"), mid, "the full spelling is the same probe");
    let flow = resolve("i(v1)");
    assert!(matches!(&flow, Probe::Flow { instance, .. } if instance == "Divider.v1"), "{flow:?}");
    assert_eq!(resolve("i(Divider.v1)"), flow);
    let (_dir, ir) = ProbeDesign::mixed();
    let net = Probe::resolve(&ir, "Top", "flag").unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(net, Probe::Net { path: "Top.flag".into(), value_type: ValueType::Bool, written: None });
    assert_eq!(Probe::resolve(&ir, "Top", "Top.flag").ok(), Some(net));
}

#[test]
fn a_column_is_named_by_the_full_path() {
    // CLI-05 AC 5
    let ir = ProbeDesign::elaborated(&ProbeDesign::divider(), "Divider");
    let probes: Vec<Probe> = ["mid", "i(v1)"].iter().map(|e| Probe::resolve(&ir, "Divider", e).unwrap_or_else(|f| panic!("{f}"))).collect();
    assert_eq!(ProbeLabels::labels(&probes), ["Divider.mid", "i(Divider.v1)"]);
}

#[test]
fn an_entry_that_names_nothing_is_e0801_before_any_analysis() {
    // CLI-05 AC 6: `Session::open` refuses, so no analysis can run
    for entry in ["nope", "i(nope)", "i(mid)"] {
        match ProbeSession::divider_session(&[entry]) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(&format!("`{entry}`")), "{message}"),
            Err(other) => panic!("E0801, found {other}"),
            Ok(_) => panic!("`{entry}` names nothing"),
        }
    }
}

#[test]
fn a_signal_printed_twice_is_two_columns() {
    // spec edge 3
    let session = ProbeSession::divider_session(&["mid", "mid"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(ProbeLabels::labels(session.probes()), ["Divider.mid", "Divider.mid"]);
}

/// A top with a node, a source's flow and a discrete net, as a compiled session.
const BENCH: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\nmodule Top(in en: Bit) {\n    signal a: Electrical;\n    signal flag: Bit = false;\n    let v1 = Vsource(a, gnd) { dc: 2.0 };\n    let r1 = Resistor(a, gnd) { r: 1k };\n}\n";

#[test]
fn a_node_a_flow_and_a_net_resolve_to_their_columns() {
    // LR-03: a node and a flow to their index in the solution, a net to its id in the plan
    let dir = tempfile::tempdir().expect("tmp");
    let mut session = ProbeSession::bench_session(&dir);
    let probes: Vec<Probe> = ["a", "i(v1)", "flag"].iter().map(|e| Probe::resolve(Advanced::ir(&session), "Top", e).unwrap_or_else(|f| panic!("{f}"))).collect();
    let circuit = Advanced::circuit(&mut session).expect("the bound circuit");
    let (Column::Unknown { index: Some(node_at), .. }, Column::Unknown { index: Some(flow_at), .. }) =
        (probes[0].column(circuit).unwrap_or_else(|f| panic!("{f}")), probes[1].column(circuit).unwrap_or_else(|f| panic!("{f}")))
    else {
        panic!("a node and a flow are unknowns of the solution")
    };
    assert_ne!(node_at, flow_at, "two unknowns have two indices");
    let id = circuit.bound().digital.plan().nets.iter().position(|n| n.name == "Top.flag").expect("the plan holds Top.flag") as u32;
    assert_eq!(probes[2].column(circuit).unwrap_or_else(|f| panic!("{f}")), Column::Net { id, path: "Top.flag".into(), value_type: ValueType::Bool });
}

#[test]
fn a_probe_with_no_value_in_the_circuit_is_a_failure_naming_it() {
    // LR-03 AC 3: a probe the circuit has no value for is refused before any step, by label
    let dir = tempfile::tempdir().expect("tmp");
    let mut session = ProbeSession::bench_session(&dir);
    let circuit = Advanced::circuit(&mut session).expect("the bound circuit");
    let net = Probe::Net { path: "Top.nope".into(), value_type: ValueType::Bool, written: None };
    let node = Probe::Node { path: "Top.ghost".into(), id: piperine_solver::prelude::NodeIdentifier::Anonymous(9999), minus: None };
    for probe in [net, node] {
        match probe.column(circuit) {
            Err(Failure::Backend(message)) => assert!(message.contains(&probe.label()), "{message}"),
            other => panic!("a Failure::Backend naming `{}`, found {other:?}", probe.label()),
        }
    }
}

/// A top whose `Zero` shorts `a` and `b` with a zero potential, and `c` to ground.
const MERGED: &str = "pub module Zero(p: Electrical, n: Electrical) { }\nanalog for Zero { v(p, n) +> 0.0; }\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    signal c: Electrical;\n    let z = Zero(a, b);\n    let g = Zero(c, gnd);\n}\n";

#[test]
fn a_merged_node_is_printed_as_the_node_that_survives() {
    // F3: `--print b` of a signal the author wrote resolves to the node `b` merged into (`a`), under
    // the name written; a node merged into ground is a node of the metadata too, so it is probed (§21), as ground.
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("merged.msl");
    std::fs::write(&file, MERGED).expect("write");
    let ir = ProbeDesign::elaborated(&file, "Top");
    let (a, b) = (Probe::resolve(&ir, "Top", "a").expect("a"), Probe::resolve(&ir, "Top", "b").expect("b"));
    match (&a, &b) {
        (Probe::Node { id: survivor, .. }, Probe::Node { id, path, .. }) => {
            assert_eq!(id, survivor);
            assert_eq!(path, "Top.b");
        }
        other => panic!("two nodes, found {other:?}"),
    }
    match Probe::resolve(&ir, "Top", "c") {
        Ok(Probe::Node { id, path, .. }) => assert!(id.is_ground() && path == "Top.c", "{path}: {id:?}"),
        other => panic!("a node that is ground, found {other:?}"),
    }
}

/// A top whose node `c` is merged with ground, below a resistor from the source's node.
const GROUNDED: &str = "pub module Zero(p: Electrical, n: Electrical) { }\nanalog for Zero { v(p, n) +> 0.0; }\npub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc + ac_stim(1.0); }\nmodule Top() {\n    signal a: Electrical;\n    signal c: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 2.0 };\n    let r1 = Resistor(a, c) { r: 1k };\n    let z = Zero(c, gnd);\n}\n";

/// Runs of `GROUNDED`.
struct GroundedRun;

impl GroundedRun {
    /// The table of `overrides`.
    fn table(overrides: RequestOverrides) -> Table {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("grounded.msl");
        std::fs::write(&file, GROUNDED).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The real cell of the last row of `table` at the column `name`.
    fn last(table: &Table, name: &str) -> f64 {
        let at = table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no `{name}` in {:?}", table.columns));
        match table.rows.last().map(|row| &row[at]) {
            Some(TableCell::Real(value)) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }
}

#[test]
fn a_node_merged_with_ground_reads_zero_in_every_table() {
    // §21: every node of the metadata is probed by its path, so one the design merges with ground is printed as any other, and its
    // potential is 0; it stands in the table of a run with no `print`
    let point = GroundedRun::table(RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() });
    let rows: Vec<_> = point.rows.iter().map(|row| (row[0].clone(), row[1].clone())).collect();
    assert_eq!(rows, [(TableCell::Text("Top.a".into()), TableCell::Real(2.0)), (TableCell::Text("Top.c".into()), TableCell::Real(0.0))]);
    // the port connected to it is the same node
    let print = || vec!["c".to_string(), "r1.n".to_string()];
    let transient = GroundedRun::table(RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print: print(), gradients: vec!["v1.dc".into()], ..RequestOverrides::default() });
    let ac = GroundedRun::table(RequestOverrides { analysis: Some("ac".into()), from: Some(1.0), to: Some(10.0), per_decade: Some(1), print: print(), ..RequestOverrides::default() });
    let sens = GroundedRun::table(RequestOverrides { analysis: Some("sens".into()), with_respect_to: vec!["Top.v1.dc".into()], print: vec!["a".into(), "c".into()], ..RequestOverrides::default() });
    for (table, column) in [(&transient, "Top.c"), (&transient, "Top.r1.n"), (&transient, "d(Top.c)/d(Top.v1.dc)"), (&ac, "mag(Top.c)"), (&ac, "phase(Top.r1.n)"), (&sens, "d(Top.c)")] {
        assert_eq!(GroundedRun::last(table, column), 0.0, "{column}");
    }
    assert!((GroundedRun::last(&sens, "d(Top.a)") - 1.0).abs() < 1e-6, "the source sets its node");
}
