//! Scope: the parity of the HiSIM transistors of `std::spice::hisim` with ngspice-47 (design §6.2): the matrix of `Hisim2`
//! and of the HiSIM_HV models, and the smoke matrix of each model of the family, walked against the real oracle, every
//! cell compared under its contract; the cells a recorded deviation of ngspice-47 touches are `reason` cells of their matrix
//! (`.specs/features/spice-models/deviations.md`, its `HSM` rows).

use super::family_matrix::FamilyMatrix;

/// The matrices of the HiSIM transistors: `tests/spice/hisim/<matrix>`.
pub(super) struct HisimMatrix;

impl HisimMatrix {
    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("hisim", name))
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
    // 748: `nmos_ac_overlap_source_doping` and its pmos twin are recorded deviations (deviations.md HSM-10), compared
    // point by point by `source_behavior`; `nmos_ac_zero_drain_bias` is a cell
    assert!(cells >= 748 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_hisim_hv2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = HisimMatrix::walk("hisim_hv2");
    assert!(cells >= 812 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_hisim2_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = HisimMatrix::walk("hisim2");
    // 860: `nmos_ac_lateral_field` and its pmos twin are recorded deviations (deviations.md HSM-9), compared point by
    // point by `source_behavior`; so are the noise cells of the two `noise_induced_gate_reverse` cases (HSM-2), which
    // stay cells; `nmos_ac_zero_drain_bias` is a cell
    assert!(cells >= 860 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
