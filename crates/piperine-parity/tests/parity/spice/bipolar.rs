//! Scope: the parity of the bipolar transistors of `std::spice::bipolar` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;
use piperine_solver::prelude::AnalysisContext;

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
    assert!(cells >= 42 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_hicum2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("hicum2");
    assert!(cells >= 45 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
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
