//! Scope: the parity of the junction field-effect transistors of `std::spice::jfet` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrices of the JFETs: `tests/spice/jfet/<matrix>`.
pub(super) struct JfetMatrix;

impl JfetMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/jfet").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_shichman_hodges_jfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = JfetMatrix::walk("jfet");
    assert!(cells >= 31 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_parker_skellern_jfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = JfetMatrix::walk("jfet2");
    assert!(cells >= 32 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
