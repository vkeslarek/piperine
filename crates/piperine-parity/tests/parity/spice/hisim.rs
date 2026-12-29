//! Scope: the parity of the HiSIM transistors of `std::spice::hisim` with ngspice-47 (design §6.2): the matrix of `Hisim2`
//! and of the HiSIM_HV models, and the smoke matrix of each model of the family, walked against the real oracle, every
//! cell compared under its contract; the cells a recorded deviation of ngspice-47 touches are `reason` cells of their matrix
//! (`.specs/features/spice-models/deviations.md`, its `HSM` rows). A large matrix is walked over its covering set
//! (`spice::covering`); `full_matrices` walks it whole.

use super::family_matrix::{FamilyMatrix, Pinned};

/// The matrices of the HiSIM transistors: `tests/spice/hisim/<matrix>`.
pub(super) struct HisimMatrix;

impl HisimMatrix {
    /// The circuits of several HiSIM transistors, which the covering sets leave out: each takes minutes of a slow model,
    /// and `full_matrices` of the target `measurements` walks them. What the gate loses: a HiSIM transistor driving another
    /// in a transient (and in HiSIM_HV2 the four params only its ring gives); one-transistor transients stay.
    const STAGED: &'static [&'static str] = &["ring_oscillator", "inverter_chain"];
}

#[test]
fn the_hisim2_transistor_solves_its_smoke_operating_points_as_ngspice_does() {
    FamilyMatrix::covered("hisim", "smoke_hisim2", &[], Pinned { cells: 15, features: 242, walked: 6 });
}

#[test]
fn the_hisim_hv1_smoke_operating_points_match_ngspice_in_the_covering_set_of_their_matrix() {
    FamilyMatrix::covered("hisim", "smoke_hisim_hv1", &[], Pinned { cells: 8, features: 317, walked: 2 });
}

#[test]
fn the_hisim_hv2_smoke_operating_points_match_ngspice_in_the_covering_set_of_their_matrix() {
    FamilyMatrix::covered("hisim", "smoke_hisim_hv2", &[], Pinned { cells: 8, features: 353, walked: 2 });
}

#[test]
fn the_hisim_hv1_transistor_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("hisim", "hisim_hv1", HisimMatrix::STAGED, Pinned { cells: 746, features: 8, walked: 2 });
}

#[test]
fn the_hisim_hv2_transistor_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("hisim", "hisim_hv2", HisimMatrix::STAGED, Pinned { cells: 810, features: 754, walked: 35 });
}

#[test]
fn the_hisim2_transistor_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("hisim", "hisim2", HisimMatrix::STAGED, Pinned { cells: 858, features: 567, walked: 32 });
}
