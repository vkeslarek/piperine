//! Scope: the parity of the BSIM transistors of `std::spice::bsim` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext};

/// The matrices of the BSIM transistors: `tests/spice/bsim/<matrix>`.
pub(super) struct BsimMatrix;

impl BsimMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/bsim").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_bsim3_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3");
    assert!(cells >= 148 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// A twin of a matrix whose four terminals one AC source drives together: a closed form, since a model that depends on
/// terminal differences only carries no current then.
struct CommonModeDrive;

impl CommonModeDrive {
    /// The magnitude of the AC current of the source `source` of the twin `case` of the matrix `matrix`, at each frequency
    /// of a sweep from 1 MHz to 10 GHz, ten points a decade.
    fn currents(matrix: &str, case: &str, source: &str) -> Vec<(f64, f64)> {
        let mut bench = Bench::load_file(case, BsimMatrix::directory(matrix).join(format!("{case}.msl")));
        let options = AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e10, steps: 41, logarithmic: true };
        let sweep = bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).unwrap_or_else(|error| panic!("{case}: the sweep does not solve: {error}"));
        sweep
            .iter()
            .map(|step| (step.frequency, step.get_branch(bench.source(source)).unwrap_or_else(|| panic!("{case}: no current of `{source}`")).norm()))
            .collect()
    }
}

#[test]
fn the_acnqs_bsim3_carries_no_current_when_every_terminal_moves_together() {
    // deviation BSIM3-2: ngspice-47's acnqsmod body column (b3acld.c 383, 386) gives this drive a drain current up to
    // about 3e-5 A; the relaxed channel of the library depends on terminal differences only, so it gives none
    for (frequency, current) in CommonModeDrive::currents("bsim3", "acnqs_common_mode", "vd") {
        let point = Point::new("acnqs_common_mode", "|i(vd)|", Coordinate::Frequency(frequency));
        ToleranceContract::AC_MAGNITUDE.assert(&point, 0.0, current);
    }
}

#[test]
fn the_bsim3_v32_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v32");
    assert!(cells >= 113 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim3_version_3_1_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v1");
    assert!(cells >= 97 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim3_version_3_0_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = BsimMatrix::walk("bsim3_v0");
    assert!(cells >= 59 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
