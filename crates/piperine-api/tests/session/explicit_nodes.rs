//! The explicit nodes of a design (Part II §6 rule 19) named by the host: a signal-flow `signal` that is its expression is
//! printed by the path of its signal as any node is, in `op`, in `dc` and at every accepted step of a `transient`, and the default
//! table of a run lists the top's. The cell draws `v(q)` from the node `a` a source holds, so every value has a closed form.


use piperine_api::{Project, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Cell` contributes `2e-3 · u` to `q` over a `let` of its block and `q²` to `squared`, which it reads twice; `Top` holds `a` at
/// 1.5 V and contributes `2 · v(a)` to `twice`, which nothing in the design reads. `Row` holds an array whose elements 0 and 2 are
/// explicit nodes and whose element 1 reads itself, an unknown of the solve: `0.5 · q + 1.5 = q` gives 3. `Alone` has no unknown at
/// all in a run that names neither signal: `2 · k`, its square, and a carrier that goes from 1 to 3 at half a microsecond.
const SOURCE: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Cell(p: Electrical) { signal q: VSignal; signal squared: VSignal; }
analog for Cell {
    let u = v(p, gnd);
    v(q) +> 2e-3 * u;
    v(squared) +> v(q) * v(q);
    i(p, gnd) +> v(q) + v(squared) * 1e-3 + v(squared) * 2e-3;
}
module Top() {
    signal a: Electrical;
    signal twice: VSignal;
    let v1 = Vsource(a, gnd) { dc: 1.5 };
    let c = Cell(a);
}
analog for Top { v(twice) +> 2.0 * v(a, gnd); }
module Row() {
    signal a: Electrical;
    signal q: [VSignal; 3];
    let v1 = Vsource(a, gnd) { dc: 1.5 };
}
analog for Row { v(q[0]) +> v(a, gnd); v(q[1]) +> 0.5 * v(q[1]) + v(a, gnd); v(q[2]) +> 3.0 * v(a, gnd); }
module Alone() { k: f64 = 1.5; signal n: Bit<u8> = 1; signal a: VSignal; signal b: VSignal; signal c: VSignal; }
analog for Alone { v(a) +> 2.0 * k; v(b) +> v(a) * v(a); v(c) +> n as f64; }
digital for Alone { on at(0.5u) { n <- 3; } }
";

/// The runs of `SOURCE`.
struct Nodes;

impl Nodes {
    /// The table of the run `overrides` describes, its top `Top` when it names none; the refusal of its opening.
    fn table(overrides: RequestOverrides) -> Result<Table, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let top = overrides.top.clone().or(Some("Top".into()));
        let spec = project.request(None, &RequestOverrides { top, ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }

    /// Whether `cell` holds `expected` to the last few bits.
    fn holds(cell: &TableCell, expected: f64) -> bool {
        matches!(cell, TableCell::Real(value) if (value - expected).abs() <= 1e-12 * expected.abs())
    }

    /// The names of the signals printed: a node, two explicit nodes of a child and one of the top.
    fn print() -> Vec<String> {
        ["a", "Top.c.q", "c.squared", "twice"].map(String::from).to_vec()
    }
}

#[test]
fn hist02_ac4_host_names_explicit_node_reads_value() {
    // `op`: `q = 2e-3 · 1.5`, `squared = q²`, `twice = 2 · 1.5`
    let table = Nodes::table(RequestOverrides { analysis: Some("op".into()), print: Nodes::print(), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
    let labels: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    assert_eq!(labels, ["Top.a", "Top.c.q", "Top.c.squared", "Top.twice"].map(|name| TableCell::Text(name.into())).iter().collect::<Vec<_>>());
    for (row, expected) in table.rows.iter().zip([1.5, 3e-3, 9e-6, 3.0]) {
        assert!(Nodes::holds(&row[1], expected), "{row:?}");
    }

    // `dc`: the value at each point of `v1.dc`
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("v1.dc".into()), from: Some(0.5), to: Some(2.0), step: Some(0.5), print: Nodes::print(), ..RequestOverrides::default() };
    let table = Nodes::table(sweep).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["Top.v1.dc", "Top.a", "Top.c.q", "Top.c.squared", "Top.twice"]);
    assert_eq!(table.rows.len(), 4);
    for row in &table.rows {
        let TableCell::Real(v) = row[0] else { panic!("{row:?}") };
        assert!(Nodes::holds(&row[2], 2e-3 * v) && Nodes::holds(&row[3], 4e-6 * v * v) && Nodes::holds(&row[4], 2.0 * v), "{row:?}");
    }

    // `transient`: the value at every accepted step
    let run = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print: Nodes::print(), ..RequestOverrides::default() };
    let table = Nodes::table(run).unwrap_or_else(|f| panic!("{f}"));
    assert!(table.rows.len() > 1, "{table:?}");
    for row in &table.rows {
        assert!(Nodes::holds(&row[2], 3e-3) && Nodes::holds(&row[4], 3.0), "{row:?}");
    }
}

#[test]
fn the_default_table_lists_the_explicit_nodes_of_the_top() {
    let table = Nodes::table(RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
    let labels: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    assert_eq!(labels, [&TableCell::Text("Top.a".into()), &TableCell::Text("Top.twice".into())], "the top's signals in source order, never a child's");
    assert!(Nodes::holds(&table.rows[1][1], 3.0), "{:?}", table.rows[1]);
}

#[test]
fn a_name_that_is_no_explicit_node_is_still_e0801() {
    for entry in ["q", "Top.c.u2", "thrice"] {
        let overrides = RequestOverrides { analysis: Some("op".into()), print: vec![entry.to_string()], ..RequestOverrides::default() };
        match Nodes::table(overrides) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(&format!("`{entry}`")), "{message}"),
            other => panic!("E0801 for `{entry}`, found {other:?}"),
        }
    }
}

#[test]
fn an_array_with_explicit_elements_is_read_whole_and_by_element() {
    let row = |print: &[&str]| {
        let print = print.iter().map(|name| name.to_string()).collect();
        Nodes::table(RequestOverrides { top: Some("Row".into()), analysis: Some("op".into()), print, ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"))
    };
    let labels = |table: &Table| table.rows.iter().map(|row| row[0].clone()).collect::<Vec<_>>();
    let named = |names: &[&str]| names.iter().map(|name| TableCell::Text(name.to_string())).collect::<Vec<_>>();
    // by its name, one row for each element, whether the solver holds an unknown for it or not
    let whole = row(&["q"]);
    assert_eq!(labels(&whole), named(&["Row.q[0]", "Row.q[1]", "Row.q[2]"]));
    for (row, expected) in whole.rows.iter().zip([1.5, 3.0, 4.5]) {
        assert!(Nodes::holds(&row[1], expected), "{row:?}");
    }
    assert_eq!(labels(&row(&["q[2]", "Row.q[1]"])), named(&["Row.q[2]", "Row.q[1]"]));
    // the default table lists them in the order of their indexes
    assert_eq!(labels(&row(&[])), named(&["Row.a", "Row.q[0]", "Row.q[1]", "Row.q[2]"]));
}

#[test]
fn a_design_of_explicit_nodes_alone_has_their_values() {
    // §6 rule 19: an explicit node is read by the host as any named node is, in a design where the solver holds no unknown too
    let run = |analysis: RequestOverrides| {
        let print = ["a", "b", "c"].map(String::from).to_vec();
        Nodes::table(RequestOverrides { top: Some("Alone".into()), print, ..analysis }).unwrap_or_else(|f| panic!("{f}"))
    };
    let point = run(RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() });
    assert_eq!(point.rows.len(), 3);
    for (row, expected) in point.rows.iter().zip([3.0, 9.0, 1.0]) {
        assert!(Nodes::holds(&row[1], expected), "{row:?}");
    }
    let sweep = run(RequestOverrides { analysis: Some("dc".into()), sweep: Some("k".into()), from: Some(0.5), to: Some(1.5), step: Some(0.5), ..RequestOverrides::default() });
    assert_eq!(sweep.rows.len(), 3);
    for row in &sweep.rows {
        let TableCell::Real(k) = row[0] else { panic!("{row:?}") };
        assert!(Nodes::holds(&row[1], 2.0 * k) && Nodes::holds(&row[2], 4.0 * k * k), "{row:?}");
    }
    let transient = run(RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), ..RequestOverrides::default() });
    assert!(transient.rows.len() > 1, "{transient:?}");
    for row in &transient.rows {
        assert!(Nodes::holds(&row[1], 3.0) && Nodes::holds(&row[2], 9.0), "{row:?}");
    }
    let (first, last) = (&transient.rows[0], &transient.rows[transient.rows.len() - 1]);
    assert!(Nodes::holds(&first[3], 1.0) && Nodes::holds(&last[3], 3.0), "{first:?} {last:?}");
    // a run that names the carrier alone has nothing to solve for
    let carrier = Nodes::table(RequestOverrides { top: Some("Alone".into()), analysis: Some("transient".into()), stop: Some(1e-6), print: vec!["c".into()], ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
    let (first, last) = (&carrier.rows[0], &carrier.rows[carrier.rows.len() - 1]);
    assert!(Nodes::holds(&first[1], 1.0) && Nodes::holds(&last[1], 3.0), "{first:?} {last:?}");
}
