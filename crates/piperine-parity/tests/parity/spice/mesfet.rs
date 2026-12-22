//! Scope: the parity of the MESFETs and HFETs of `std::spice::mesfet` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrices of the MESFETs and HFETs: `tests/spice/mesfet/<matrix>`.
pub(super) struct MesfetMatrix;

impl MesfetMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/mesfet").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_statz_mesfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("mesfet");
    assert!(cells >= 16 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_mesa_model_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("mesa");
    assert!(cells >= 43 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_first_hfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("hfet1");
    assert!(cells >= 22 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_second_hfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("hfet2");
    assert!(cells >= 19 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
