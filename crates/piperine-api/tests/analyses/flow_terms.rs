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

/// The sensitivities and the sweeps of the flow term tests.
struct FlowRequests;

impl FlowRequests {
    /// The sensitivity of `i(r2)` of the divider (10 V over 1 kohm then 3 kohm) to `r1.r`, `r2.r` and `v1.dc`.
    fn divider_sensitivities() -> Table {
        let wrt = ["r1.r", "r2.r", "v1.dc"].map(str::to_string).to_vec();
        FlowRun::table("divider.msl", RequestOverrides { with_respect_to: wrt, ..FlowRun::overrides("sens", &["i(r2)"]) })
    }

    /// The sweep of `ac_rc` from `from` to `to` hertz at one point per decade, printing `print`.
    fn sweep(from: f64, to: f64, print: &[&str]) -> Table {
        FlowRun::table("ac_rc.msl", RequestOverrides { from: Some(from), to: Some(to), per_decade: Some(1), ..FlowRun::overrides("ac", print) })
    }

    /// The real and the imaginary part of the phasor whose magnitude and phase in degrees start at `column` of `row`.
    fn phasor(row: &[TableCell], column: usize) -> (f64, f64) {
        let (magnitude, phase) = (FlowRun::real(&row[column]), FlowRun::real(&row[column + 1]).to_radians());
        (magnitude * phase.cos(), magnitude * phase.sin())
    }
}

#[test]
fn an_ac_run_prints_the_magnitude_and_phase_of_i() {
    // HAN-14 AC 3: at the corner, 100 kHz, the current of the 1 kohm is 1 V / (sqrt 2 kohm), 45 degrees ahead
    let table = FlowRequests::sweep(1e3, 1e7, &["i(r1)"]);
    assert_eq!(table.columns, ["freq", "mag(i(AcRc.r1))", "phase(i(AcRc.r1))"]);
    let row = table.rows.iter().find(|row| (FlowRun::real(&row[0]) - 1e5).abs() < 1.0).expect("a row at 100 kHz");
    FlowRun::holds(ToleranceContract::AC_MAGNITUDE, "|i(r1)|", 7.0710678118654752e-4, FlowRun::real(&row[1]));
    FlowRun::holds(ToleranceContract::AC_PHASE, "arg i(r1)", std::f64::consts::FRAC_PI_4, FlowRun::real(&row[2]).to_radians());
}

#[test]
fn i_of_a_resistor_is_its_voltage_over_its_resistance_in_ac() {
    // HAN-14 AC 6, from 10 kHz, where the drop across the resistor is not lost to the rounding of a phasor's parts
    let table = FlowRequests::sweep(1e4, 1e6, &["vin", "out", "i(r1)"]);
    assert!(!table.rows.is_empty());
    for row in &table.rows {
        let (vin, out, current) = (FlowRequests::phasor(row, 1), FlowRequests::phasor(row, 3), FlowRequests::phasor(row, 5));
        FlowRun::holds(ToleranceContract::FUNCTION_GRID, "re i(r1)", (vin.0 - out.0) / 1000.0, current.0);
        FlowRun::holds(ToleranceContract::FUNCTION_GRID, "im i(r1)", (vin.1 - out.1) / 1000.0, current.1);
    }
}

#[test]
fn a_sens_run_prints_the_sensitivity_of_i() {
    // HAN-14 AC 4: one row per param of `wrt`, in its order
    let table = FlowRequests::divider_sensitivities();
    assert_eq!(table.columns, ["param", "d(i(Divider.r2))"]);
    let params: Vec<&TableCell> = table.rows.iter().map(|row| &row[0]).collect();
    assert_eq!(params, [&TableCell::Text("Divider.r1.r".into()), &TableCell::Text("Divider.r2.r".into()), &TableCell::Text("Divider.v1.dc".into())]);
}

#[test]
fn the_divider_current_has_its_closed_form_sensitivities() {
    // HAN-14 AC 5: I = V / (R1 + R2), so dI/dR = -V / (R1 + R2)^2 and dI/dV = 1 / (R1 + R2)
    let table = FlowRequests::divider_sensitivities();
    for (row, derivative) in table.rows.iter().zip([-6.25e-7, -6.25e-7, 2.5e-4]) {
        FlowRun::holds(ToleranceContract::SENSITIVITY, "d i(r2)", derivative, FlowRun::real(&row[1]));
    }
}

#[test]
fn noise_tf_and_pz_keep_their_refusal_of_a_flow_term() {
    let noise = RequestOverrides { output: Some("out".into()), input: Some("v1".into()), from: Some(1e3), to: Some(1e5), per_decade: Some(1), ..FlowRun::overrides("noise", &["i(r1)"]) };
    let transfer = |analysis: &str| RequestOverrides { input: Some("v1".into()), output: Some("out".into()), ..FlowRun::overrides(analysis, &["i(r1)"]) };
    for overrides in [noise, transfer("tf"), transfer("pz")] {
        match FlowRun::run(&FlowRun::twin("ac_rc.msl"), overrides) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("i("), "{message}"),
            other => panic!("P0010, found {other:?}"),
        }
    }
}
