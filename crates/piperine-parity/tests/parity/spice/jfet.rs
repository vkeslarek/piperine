//! Scope: the parity of the junction field-effect transistors of `std::spice::jfet` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.

use super::family_matrix::FamilyMatrix;

/// The matrices of the JFETs: `tests/spice/jfet/<matrix>`.
pub(super) struct JfetMatrix;

impl JfetMatrix {
    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("jfet", name))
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
