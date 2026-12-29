//! Scope: a `dc` analysis steps one leaf of a composite param by the rule of a param of one value: in a run of its own and at
//! the last instant of a transient. A leaf of a param that selects structure is refused as the whole param is, and a batch may
//! not write over the leaf the analysis steps.

use piperine_api::batch::{BatchOptions, Sweep, SweepAxis, Unwatched};
use piperine_api::{CompiledDesign, Failure, HostValue, Project, RequestAnalysis, RequestOverrides, RunSpec, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A source of `p.0 * p.1` volts, and a count of resistors in a pair.
const DESIGN: &str = "\
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Source(a: Electrical) { p: (f64, f64) = (1.0, 2.0); }
analog for Source { v(a, gnd) +> p.0 * p.1; }
pub module Bank(a: Electrical) { shape: (usize, f64) = (1, 1e3); for k in 0..shape.0 { let r = Resistor(a, gnd) { r: shape.1 }; } }
pub module Kept(b: Electrical) { p: (f64, f64) = (5.0, 2.0); signal held: Bit<f64> = p.0; }
analog for Kept { v(b, gnd) +> 10.0 * held + p.0; }
module Top() { signal a: Electrical; signal b: Electrical; let m = Source(a); let bank = Bank(a); let kept = Kept(b); }
";

/// The design on disk and the requests of it.
struct Leaves {
    /// The project of the file.
    project: Project,
    /// Where the file is.
    _directory: tempfile::TempDir,
}

impl Leaves {
    /// The design written to a temporary file.
    fn open() -> Leaves {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("leaves.msl");
        std::fs::write(&file, DESIGN).expect("write");
        Leaves { project: Project::file(&file).unwrap_or_else(|f| panic!("{f}")), _directory: directory }
    }

    /// The request of `overrides`, printing `a`.
    fn request(&self, overrides: RequestOverrides) -> RunSpec {
        let analysis = overrides.analysis.clone().or(Some("op".into()));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis, print: vec!["a".into()], ..overrides };
        self.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The request of a `dc` sweep of `leaf` from 1 to 3 in steps of 1.
    fn sweep_of(&self, leaf: &str) -> RunSpec {
        self.request(RequestOverrides { analysis: Some("dc".into()), sweep: Some(leaf.into()), from: Some(1.0), to: Some(3.0), step: Some(1.0), ..RequestOverrides::default() })
    }

    /// The session of `spec`.
    fn session(&self, spec: &RunSpec) -> Result<Session, Failure> {
        Session::open(&self.project, spec, &CompileCache::shared().settings())
    }

    /// Asserts that `table` holds the swept values 1, 2, 3 and twice each in volts.
    fn assert_doubled(table: &Table) {
        let rows: Vec<(f64, f64)> = table
            .rows
            .iter()
            .map(|row| match (&row[0], &row[1]) {
                (TableCell::Real(swept), TableCell::Real(volts)) => (*swept, *volts),
                other => panic!("two reals, found {other:?}"),
            })
            .collect();
        assert_eq!(rows.len(), 3, "{table:?}");
        for ((swept, volts), wanted) in rows.into_iter().zip([1.0, 2.0, 3.0]) {
            assert_eq!(swept, wanted);
            assert!((volts - 2.0 * wanted).abs() < 1e-9, "{volts} V at {wanted}");
        }
    }
}

/// `p.0` stepped from 1 to 3 with `p.1` at 2 gives 2, 4 and 6 volts.
#[test]
fn a_dc_sweep_steps_one_leaf() {
    let leaves = Leaves::open();
    let mut session = leaves.session(&leaves.sweep_of("Top.m.p.0")).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[0], "Top.m.p.0");
    Leaves::assert_doubled(&table);
}

/// `held` starts at the first point's `p.0`, 1 and not the default 5, and keeps it over the sweep: 10 * 1 + 1, 2 and 3 (§5.1.9).
#[test]
fn an_initial_value_that_reads_the_swept_leaf_holds_its_first_point() {
    let leaves = Leaves::open();
    let mut spec = leaves.sweep_of("Top.kept.p.0");
    spec.print = vec!["b".into()];
    let mut session = leaves.session(&spec).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let volts: Vec<f64> = table
        .rows
        .iter()
        .map(|row| match &row[1] {
            TableCell::Real(volts) => *volts,
            other => panic!("a real, found {other:?}"),
        })
        .collect();
    assert_eq!(volts.len(), 3, "{table:?}");
    assert!(volts.iter().zip([11.0, 12.0, 13.0]).all(|(volts, wanted)| (volts - wanted).abs() < 1e-9), "{volts:?}");
}

/// The same sweep at the last instant of a transient.
#[test]
fn a_dc_sweep_of_a_leaf_at_the_last_instant() {
    let leaves = Leaves::open();
    let transient = leaves.request(RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), ..RequestOverrides::default() });
    let mut session = leaves.session(&transient).unwrap_or_else(|f| panic!("{f}"));
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let analysis = RequestAnalysis::Dc { sweep: "m.p.0".into(), from: 1.0, to: 3.0, step: 1.0 };
    let table = session.analyze_here(analysis, &["a".to_string()], &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    Leaves::assert_doubled(&table);
}

/// A leaf of a param that selects structure, a composite param named whole, and a leaf the param does not have.
#[test]
fn a_dc_sweep_refuses_a_leaf_that_selects_structure_and_a_leaf_that_is_none() {
    let leaves = Leaves::open();
    for (leaf, code) in [("Top.bank.shape.0", "E0803"), ("Top.bank.shape", "E0802"), ("Top.m.p.7", "E0801")] {
        let run = leaves.session(&leaves.sweep_of(leaf)).and_then(|mut session| session.run(&mut Ignore));
        match run {
            Err(Failure::Host { code: found, .. }) if found == code => {}
            other => panic!("{leaf}: {code}, found {other:?}"),
        }
    }
}

/// A batch may set the other leaf of the swept param, and not the swept one.
#[test]
fn a_batch_may_not_write_over_the_swept_leaf() {
    let leaves = Leaves::open();
    let spec = leaves.sweep_of("Top.m.p.0");
    let design = CompiledDesign::build(&leaves.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let axis = |param: &str| Sweep { axes: vec![SweepAxis::Values { param: param.into(), values: vec![HostValue::Real(2.0)] }] };
    axis("Top.m.p.1").run(&design, &spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    match axis("Top.m.p.0").run(&design, &spec, &BatchOptions::default(), &mut Unwatched) {
        Err(Failure::Host { code: "P0010", .. }) => {}
        other => panic!("P0010, found {other:?}"),
    }
}
