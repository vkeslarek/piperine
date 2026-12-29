//! Scope: the parity of the shared parts of the MOS transistors of `std::spice::mosfet` with ngspice-47 (design §6.2): the
//! functions against the C original on a committed grid, and the matrices walked against the real oracle.
//! A matrix of many compiles is walked over its covering set (`spice::covering`); `full_matrices` walks it whole.

use std::path::Path;

use super::family_matrix::{FamilyMatrix, Pinned};
use super::function_grid::FunctionGrid;

#[test]
fn every_shared_mos_function_equals_the_reference_program_on_the_grid() {
    let grid = FunctionGrid::read("mosfet", "std::spice::mosfet");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let values = grid.evaluate(scratch.path());
    let differences = grid.differences(&values);
    assert!(differences.is_empty(), "{} of {} rows differ:\n{}", differences.len(), grid.rows.len(), differences.join("\n"));
}

#[test]
fn the_grid_has_every_function_of_the_shared_mos_module() {
    let grid = FunctionGrid::read("mosfet", "std::spice::mosfet");
    let declared: Vec<String> = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-language/std/spice/mosfet/meyer.msl"))
        .expect("meyer.msl")
        .lines()
        .filter_map(|line| line.strip_prefix("pub fn ").and_then(|rest| rest.split('(').next()).map(str::to_string))
        .collect();
    let missing: Vec<&String> = declared.iter().filter(|name| !grid.functions().contains(&name.as_str())).collect();
    assert!(missing.is_empty(), "no grid row for {missing:?}");
}

/// The matrices of the shared MOS parts: `tests/spice/mosfet/<matrix>`.
struct MosfetMatrix;

impl MosfetMatrix {
    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(name: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("mosfet", name))
    }
}

#[test]
fn the_gate_of_the_meyer_parts_solves_its_operating_point_as_ngspice_does() {
    let (cells, comparisons) = MosfetMatrix::walk("gate_charging");
    // the operating point and the transient of the charged gate
    assert!(cells == 2 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_level_one_mosfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("mosfet", "mos1", &[], Pinned { cells: 82, features: 64, walked: 13 });
}

#[test]
fn the_level_six_mosfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    // the ring oscillator and the inverter chain are walked by `every_mosfet_cell_matches_ngspice` alone (`measurements`):
    // the gate holds no level-six circuit of many stages
    FamilyMatrix::covered("mosfet", "mos6", &["ring_oscillator", "inverter_chain"], Pinned { cells: 55, features: 65, walked: 12 });
}

#[test]
fn the_level_two_mosfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("mosfet", "mos2", &[], Pinned { cells: 103, features: 61, walked: 16 });
}

#[test]
fn the_power_mosfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("mosfet", "vdmos", &[], Pinned { cells: 50, features: 74, walked: 9 });
}

#[test]
fn the_level_three_mosfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("mosfet", "mos3", &[], Pinned { cells: 86, features: 69, walked: 15 });
}

#[test]
fn the_level_nine_mosfet_matches_ngspice_in_the_covering_set_of_its_matrix() {
    FamilyMatrix::covered("mosfet", "mos9", &[], Pinned { cells: 82, features: 67, walked: 15 });
}
