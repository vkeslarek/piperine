//! Scope: operating-point parity: the node voltages
//! of a `Dc` solve of each twin, as the compiled design, agree with the values ngspice prints for
//! its `.cir`, under `DC_VOLTAGE`. One test per fixture, named after it; ngspice runs once per twin.

use piperine_language::elaboration::StructuralOverrides;
use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::{NgspiceLookup, Ngspice, NgspiceReference};
use piperine_parity::operating_point::OperatingPoint;
use piperine_solver::prelude::AnalysisContext;

/// An operating-point twin held to the ngspice reference.
struct OperatingPointComparison;

impl OperatingPointComparison {
    /// Runs ngspice once for the twin and holds the compiled design to it.
    fn compare(twin: OperatingPoint) {
        let reference = Ngspice::from_environment().run(twin.fixture);
        twin.compare_against(&reference);
    }
}

#[test]
fn divider() {
    OperatingPointComparison::compare(OperatingPoint { fixture: "divider", nodes: &["vin", "mid"] });
}

#[test]
fn diode_series() {
    OperatingPointComparison::compare(OperatingPoint { fixture: "diode_series", nodes: &["a", "b"] });
}

#[test]
fn isrc_r() {
    OperatingPointComparison::compare(OperatingPoint { fixture: "isrc_r", nodes: &["a"] });
}

#[test]
fn diode_rs() {
    // `DiodeRs` with rs = 100 (`i(a, ai) +> v(a, ai) / rs`) against ngspice's diode with `rs=100`.
    let reference = Ngspice::from_environment().run("diode_rs");
    OperatingPoint { fixture: "diode_rs", nodes: &["vin", "a"] }.compare_against(&reference);
}

#[test]
fn diode_series_resistance_with_series_resistance_zero_merges_and_matches_resistor_and_diode() {
    // AS-02 AC 4 (section 11 rule 3): the before-run binding `d1.rs` = 0 selects the variant whose
    // series branch is the constant-zero potential `v(a, ai) +> 0.0`, so `a` and `ai` are one node
    // (one node fewer than the rs = 100 circuit) and the solve is `rdiode.cir`'s clamp: `v(a)` equals
    // ngspice's `v(out)` under `DC_VOLTAGE`.
    let reference = Ngspice::from_environment().run("rdiode");
    let series = Bench::load("diode_rs");
    let mut merged = Bench::load_file_with("diode_rs", Bench::twin_path("diode_rs"), &StructuralOverrides::new(&[("d1.rs".to_string(), 0.0)]));
    assert_eq!(merged.ir().nodes().count() + 1, series.ir().nodes().count(), "rs = 0 merges a and ai");
    let a = merged.node("a");
    let solved = merged.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("rs = 0 does not solve: {error}"));
    let actual = solved.get_node(&a).expect("v(a)");
    let NgspiceReference::Golden(golden) = &reference else { return };
    let at = Point::new("diode_rs rs=0", "v(a)", Coordinate::OperatingPoint).with_ngspice(golden.version());
    ToleranceContract::DC_VOLTAGE.assert(&at, golden.printed("v(out)"), actual);
}

#[test]
fn diode_series_resistance_runs_and_prints_the_skip_line_without_ngspice() {
    // AS-18 AC 3: with the comparison disabled the reference is `Skipped` (its skip line printed by
    // `Ngspice::run`) and the twin is still built and solved: both nodes are read, none is compared.
    let reference = Ngspice::new(NgspiceLookup::Skip).run("diode_rs");
    assert!(matches!(reference, NgspiceReference::Skipped));
    let outcome = OperatingPoint { fixture: "diode_rs", nodes: &["vin", "a"] }.compare_against(&reference);
    assert_eq!((outcome.solved, outcome.compared), (2, 0));
}

#[test]
fn tnom_res() {
    // AO-08, withdrawn as a run key: the model's own `tnom` of 323.15 K (50 C) against ngspice's
    // `.options tnom=50`, both at 27 C, the lower leg 3k * (1 + 0.002 * (27 - 50))
    OperatingPointComparison::compare(OperatingPoint { fixture: "tnom_res", nodes: &["mid"] });
}
