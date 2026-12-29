//! Scope: the parity of the MESFETs and HFETs of `std::spice::mesfet` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.
//! A matrix of many compiles is walked over its covering set (`spice::covering`); `full_matrices` walks it whole.

use super::family_matrix::{FamilyMatrix, Pinned};

/// The matrices of the MESFETs and HFETs: `tests/spice/mesfet/<matrix>`.
pub(super) struct MesfetMatrix;

impl MesfetMatrix {
    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("mesfet", name))
    }
}

#[test]
fn the_statz_mesfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("mesfet");
    assert!(cells >= 17 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_mesa_model_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("mesfet", "mesa", &[], Pinned { cells: 68, features: 181, walked: 36 });
}

#[test]
fn the_first_hfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("mesfet", "hfet1", &[], Pinned { cells: 36, features: 158, walked: 23 });
}

#[test]
fn the_second_hfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("hfet2");
    assert!(cells >= 21 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
