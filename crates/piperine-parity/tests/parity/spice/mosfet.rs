//! Scope: the parity of the shared parts of the MOS transistors of `std::spice::mosfet` with ngspice-47 (design §6.2): the
//! functions against the C original on a committed grid, and the matrices walked against the real oracle.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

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
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/mosfet").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_gate_of_the_meyer_parts_solves_its_operating_point_as_ngspice_does() {
    let (cells, comparisons) = MosfetMatrix::walk("gate_charging");
    assert!(cells == 1 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_level_one_mosfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MosfetMatrix::walk("mos1");
    assert!(cells >= 60 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_level_six_mosfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MosfetMatrix::walk("mos6");
    assert!(cells >= 40 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_level_two_mosfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MosfetMatrix::walk("mos2");
    assert!(cells >= 79 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_power_mosfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MosfetMatrix::walk("vdmos");
    assert!(cells >= 31 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_level_three_mosfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MosfetMatrix::walk("mos3");
    assert!(cells >= 64 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_level_nine_mosfet_matches_ngspice_in_every_cell_of_its_matrix() {
    let (cells, comparisons) = MosfetMatrix::walk("mos9");
    assert!(cells >= 60 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}
