//! Scope: the parity of the MESFETs and HFETs of `std::spice::mesfet` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use super::family_matrix::FamilyMatrix;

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
fn the_mesa_model_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("mesa");
    assert!(cells >= 43 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_first_hfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("hfet1");
    assert!(cells >= 24 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_second_hfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MesfetMatrix::walk("hfet2");
    assert!(cells >= 21 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
