//! The initial value of a node declared in a body, in a run (docs/spec §16, H1 to H5): a transient holds the node at it through
//! its operating point, a loop of potential sources the hold closes is `E0503`, and an operating point holds nothing.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The modules the sources below place.
const DEVICES: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
                       pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1n; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
                       pub module Resistor(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n";

/// A source run as `Top`.
struct HeldRun;

impl HeldRun {
    /// `analysis` of `Top` of `body` over `DEVICES`, to `stop` when it has one, printing the node `a`.
    fn run(body: &str, analysis: &str, stop: Option<f64>) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("held.msl");
        std::fs::write(&file, format!("{DEVICES}\nmodule Top() {{ {body} }}\n")).expect("write the design");
        let overrides = RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), stop, print: vec!["a".into()], ..RequestOverrides::default() };
        let project = ApiProject::file(&file)?;
        let mut session = Session::open(&project, &project.request(None, &overrides)?, &CompileCache::shared().settings())?;
        session.run(Rc::new(RefCell::new(Ignore)))
    }

    /// The transient of `body` to 1 us.
    fn transient(body: &str) -> Result<Table, Failure> {
        HeldRun::run(body, "transient", Some(1e-6))
    }

    /// The potential of `a` in the first row of `table`.
    fn first(table: &Table) -> f64 {
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }
}

#[test]
fn own02_ac8_node_declared_body_has_initial_value_loop() {
    // §16 H4: the hold is a potential source, so a source across the same nodes closes a loop with it, whether or not the two
    // values agree; so does a source between two held nodes
    for (body, source) in [
        ("signal a: Electrical = 2.0; let v1 = Vsource(a, gnd) { dc: 1.0 }; let r1 = Resistor(a, gnd);", "Top.v1"),
        ("signal a: Electrical = 1.0; let v1 = Vsource(a, gnd) { dc: 1.0 }; let r1 = Resistor(a, gnd);", "Top.v1"),
        ("signal a: Electrical = 1.0; signal b: Electrical = 0.0; let v2 = Vsource(a, b) { dc: 3.0 }; let r1 = Resistor(a, gnd); let r2 = Resistor(b, gnd);", "Top.v2"),
    ] {
        let failure = HeldRun::transient(body).map(|table| table.rows.len()).expect_err(body).to_string();
        assert!(failure.contains("E0503"), "{body}: {failure}");
        // both sides of the loop: the source's flow and the held node
        assert!(failure.contains(&format!("flow of {source}")) && failure.contains("node of "), "{body}: {failure}");
        // H3: an operating point holds nothing, so the same circuit has one
        let table = HeldRun::run(body, "op", None).unwrap_or_else(|failure| panic!("{body}: {failure}"));
        assert_eq!(table.rows.len(), 1, "{table:?}");
    }
}

#[test]
fn a_held_node_with_no_source_across_it_starts_at_its_value() {
    // H1: 2 V behind 1 kOhm would put `a` at 2 V at once; the hold keeps it at 0.5 V, and the capacitor carries that on
    let body = "signal s: Electrical; signal a: Electrical = 0.5; let v1 = Vsource(s, gnd) { dc: 2.0 }; let r1 = Resistor(s, a); let c1 = Capacitor(a, gnd);";
    let table = HeldRun::transient(body).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(HeldRun::first(&table), 0.5, "the row of the node is `v = 0.5`");
    // H5: with no path to `gnd` at rest, the held value is the start
    let floating = "signal a: Electrical = 0.75; let c1 = Capacitor(a, gnd);";
    let table = HeldRun::transient(floating).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(HeldRun::first(&table), 0.75);
    let failure = HeldRun::run(floating, "op", None).map(|table| table.rows.len()).expect_err("no path to gnd at rest").to_string();
    assert!(failure.contains("E0503"), "{failure}");
}
