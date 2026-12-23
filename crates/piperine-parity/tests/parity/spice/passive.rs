//! Scope: the parity of the passives of `std::spice::passive` with ngspice-47 (design §6.2): the matrix of each device
//! walked against the real oracle, every cell compared under its contract.

use super::family_matrix::FamilyMatrix;

/// The matrices of the passives: `tests/spice/passive/<device>`.
pub(super) struct PassiveMatrix;

impl PassiveMatrix {
    /// Walks the matrix of `device` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(device: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("passive", device))
    }
}

#[test]
fn the_capacitors_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = PassiveMatrix::walk("capacitor");
    assert!(cells >= 3 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_inductors_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = PassiveMatrix::walk("inductor");
    assert!(cells >= 3 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_resistors_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = PassiveMatrix::walk("resistor");
    assert!(cells >= 2 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
