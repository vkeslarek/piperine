//! Scope: the devices of `std::spice` that implement `InstanceMultiplicity` (§8.5.6, §22.13 rule 11) against ngspice-47: each
//! at `m = 3` in the matrix `tests/spice/multiplicity/parallel`, and at `m = 1` in the matrices of its own family.

use std::path::Path;

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrix of the adopting devices at `m = 3`.
struct MultiplicityMatrix;

impl MultiplicityMatrix {
    /// Walks the matrix against ngspice-47 and returns the number of cells and of comparisons.
    fn walk() -> (usize, usize) {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/multiplicity/parallel");
        let walker = MatrixWalker::new(&directory, Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn sm22_ac1_adopting_device_run_m_3_matches_ngspice() {
    let (cells, comparisons) = MultiplicityMatrix::walk();
    assert_eq!(cells, 7, "one cell for each adopting device, and the `ac` and the `noise` run of the current source (T791)");
    assert!(comparisons >= cells, "the matrix compared {comparisons} quantities");
}

#[test]
fn sm22_ac3_parity_suite_m_1_adoption_no_number() {
    // at `m = 1` no number moves: the matrices of the adopting devices, whose decks write no `m` or one the count folds
    for (cells, comparisons) in [super::passive::PassiveMatrix::walk("capacitor"), super::source::SourceMatrix::walk("independent"), super::bipolar::BipolarMatrix::walk("currents")] {
        assert!(cells >= 2 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
    }
}
