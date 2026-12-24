//! Scope: the session parameters of a run: a design that reads
//! `simparam(name)` gets the options and the run's `simparam` entries as `GLOBAL
//! NAMED` pins; a name the run lacks reads `None` (user decision 2026-11-23, no `E0456`). Each fixture is MSL written by the test and run; expected
//! values come from the option's own definition.

use piperine_api::{TableCell, Failure, RequestOverrides, Project, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A design whose output `o` is held at `simparam(<read>)` volts.
struct Reading;

impl Reading {
    /// The source of the bench `Top`: `v(o) +> <read>` with a 1 kohm load, so the point is solvable.
    fn source(read: &str) -> String {
        format!("module Resistor(p: Electrical, n: Electrical) {{ r: f64 where r > 0.0; }}\nanalog for Resistor {{ i(p, n) +> v(p, n) / r; }}\nmodule Top() {{ signal o: Electrical; let r = Resistor {{ r: 1k }}(o, gnd); }}\nanalog for Top {{ v(o, gnd) +> {read}; }}\n")
    }

    /// The session of the bench reading `read`, an operating point printing `o`, with `overrides`.
    fn open(read: &str, overrides: RequestOverrides) -> Result<Session, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, Self::source(read)).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["o".into()], ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// `v(o)` of the operating point of the bench reading `read`.
    fn output(read: &str, overrides: RequestOverrides) -> f64 {
        let mut session = Self::open(read, overrides).unwrap_or_else(|f| panic!("{f}"));
        let table: Table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        let row = table.rows.iter().find(|r| r[0] == TableCell::Text("Top.o".into())).unwrap_or_else(|| panic!("no row `Top.o` in {table:?}"));
        match &row[1] {
            TableCell::Real(v) => *v,
            other => panic!("a real, found {other:?}"),
        }
    }
}

#[test]
fn a_name_the_run_lacks_reads_none() {
    // AO-07 (user decision 2026-11-23): `simparam("vth0")` is an `Option<f64>`: `None` when the run gives no
    // such name, so the session opens (there is no `E0456`) and the design takes its own default.
    assert_eq!(Reading::output("simparam(\"vth0\").unwrap_or(0.5)", RequestOverrides::default()), 0.5);
    assert_eq!(Reading::output("simparam(\"vth0\").unwrap_or(0.5)", RequestOverrides { simparam: vec![("vth0".into(), 0.7)], ..RequestOverrides::default() }), 0.7);
}

#[test]
fn the_session_hands_its_options_and_entries_to_the_circuit() {
    // AO-07 AC 1 and 2 (D13): the options by their key names, the run's entries by theirs.
    assert_eq!(Reading::output("simparam(\"reltol\").unwrap_or(0.0)", RequestOverrides { reltol: Some(1e-4), ..RequestOverrides::default() }), 1e-4);
    assert_eq!(Reading::output("simparam(\"temp\").unwrap_or(0.0)", RequestOverrides { temp: Some(75.0), ..RequestOverrides::default() }), 75.0);
    assert_eq!(Reading::output("simparam(\"temp\").unwrap_or(0.0)", RequestOverrides::default()), 27.0);
    // §14.4.6: the seconds of a tick, which `every` reads
    assert_eq!(Reading::output("simparam(\"resolution\").unwrap_or(0.0)", RequestOverrides { resolution: Some(1e-12), ..RequestOverrides::default() }), 1e-12);
    assert_eq!(Reading::output("simparam(\"resolution\").unwrap_or(0.0)", RequestOverrides::default()), 1e-15);
    // `tnom` is no session value (user decision 2026-11-23): it reads `None`
    assert_eq!(Reading::output("simparam(\"tnom\").unwrap_or(-1.0)", RequestOverrides::default()), -1.0);
}
