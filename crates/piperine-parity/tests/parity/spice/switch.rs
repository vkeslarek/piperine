//! Scope: the parity of the switches of `std::spice::switch` with ngspice-47 (design §6.2): the matrix of the two switches
//! walked against the real oracle, every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrices of the switches: `tests/spice/switch/<matrix>`.
struct SwitchMatrix;

impl SwitchMatrix {
    /// The directory of the matrix `matrix`.
    fn directory(matrix: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/switch").join(matrix)
    }

    /// Walks the matrix `matrix` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(matrix: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(matrix), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_switches_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = SwitchMatrix::walk("switches");
    assert!(cells >= 2 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
