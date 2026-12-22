//! Scope: the parity of the bipolar transistors of `std::spice::bipolar` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext};

/// The matrices of the bipolar transistors: `tests/spice/bipolar/<matrix>`.
pub(super) struct BipolarMatrix;

impl BipolarMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bipolar").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_transistor_currents_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("currents");
    assert!(cells >= 16 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_vbic_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("vbic");
    assert!(cells >= 51 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A twin of the matrix `vbic` solved by the library alone, for the closed forms that hold a value where ngspice's is
/// wrong (`deviations.md` VBIC-3, VBIC-5).
struct VbicTwin {
    /// The case the twin is, reported in a failure.
    case: String,
    /// The compiled twin.
    bench: Bench,
}

impl VbicTwin {
    /// The twin `case.msl` of the matrix `vbic`, compiled.
    fn load(case: &str) -> VbicTwin {
        VbicTwin { case: case.to_string(), bench: Bench::load_file(case, BipolarMatrix::directory("vbic").join(format!("{case}.msl"))) }
    }

    /// The potentials of `nodes` at the operating point.
    fn operating_point(&mut self, nodes: &[&str]) -> Vec<f64> {
        let identifiers: Vec<_> = nodes.iter().map(|node| self.bench.node(node)).collect();
        let case = self.case.clone();
        let solved = self.bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("{case}: the operating point does not solve: {error}"));
        identifiers.iter().zip(nodes).map(|(identifier, node)| solved.get_node(identifier).unwrap_or_else(|| panic!("{case}: no node `{node}`"))).collect()
    }

    /// The potential of `node` at the operating point with the `dc` of the source `source` set to `volts`.
    fn operating_point_at(&mut self, source: &str, volts: f64, node: &str) -> f64 {
        self.bench.set(source, "dc", volts);
        self.operating_point(&[node])[0]
    }

    /// The real and imaginary parts of the small-signal potential of `node` at 1 Hz, the twin's sources stimulating it.
    fn small_signal_at_one_hertz(&mut self, node: &str) -> (f64, f64) {
        let identifier = self.bench.node(node);
        let case = self.case.clone();
        let options = AcSweepAnalysisOptions { start_frequency: 1.0, stop_frequency: 10.0, steps: 2, logarithmic: true };
        let sweep = self.bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).unwrap_or_else(|error| panic!("{case}: the sweep does not solve: {error}"));
        let first = sweep.iter().next().unwrap_or_else(|| panic!("{case}: the sweep holds no step"));
        let value = first.get_node(&identifier).unwrap_or_else(|| panic!("{case}: no node `{node}`"));
        (value.re, value.im)
    }
}

#[test]
fn a_self_heating_pnp_is_the_mirror_of_the_npn() {
    let nodes = ["c", "b", "dt"];
    let npn = VbicTwin::load("smoke_self_heating_npn").operating_point(&nodes);
    let pnp = VbicTwin::load("smoke_self_heating_pnp").operating_point(&nodes);
    for (index, node) in nodes.iter().enumerate() {
        let mirrored = if *node == "dt" { npn[index] } else { -npn[index] };
        let quantity = format!("v({node})");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("smoke_self_heating_pnp", &quantity, Coordinate::OperatingPoint), mirrored, pnp[index]);
    }
}

#[test]
fn the_small_signal_rise_below_the_thermal_corner_is_the_slope_of_the_operating_point() {
    // `self_heating_ac_thermal`: base 0.8 V with a unit stimulus, thermal corner near 530 kHz, so at 1 Hz the rise follows
    // the bias; the central difference over 1 mV is within 3e-4 of the slope (the second-order term of an exponential
    // over a thermal voltage of 26 mV)
    let mut twin = VbicTwin::load("self_heating_ac_thermal");
    let step = 1e-3;
    let above = twin.operating_point_at("v1", 0.8 + step, "dt");
    let below = twin.operating_point_at("v1", 0.8 - step, "dt");
    twin.bench.set("v1", "dc", 0.8);
    let slope = (above - below) / (2.0 * step);
    let (real, imaginary) = twin.small_signal_at_one_hertz("dt");
    assert!(slope > 0.0, "the rise grows with the base voltage: {slope} K/V");
    ToleranceContract::AC_MAGNITUDE.assert(&Point::new("self_heating_ac_thermal", "v(dt)", Coordinate::Frequency(1.0)), slope, real);
    assert!(imaginary.abs() <= 1e-3 * real.abs(), "at 1 Hz the thermal node lags by under a thousandth: {imaginary} against {real}");
}

#[test]
fn the_hicum2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("hicum2");
    assert!(cells >= 61 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A HICUM pnp against the npn of the same card at the mirrored bias, the closed form of a type applied once: ngspice-47 has
/// no pnp to compare with (it applies the type twice, `hicumL2.cpp` 1790-1797, deviation HICUM-1).
struct MirroredGummel {
    bench: Bench,
}

impl MirroredGummel {
    /// The twin at `relative`, below `tests/spice/bipolar`, labelled `label` in a failure.
    fn load(label: &str, relative: &str) -> MirroredGummel {
        MirroredGummel { bench: Bench::load_file(label, Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bipolar").join(relative)) }
    }

    /// The currents of `v1` and `v2` with the base source at `base` volts.
    fn currents(&mut self, base: f64) -> (f64, f64) {
        self.bench.set("v1", "dc", base);
        let solved = self.bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("the operating point at {base} V: {error}"));
        let flow = |source: &str| solved.get_branch(self.bench.source(source)).unwrap_or_else(|| panic!("no flow of `{source}` at {base} V"));
        (flow("v1"), flow("v2"))
    }
}

#[test]
fn a_hicum2_pnp_is_the_npn_mirrored() {
    let mut pnp = MirroredGummel::load("hicum2 pnp", "analytic/hicum2_gummel_pnp.msl");
    let mut npn = MirroredGummel::load("hicum2 npn mirror", "hicum2/gummel_npn_mirror.msl");
    // the sweep of the cell gummel_npn_mirror, 0.3 V to 1.04 V by 20 mV; the pnp's base and collector at the opposite bias
    for index in 0..=37 {
        let base = 0.3 + 0.02 * index as f64;
        let (npn_base, npn_collector) = npn.currents(base);
        let (pnp_base, pnp_collector) = pnp.currents(-base);
        ToleranceContract::DC_CURRENT.assert(&Point::new("hicum2 pnp", "i(v1)", Coordinate::Sweep(-base)), -npn_base, pnp_base);
        ToleranceContract::DC_CURRENT.assert(&Point::new("hicum2 pnp", "i(v2)", Coordinate::Sweep(-base)), -npn_collector, pnp_collector);
    }
}
