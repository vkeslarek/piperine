//! Scope: the parity of the linear controlled sources of `std::spice::controlled` with ngspice-47 (design §6.2): the matrix of each device
//! walked against the real oracle, every cell compared under its contract.

use super::family_matrix::FamilyMatrix;

/// The matrices of the linear controlled sources: `tests/spice/controlled/<device>`.
struct ControlledMatrix;

impl ControlledMatrix {
    /// Walks the matrix of `device` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(device: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("controlled", device))
    }
}

#[test]
fn the_linear_controlled_sources_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = ControlledMatrix::walk("linear");
    assert!(cells >= 4 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
