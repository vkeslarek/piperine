//! An instance placed with a value input (§8.3): the host reads its branch current by name, sweeps its param in a
//! `dc` analysis and names it as the input of a transfer, as for a module with no value input. The design places
//! `let v1 = VoltageSource { dc: Some(1.0) }(a, gnd, None);`, the source written here with the signature of `std::spice`'s
//! on `main` (a value input `waveform: Option<f64>`, a param `dc: Option<f64>`).

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: the source `v1` of `dc` volts and no waveform, from `a` to ground, over 1 kOhm then 3 kOhm to ground.
const DESIGN: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module VoltageSource(p: Electrical, n: Electrical, waveform: Option<f64>) { dc: Option<f64>; }\n\
    analog for VoltageSource { v(p, n) +> waveform.unwrap_or(dc.unwrap_or(0.0)); }\n\
    module Top() {\n    signal a: Electrical;\n    signal mid: Electrical;\n    let v1 = VoltageSource { dc: Some(1.0) }(a, gnd, None);\n    let r1 = Resistor(a, mid) { r: 1k };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n}\n";

/// A run of `DESIGN`.
struct ValueInputRun;

impl ValueInputRun {
    /// The table of `DESIGN` run with `overrides`.
    fn run(overrides: RequestOverrides) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(Rc::new(RefCell::new(Ignore)))
    }

    /// The real a cell holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The real of the row whose first cell reads `name`.
    fn value(table: &Table, name: &str) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text(name.into())).unwrap_or_else(|| panic!("no row {name} in {table:?}"));
        Self::real(&row[1])
    }
}

#[test]
fn sm11_ac1_let_voltage_source_dc_some_1_0() {
    // reads `i(v1)`: 1 V over 4 kOhm, 0.25 mA through the source (its flow from `p` to `n` inside it, so it is negative)
    let op = RequestOverrides { analysis: Some("op".into()), print: vec!["i(v1)".into(), "mid".into()], ..RequestOverrides::default() };
    let table = ValueInputRun::run(op).unwrap_or_else(|f| panic!("i(v1): {f}"));
    assert!((ValueInputRun::value(&table, "i(Top.v1)") + 0.25e-3).abs() < 1e-12, "{table:?}");
    assert!((ValueInputRun::value(&table, "Top.mid") - 0.75).abs() < 1e-9, "{table:?}");
    // sweeps `v1.dc`: `mid` is three quarters of it
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("v1.dc".into()), from: Some(0.0), to: Some(2.0), step: Some(1.0), print: vec!["mid".into()], ..RequestOverrides::default() };
    let table = ValueInputRun::run(sweep).unwrap_or_else(|f| panic!("sweep v1.dc: {f}"));
    assert_eq!(table.rows.len(), 3, "{table:?}");
    for (row, dc) in table.rows.iter().zip([0.0, 1.0, 2.0]) {
        let mid = ValueInputRun::real(row.last().expect("a cell"));
        assert!((mid - 0.75 * dc).abs() < 1e-9, "mid = {mid} at dc {dc}");
    }
    // names `v1` as the input of a transfer: gain 3/4
    let transfer = RequestOverrides { analysis: Some("tf".into()), input: Some("v1".into()), output: Some("mid".into()), ..RequestOverrides::default() };
    let table = ValueInputRun::run(transfer).unwrap_or_else(|f| panic!("tf input v1: {f}"));
    let gain = ValueInputRun::value(&table, "gain");
    assert!((gain - 0.75).abs() < 1e-9, "gain = {gain}");
}
