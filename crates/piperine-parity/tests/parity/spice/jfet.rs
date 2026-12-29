//! Scope: the parity of the junction field-effect transistors of `std::spice::jfet` with ngspice-47 (design §6.2): the matrix of each
//! device walked against the real oracle, every cell compared under its contract.
//! A matrix of many compiles is walked over its covering set (`spice::covering`); `full_matrices` walks it whole.

use super::family_matrix::{FamilyMatrix, Pinned};

#[test]
fn the_shichman_hodges_jfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("jfet", "jfet", &[], Pinned { cells: 40, features: 105, walked: 28 });
}

#[test]
fn the_parker_skellern_jfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("jfet", "jfet2", &[], Pinned { cells: 41, features: 142, walked: 28 });
}
