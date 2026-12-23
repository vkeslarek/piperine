//! The current `i(<instance>)` of an instance that has no potential branch, in a transient, a periodic, an `ac` and a `sens` run.

use std::path::{Path, PathBuf};

use piperine_api::{Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// The `pss_rc` circuit: a 0 to 1 V square wave of period 4 us through 1 kohm (`r1`) into 1 nF.
const PSS_RC: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { c: f64 where c >= 0.0; }\nanalog for Capacitor { i(p, n) +> ddt(c * v(p, n)); }\nmodule Pulse(p: Electrical) { amp: f64 = 1.0; width: f64 = 2u; period: f64 = 4u; edge: f64 = 1p; }\nanalog for Pulse {\n    let ph = now() - period * (now() / period).floor();\n    let level = if ph < edge { ph / edge } else if ph < width { 1.0 } else if ph < width + edge { 1.0 - (ph - width) / edge } else { 0.0 };\n    v(p) +> amp * level;\n}\nmodule PssRc() {\n    signal vin: Electrical;\n    signal vout: Electrical;\n    let src = Pulse(vin);\n    let r1 = Resistor { r: 1k }(vin, vout);\n    let c1 = Capacitor { c: 1n }(vout, gnd);\n}\n";

/// The runs of the flow term tests and what is read of them.
struct FlowRun;

impl FlowRun {
    /// The twin design `name`.
    fn twin(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins").join(name)
    }

    /// The run of the lone file `path` with `overrides`.
    fn run(path: &Path, overrides: RequestOverrides) -> Result<Table, Failure> {
        let project = Project::file(path).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }

    /// The table of `overrides` on the twin `name`, which must succeed.
    fn table(name: &str, overrides: RequestOverrides) -> Table {
        FlowRun::run(&FlowRun::twin(name), overrides).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The overrides of `analysis` printing `print`.
    fn overrides(analysis: &str, print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), print: print.iter().map(|entry| entry.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// The transient of `tran_rc` to 5 us on a grid of 100 ns, printing both nodes and the current of `r1`.
    fn charging() -> Table {
        let overrides = RequestOverrides { stop: Some(5e-6), print_step: Some(1e-7), ..FlowRun::overrides("transient", &["vin", "out", "i(r1)"]) };
        FlowRun::table("tran_rc.msl", overrides)
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// Holds `actual` to `wanted` under `contract`.
    fn holds(contract: ToleranceContract, quantity: &str, wanted: f64, actual: f64) {
        contract.assert(&Point::new("flow_terms", quantity, Coordinate::OperatingPoint), wanted, actual);
    }

    /// Holds the last column of every row, the current of a 1 kohm resistor, to the difference of the two before it over 1 kohm.
    fn follows_ohm(table: &Table) {
        assert!(!table.rows.is_empty());
        for row in &table.rows {
            let (high, low, current) = (FlowRun::real(&row[1]), FlowRun::real(&row[2]), FlowRun::real(&row[3]));
            FlowRun::holds(ToleranceContract::FUNCTION_GRID, "i(r1)", (high - low) / 1000.0, current);
        }
    }
}

// replaces the `E0801` a transient and a `pss` gave for `i(<instance>)` of a flow term
#[test]
fn a_transient_prints_i_of_an_instance_on_its_grid() {
    // HAN-14 AC 1: 5 us on a grid of 100 ns is 51 rows
    let table = FlowRun::charging();
    assert_eq!(table.columns, ["time", "TranRc.vin", "TranRc.out", "i(TranRc.r1)"]);
    assert_eq!(table.rows.len(), 51);
    assert!(table.rows.iter().all(|row| row.len() == 4));
}

#[test]
fn i_of_a_resistor_is_its_voltage_over_its_resistance_in_a_transient() {
    // HAN-14 AC 6
    FlowRun::follows_ohm(&FlowRun::charging());
}

#[test]
fn a_pss_prints_i_of_an_instance_over_the_orbit() {
    // HAN-14 AC 2
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("bench.msl");
    std::fs::write(&file, PSS_RC).expect("write");
    let overrides = RequestOverrides { period: Some(4e-6), tstab: Some(8e-6), max_step: Some(1e-9), ..FlowRun::overrides("pss", &["vin", "vout", "i(r1)"]) };
    let table = FlowRun::run(&file, overrides).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(table.columns, ["time", "PssRc.vin", "PssRc.vout", "i(PssRc.r1)"]);
    FlowRun::follows_ohm(&table);
}
