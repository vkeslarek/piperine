//! Scope: the parity of the HiSIM transistors of `std::spice::hisim` with ngspice-47 (design §6.2): the matrix of `Hisim2`
//! and of the HiSIM_HV models, and the smoke matrix of each model of the family, walked against the real oracle, every
//! cell compared under its contract; the cells a recorded deviation of ngspice-47 touches are `reason` cells of their matrix
//! (`.specs/features/spice-models/deviations.md`, HSM-1 to HSM-4).

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrices of the HiSIM transistors: `tests/spice/hisim/<matrix>`.
pub(super) struct HisimMatrix;

impl HisimMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/hisim").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_hisim2_transistor_solves_its_smoke_operating_points_as_ngspice_does() {
    let (cells, comparisons) = HisimMatrix::walk("smoke_hisim2");
    assert!(cells >= 15 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn every_terminal_list_of_the_hisim_hv1_transistor_solves_its_smoke_operating_point_as_ngspice_does() {
    let (cells, comparisons) = HisimMatrix::walk("smoke_hisim_hv1");
    assert!(cells >= 8 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn every_terminal_list_of_the_hisim_hv2_transistor_solves_its_smoke_operating_point_as_ngspice_does() {
    let (cells, comparisons) = HisimMatrix::walk("smoke_hisim_hv2");
    assert!(cells >= 8 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_hisim_hv1_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = HisimMatrix::walk("hisim_hv1");
    assert!(cells >= 632 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_hisim_hv2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = HisimMatrix::walk("hisim_hv2");
    assert!(cells >= 668 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_hisim2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = HisimMatrix::walk("hisim2");
    assert!(cells >= 1010 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
