//! Scope: the parity of the bipolar transistors of `std::spice::bipolar` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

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
    assert!(cells >= 26 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_transistor_charges_and_noise_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("charges");
    assert!(cells >= 12 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bipolar_characteristics_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = BipolarMatrix::walk("characteristics");
    assert!(cells >= 21 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
