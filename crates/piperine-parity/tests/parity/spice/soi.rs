//! Scope: the parity of the silicon-on-insulator transistors of `std::spice::soi` with ngspice-47 (design §6.2): the matrix
//! of `Soi3`, of each BSIM3SOI model and of `Bsim4Soi`, and the smoke matrix of each model of the family, walked against the real oracle,
//! every cell compared under its contract, and the records of the safe-operating-area check of `Bsim4Soi`.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

use super::host_operating_point::ExceededLimit;

/// The matrices of the silicon-on-insulator transistors: `tests/spice/soi/<matrix>`.
pub(super) struct SoiMatrix;

impl SoiMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/soi").join(name)
    }

    /// The walker of the matrix `name` against ngspice-47.
    fn walker(name: &str) -> MatrixWalker {
        MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete")
    }

    /// Walks the matrix `name` and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        Self::walk_without(name, &[])
    }

    /// Walks the matrix `name` but for the ring oscillators `split`, whose runs are tests of their own ([`ring`](Self::ring)),
    /// and returns the number of cells and of comparisons.
    fn walk_without(name: &str, split: &[&str]) -> (usize, usize) {
        let walked = Self::walker(name).walk_without(split).unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }

    /// Walks the one ring oscillator `case` of the matrix `name`, the heaviest of its cells, and returns the number of
    /// comparisons.
    fn ring(name: &str, case: &str) -> usize {
        Self::walker(name).walk_case(case).unwrap_or_else(|failure| panic!("{failure}")).iter().map(|cell| cell.comparisons).sum()
    }
}

#[test]
fn the_soi3_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("soi3");
    assert!(cells >= 83 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_partially_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix_but_the_rings() {
    let (cells, comparisons) = SoiMatrix::walk_without("bsim3_soi_pd", &["ring51_transient", "ring51_dc"]);
    assert!(cells >= 128 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_fully_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix_but_the_rings() {
    let (cells, comparisons) = SoiMatrix::walk_without("bsim3_soi_fd", &["ring51_transient"]);
    assert!(cells >= 98 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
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
fn the_bsim4soi_transistor_matches_ngspice_in_every_cell_of_its_matrix_but_the_rings() {
    let (cells, comparisons) = SoiMatrix::walk_without("bsim4_soi", &["ring_oscillator"]);
    assert!(cells >= 604 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_ring_of_fifty_one_partially_depleted_stages_oscillates_as_ngspice_s_does() {
    assert!(SoiMatrix::ring("bsim3_soi_pd", "ring51_transient") > 0, "the ring compared nothing");
}

#[test]
fn the_ring_of_fifty_one_partially_depleted_stages_follows_its_supply_as_ngspice_s_does() {
    assert!(SoiMatrix::ring("bsim3_soi_pd", "ring51_dc") > 0, "the ring compared nothing");
}

#[test]
fn the_ring_of_fifty_one_fully_depleted_stages_oscillates_as_ngspice_s_does() {
    assert!(SoiMatrix::ring("bsim3_soi_fd", "ring51_transient") > 0, "the ring compared nothing");
}

#[test]
fn the_ring_of_three_bsim4soi_stages_oscillates_as_ngspice_s_does() {
    assert!(SoiMatrix::ring("bsim4_soi", "ring_oscillator") > 0, "the ring compared nothing");
}

/// The safe-operating-area records of `Bsim4Soi` (`b4soisoachk.c`) on the twins of the `bsim4_soi` matrix: the warnings
/// ngspice-47 prints for the n-channel decks under `.options warn=1`. For the p-channel ones it prints the same messages
/// with the voltages negated.
struct Bsim4SoiSafeOperatingArea;

impl Bsim4SoiSafeOperatingArea {
    /// `nmos_safe_operating_area.cir`: every limit given, at vds 1.5 V, vgs 1 V, vbs 0.5 V.
    const EVERY_LIMIT: [ExceededLimit<'static>; 6] = [
        ExceededLimit { instance: "m1", quantity: "vbd", voltage: -1.0, limit_name: "vbdr_max", limit: 0.8 },
        ExceededLimit { instance: "m1", quantity: "vbs", voltage: 0.5, limit_name: "vbs_max", limit: 0.4 },
        ExceededLimit { instance: "m1", quantity: "vds", voltage: 1.5, limit_name: "vds_max", limit: 1.0 },
        ExceededLimit { instance: "m1", quantity: "vgb", voltage: 0.5, limit_name: "vgb_max", limit: 0.4 },
        ExceededLimit { instance: "m1", quantity: "vgd", voltage: -0.5, limit_name: "vgdr_max", limit: 0.4 },
        ExceededLimit { instance: "m1", quantity: "vgs", voltage: 1.0, limit_name: "vgs_max", limit: 0.8 },
    ];

    /// `nmos_safe_operating_area_soimod2.cir`: with `soimod` 2 the body is no node of the device and stands at 0 V
    /// (`b4soiset.c` 2267-2270) though its terminal is driven at 0.5 V, so `vgb` is 1 V and `vbs` exceeds nothing.
    const IDEAL_FULL_DEPLETION: [ExceededLimit<'static>; 1] = [ExceededLimit { instance: "m1", quantity: "vgb", voltage: 1.0, limit_name: "vgb_max", limit: 0.7 }];

    /// Holds both polarities of the twin `case` (its top `top` behind the polarity) to `wanted`.
    fn hold(case: &str, top: &str, wanted: &[ExceededLimit]) {
        let matrix = SoiMatrix::directory("bsim4_soi");
        ExceededLimit::hold_all(&matrix, &format!("nmos_{case}"), &format!("Nmos{top}"), wanted);
        let negated: Vec<ExceededLimit> = wanted.iter().map(ExceededLimit::negated).collect();
        ExceededLimit::hold_all(&matrix, &format!("pmos_{case}"), &format!("Pmos{top}"), &negated);
    }
}

#[test]
fn the_bsim4_soi_writes_a_record_for_each_limit_ngspice_warns_of() {
    Bsim4SoiSafeOperatingArea::hold("safe_operating_area", "SafeOperatingArea", &Bsim4SoiSafeOperatingArea::EVERY_LIMIT);
    Bsim4SoiSafeOperatingArea::hold("safe_operating_area_soimod2", "SafeOperatingAreaSoimod2", &Bsim4SoiSafeOperatingArea::IDEAL_FULL_DEPLETION);
}
