//! Scope: the parity of the silicon-on-insulator transistors of `std::spice::soi` with ngspice-47 (design §6.2): the matrix
//! of `Soi3`, of each BSIM3SOI model and of `Bsim4Soi`, and the smoke matrix of each model of the family, walked against the real oracle,
//! every cell compared under its contract.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The matrices of the silicon-on-insulator transistors: `tests/spice/soi/<matrix>`.
pub(super) struct SoiMatrix;

impl SoiMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/soi").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_soi3_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("soi3");
    assert!(cells >= 83 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_partially_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("bsim3_soi_pd");
    assert!(cells >= 130 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_fully_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("bsim3_soi_fd");
    assert!(cells >= 100 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_dynamically_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("bsim3_soi_dd");
    assert!(cells >= 113 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn every_terminal_list_of_the_soi3_transistor_solves_its_smoke_operating_point_as_ngspice_does() {
    let (cells, comparisons) = SoiMatrix::walk("smoke_soi3");
    assert!(cells >= 12 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn every_terminal_list_of_the_partially_depleted_bsim3soi_transistor_solves_its_smoke_operating_point_as_ngspice_does() {
    let (cells, comparisons) = SoiMatrix::walk("smoke_bsim3_soi_pd");
    assert!(cells >= 28 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn every_terminal_list_of_the_fully_depleted_bsim3soi_transistor_solves_its_smoke_operating_point_as_ngspice_does() {
    let (cells, comparisons) = SoiMatrix::walk("smoke_bsim3_soi_fd");
    assert!(cells >= 24 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn every_terminal_list_of_the_dynamically_depleted_bsim3soi_transistor_solves_its_smoke_operating_point_as_ngspice_does() {
    let (cells, comparisons) = SoiMatrix::walk("smoke_bsim3_soi_dd");
    assert!(cells >= 16 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn every_terminal_list_of_the_bsim4soi_transistor_solves_its_smoke_operating_point_as_ngspice_does() {
    let (cells, comparisons) = SoiMatrix::walk("smoke_bsim4_soi");
    assert!(cells >= 72 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_bsim4soi_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("bsim4_soi");
    assert!(cells >= 605 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
