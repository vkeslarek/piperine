//! Scope: the parity of the BSIM transistors of `std::spice::bsim` with ngspice-47 (design §6.2): the matrices of the
//! family walked against the real oracle.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrices of the BSIM family: `tests/spice/bsim/<matrix>`.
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
fn the_bsim4_smoke_twins_answer_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("smoke");
    assert!(cells == 11 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4");
    assert!(cells == 185 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_version_4_7_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4_v7");
    assert!(cells == 121 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_version_4_6_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4_v6");
    assert!(cells == 113 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4_version_4_5_matrix_answers_as_ngspice_does() {
    let (cells, comparisons) = BsimMatrix::walk("bsim4_v5");
    assert!(cells == 105 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
