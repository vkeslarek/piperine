//! The operating point told from a point of a DC sweep (Part IV §11.1.1): `is_operating_point()` holds in the operating
//! point of `op` and in the one a transient starts from, and at no point of a `dc` run, while `analysis(Analysis::Dc)` holds
//! both in `op` and at every point of the sweep. The device `M` reports `1.0` or `0.0` for each of the two, and a value
//! ngspice's models report at `.op` and not along a sweep, written
//! `if analysis(Analysis::Dc) && is_operating_point() { 2.0 * v(a) } else { 0.0 }`.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `M` on a node a source holds at `dc`, 1.5 V; its body binds the two flags and the value it reports at `.op` alone.
const SOURCE: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module M(a: Electrical) {
    let dc = if analysis(Analysis::Dc) { 1.0 } else { 0.0 };
    let operating = if is_operating_point() { 1.0 } else { 0.0 };
    let reported = if analysis(Analysis::Dc) && is_operating_point() { 2.0 * v(a) } else { 0.0 };
}
analog for M {
    i(a) +> 1.0e-3 * v(a);
}
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 1.5 };
    let m = M(a);
}
";

/// The runs of `SOURCE`.
struct OperatingPointRun;

impl OperatingPointRun {
    /// The table of a run of `SOURCE` under `overrides`, printing `dc`, `operating` and `reported` of `Top.m`.
    fn table(overrides: RequestOverrides) -> Table {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("operating.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let print = ["dc", "operating", "reported"].iter().map(|name| format!("Top.m.{name}")).collect();
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), print, ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The cells of `row` after its first: `dc`, `operating` and `reported`.
    fn values(row: &[TableCell]) -> Vec<TableCell> {
        row.iter().skip(1).cloned().collect()
    }
}

#[test]
fn sm28_ac1_op_is_an_operating_point() {
    // SM-28 AC 1: in `op`, `analysis(Analysis::Dc)` and `is_operating_point()` hold, so the value reported at `.op` is
    // `2 v(a)` = 3
    let table = OperatingPointRun::table(RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() });
    let values: Vec<TableCell> = table.rows.iter().map(|row| row[1].clone()).collect();
    assert_eq!(values, [TableCell::Real(1.0), TableCell::Real(1.0), TableCell::Real(3.0)]);
}

#[test]
fn sm28_ac2_no_point_of_a_dc_sweep_is_an_operating_point() {
    // SM-28 AC 2: at each of the three points of a sweep of `v1.dc`, `analysis(Analysis::Dc)` holds and
    // `is_operating_point()` does not, so the value is 0
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.v1.dc".into()), from: Some(0.0), to: Some(2.0), step: Some(1.0), ..RequestOverrides::default() };
    let table = OperatingPointRun::table(sweep);
    assert_eq!(table.rows.len(), 3, "{table:?}");
    for row in &table.rows {
        assert_eq!(OperatingPointRun::values(row), [TableCell::Real(1.0), TableCell::Real(0.0), TableCell::Real(0.0)], "{row:?}");
    }
}

#[test]
fn sm28_ac3_the_operating_point_of_a_transient_is_one_and_its_steps_are_not() {
    // SM-28 AC 3: the first row of a transient, its operating point, has `is_operating_point()`, and no later step has it;
    // `analysis(Analysis::Dc)` holds in none, so nothing is reported
    let table = OperatingPointRun::table(RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), ..RequestOverrides::default() });
    assert!(table.rows.len() > 1, "{table:?}");
    assert_eq!(OperatingPointRun::values(&table.rows[0]), [TableCell::Real(0.0), TableCell::Real(1.0), TableCell::Real(0.0)], "{:?}", table.rows[0]);
    for row in &table.rows[1..] {
        assert_eq!(OperatingPointRun::values(row), [TableCell::Real(0.0), TableCell::Real(0.0), TableCell::Real(0.0)], "{row:?}");
    }
}
