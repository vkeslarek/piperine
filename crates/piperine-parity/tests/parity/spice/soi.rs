//! Scope: the parity of the silicon-on-insulator transistors of `std::spice::soi` with ngspice-47 (design §6.2): the matrix
//! of `Soi3`, of each BSIM3SOI model and of `Bsim4Soi`, and the smoke matrix of each model of the family, walked against the real oracle,
//! every cell compared under its contract, the refusals of the twins whose search the library does not finish, and the records of the
//! safe-operating-area check of `Bsim4Soi`.

use std::path::{Path, PathBuf};

use piperine_parity::contract::ToleranceContract;
use piperine_parity::deep_stack::DeepStack;
use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::recorded::RecordedPoints;
use piperine_parity::spice::walker::{MatrixWalker, TwinRun};

use super::family_matrix::FamilyMatrix;
use super::host_operating_point::ExceededLimit;

/// The matrices of the silicon-on-insulator transistors: `tests/spice/soi/<matrix>`.
pub(super) struct SoiMatrix;

impl SoiMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/soi").join(name)
    }

    /// Walks the matrix `name` and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        Self::walk_without(name, &[])
    }

    /// Walks the matrix `name` but for the ring oscillators `split`, whose runs are tests of their own ([`ring`](Self::ring)),
    /// and returns the number of cells and of comparisons.
    fn walk_without(name: &str, split: &[&str]) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("soi", name).without(split).unwrap_or_else(|refusal| panic!("{refusal}")))
    }

    /// Walks the one ring oscillator `case` of the matrix `name`, the heaviest of its cells, and returns the number of
    /// comparisons.
    fn ring(name: &str, case: &str) -> usize {
        FamilyMatrix::totals(FamilyMatrix::walk("soi", name).only(case).unwrap_or_else(|refusal| panic!("{refusal}"))).1
    }
}

#[test]
fn the_soi3_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("soi3");
    // 72 are the twins of the matrix: the eleven AC cases apart under SOI3-2 and BSIM3V1-2 are held by `source_behavior`
    // (`recorded_deviations.tsv`)
    assert!(cells == 72 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_partially_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix_but_the_rings() {
    let (cells, comparisons) = SoiMatrix::walk_without("bsim3_soi_pd", &["ring51_transient", "ring51_dc"]);
    // 126 are the twins of the matrix but the rings; the two AC twins of capmod 3 are held by `source_behavior`
    // (B3SOIPD-8, `recorded_deviations.tsv`)
    assert!(cells == 126 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_fully_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix_but_the_rings() {
    let (cells, comparisons) = SoiMatrix::walk_without("bsim3_soi_fd", &["ring51_transient"]);
    assert!(cells >= 98 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_dynamically_depleted_bsim3soi_transistor_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = SoiMatrix::walk("bsim3_soi_dd");
    // 110 are the twins of the matrix: ac_accumulation is held by `source_behavior` (L120), and three twins the solver
    // does not finish by the test of their refusals (V41, V42)
    assert!(cells == 110 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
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
/// with the voltages negated. A record carries the instance path of its site (§19 rule 1): the twins place `Bsim4SoiBodyNode`,
/// whose transistor is its instance `device`, a level ngspice's card does not have.
struct Bsim4SoiSafeOperatingArea;

impl Bsim4SoiSafeOperatingArea {
    /// `nmos_safe_operating_area.cir`: every limit given, at vds 1.5 V, vgs 1 V, vbs 0.5 V.
    const EVERY_LIMIT: [ExceededLimit<'static>; 6] = [
        ExceededLimit { instance: "m1.device", quantity: "vbd", voltage: -1.0, limit_name: "vbdr_max", limit: 0.8 },
        ExceededLimit { instance: "m1.device", quantity: "vbs", voltage: 0.5, limit_name: "vbs_max", limit: 0.4 },
        ExceededLimit { instance: "m1.device", quantity: "vds", voltage: 1.5, limit_name: "vds_max", limit: 1.0 },
        ExceededLimit { instance: "m1.device", quantity: "vgb", voltage: 0.5, limit_name: "vgb_max", limit: 0.4 },
        ExceededLimit { instance: "m1.device", quantity: "vgd", voltage: -0.5, limit_name: "vgdr_max", limit: 0.4 },
        ExceededLimit { instance: "m1.device", quantity: "vgs", voltage: 1.0, limit_name: "vgs_max", limit: 0.8 },
    ];

    /// `nmos_safe_operating_area_soimod2.cir`: with `soimod` 2 the body is no node of the device and stands at 0 V
    /// (`b4soiset.c` 2267-2270) though its terminal is driven at 0.5 V, so `vgb` is 1 V and `vbs` exceeds nothing.
    const IDEAL_FULL_DEPLETION: [ExceededLimit<'static>; 1] = [ExceededLimit { instance: "m1.device", quantity: "vgb", voltage: 1.0, limit_name: "vgb_max", limit: 0.7 }];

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

/// A twin of the dynamically depleted SOI transistor whose search the solver does not finish: ngspice-47 solves it, the
/// library refuses it by name. The day it solves, or fails otherwise, this fails and the twin goes back to its matrix.
struct UnfinishedSearch {
    /// The `.cir` and `.msl` of the matrix.
    case: &'static str,
    /// The analysis, as a matrix names it.
    analysis: &'static str,
    /// What the twin compares.
    quantities: &'static [&'static str],
    /// The contract of the cell.
    contract: ToleranceContract,
    /// What the refusal says: the code of the solve, or where the transient stops.
    refusal: &'static str,
}

impl UnfinishedSearch {
    /// The currents of the seven transistors of the full card.
    const FULL_CARD_CURRENTS: &'static [&'static str] = &["i(vd1)", "i(vd2)", "i(vd3)", "i(vd4)", "i(vd5)", "i(vd6)", "i(vd7)"];

    /// The transient that stops at the foot of the gate pulse, under either name.
    const fn self_heating(case: &'static str) -> UnfinishedSearch {
        UnfinishedSearch { case, analysis: "tran", quantities: &["v(d)"], contract: ToleranceContract::TRAN_VOLTAGE, refusal: "64 consecutive rejected attempts from t = 2.299997e-9 s" }
    }

    /// Runs the twin and requires its refusal.
    fn hold(self) {
        DeepStack::run(move || {
            let walker = MatrixWalker::new(&SoiMatrix::directory("bsim3_soi_dd"), Ngspice::from_environment()).unwrap_or_else(|refusal| panic!("{refusal}"));
            let quantities: Vec<String> = self.quantities.iter().map(|quantity| quantity.to_string()).collect();
            let twin = TwinRun { analysis: self.analysis, case: self.case, quantities: &quantities, contract: self.contract, input: None };
            let refusal = walker.walk_recorded(&twin, RecordedPoints::default()).expect_err("the twin solves: move it back to its matrix");
            assert!(refusal.contains(self.refusal), "{}: the refusal is another one: {refusal}", self.case);
        });
    }
}

#[test]
fn the_searches_the_library_does_not_finish_are_refused_by_name() {
    UnfinishedSearch { case: "full_card_transfer", analysis: "op", quantities: UnfinishedSearch::FULL_CARD_CURRENTS, contract: ToleranceContract::DC_CURRENT, refusal: "E0505" }.hold();
    UnfinishedSearch::self_heating("self_heating_transient").hold();
    UnfinishedSearch::self_heating("self_heating_transient_card").hold();
}
