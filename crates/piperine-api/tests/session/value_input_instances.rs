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

/// `Top`: a source of 1 V at `vin`, 1 kOhm to `mid` and 3 kOhm to ground, and a behavioural source at `y` whose value input
/// reads the voltage across the first resistor, over 1 kOhm to ground. (A flow probe there, `2000.0 * i(vin, mid)`, is a
/// legal value input too, §8.3.1; this design reads the voltage so the placement is inlined for the value input alone.)
const SENSED: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    pub module VoltageSource(p: Electrical, n: Electrical, waveform: Option<f64>) { dc: Option<f64>; }\n\
    analog for VoltageSource { v(p, n) +> waveform.unwrap_or(dc.unwrap_or(0.0)); }\n\
    pub module BehavioralVoltageSource(p: Electrical, n: Electrical, value: f64) {}\nanalog for BehavioralVoltageSource { v(p, n) +> value; }\n\
    module Top() {\n    signal vin: Electrical;\n    signal mid: Electrical;\n    signal y: Electrical;\n\
    \x20   let v1 = VoltageSource { dc: Some(1.0) }(vin, gnd, None);\n    let r1 = Resistor(vin, mid) { r: 1k };\n    let r2 = Resistor(mid, gnd) { r: 3k };\n\
    \x20   let b1 = BehavioralVoltageSource {}(y, gnd, 2.0 * v(vin, mid));\n    let r3 = Resistor(y, gnd) { r: 1k };\n}\n";

#[test]
fn a_value_input_that_reads_the_placer_is_inlined_and_its_current_is_e0801() {
    // GAPS L104: the value input reads a probe of the placer, so the placement is inlined into `Top` with no instance of its
    // own; the host names no `i(b1)` until the behavioural source takes a closure
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("sensed.msl");
    std::fs::write(&file, SENSED).expect("write");
    let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["i(b1)".into()], ..RequestOverrides::default() };
    let refused = project.request(None, &overrides).and_then(|spec| Session::open(&project, &spec, &CompileCache::shared().settings()).map(|_| ()));
    match refused {
        Err(Failure::Host { code, message }) => {
            assert_eq!(code, "E0801", "{message}");
            assert!(message.contains("i(b1)") && message.contains("no instance of that path"), "{message}");
        }
        other => panic!("`i(b1)` is E0801 while the placement is inlined, found {other:?}"),
    }
    // the inlined source still drives `y`: 2 * 0.25 V = 0.5 V
    let print = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["y".into()], ..RequestOverrides::default() };
    let spec = project.request(None, &print).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
    assert!((ValueInputRun::value(&table, "Top.y") - 0.5).abs() < 1e-9, "{table:?}");
}

/// `Top`: a source of 1 V at `a` over a placement `let l = Load(a);` of a module with a result, its param `r` of 1 kOhm.
const WITH_RESULT: &str = "pub module Load(p: Electrical) -> f64 { r: f64 = 1k; v(p) / r }\n\
    pub module VoltageSource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for VoltageSource { v(p, n) +> dc; }\n\
    module Top() {\n    signal a: Electrical;\n    let v1 = VoltageSource(a, gnd);\n    let l = Load(a);\n}\n";

#[test]
fn a_placement_of_a_module_with_a_result_is_inlined_and_its_param_is_e0801() {
    // GAPS L104: a module with a result is inlined into its placer, so `l.r` names no instance until T310
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("with_result.msl");
    std::fs::write(&file, WITH_RESULT).expect("write");
    let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["l.r".into()], ..RequestOverrides::default() };
    let refused = project.request(None, &overrides).and_then(|spec| Session::open(&project, &spec, &CompileCache::shared().settings()).map(|_| ()));
    match refused {
        Err(Failure::Host { code, message }) => assert_eq!(code, "E0801", "{message}"),
        other => panic!("`l.r` is E0801 while the placement is inlined, found {other:?}"),
    }
}
