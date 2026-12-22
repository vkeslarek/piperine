//! Scope: the parity of the diodes of `std::spice::diode` and of the shared junction functions of `std::spice::junction`
//! with ngspice-47 (design §6.2): the functions against the C original on a committed grid, the diode's matrices walked
//! against the real oracle.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::project::ParityProject;
use piperine_parity::spice::walker::MatrixWalker;

use super::function_grid::FunctionGrid;

#[test]
fn every_junction_function_equals_the_reference_program_on_the_grid() {
    let grid = FunctionGrid::read("diode", "std::spice::junction");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let values = grid.evaluate(scratch.path());
    let differences = grid.differences(&values);
    assert!(differences.is_empty(), "{} of {} rows differ:\n{}", differences.len(), grid.rows.len(), differences.join("\n"));
}

#[test]
fn the_grid_has_every_function_of_the_junction_module() {
    let grid = FunctionGrid::read("diode", "std::spice::junction");
    let declared: Vec<String> = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-language/std/spice/junction.msl"))
        .expect("junction.msl")
        .lines()
        .filter_map(|line| line.strip_prefix("pub fn ").and_then(|rest| rest.split('(').next()).map(str::to_string))
        .collect();
    let missing: Vec<&String> = declared.iter().filter(|name| !grid.functions().contains(&name.as_str())).collect();
    assert!(missing.is_empty(), "no grid row for {missing:?}");
}

#[test]
fn the_logarithmic_limit_leaves_a_value_that_has_not_moved_where_it_is() {
    let grid = FunctionGrid::read("diode", "std::spice::junction");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let values = grid.evaluate(scratch.path());
    let unmoved: Vec<(f64, f64)> = grid.rows.iter().zip(&values).filter(|(row, _)| row.function == "limitlog" && row.arguments[0] == row.arguments[1]).map(|(row, value)| (row.arguments[0], *value)).collect();
    assert!(unmoved.len() >= 5, "the grid holds {} unmoved rows", unmoved.len());
    for (argument, value) in unmoved {
        assert_eq!(argument, value, "limitlog(x, x) must be x, as `limit` asks (§18 rule 8)");
    }
}

/// The diode's matrices: `tests/spice/diode/<matrix>`.
pub(super) struct DiodeMatrix;

impl DiodeMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/diode").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        let walker = MatrixWalker::new(&Self::directory(name), Ngspice::from_environment()).expect("the matrix is complete");
        let walked = walker.walk().unwrap_or_else(|failure| panic!("{failure}"));
        (walked.len(), walked.iter().map(|cell| cell.comparisons).sum())
    }
}

#[test]
fn the_diode_currents_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = DiodeMatrix::walk("currents");
    assert!(cells >= 13 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_diode_charge_noise_and_reported_quantities_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = DiodeMatrix::walk("charge");
    assert!(cells >= 6 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_geometric_and_self_heating_diodes_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = DiodeMatrix::walk("variants");
    assert!(cells >= 7 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_diodes_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = DiodeMatrix::walk("diodes");
    assert!(cells >= 45 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

/// The count of nodes of a design that places one `Diode` with the given params between a node and ground.
struct DiodeNodes;

impl DiodeNodes {
    /// The nodes of `Top` with `Diode { params }(x, gnd)` in it.
    fn count(params: &str) -> usize {
        let scratch = tempfile::tempdir().expect("a scratch directory");
        let path = scratch.path().join("nodes.msl");
        let text = format!("use std::spice::diode::Diode;\nmodule Top() {{ signal x: Electrical; let d1 = Diode {{ {params} }}(x, gnd); }}\n");
        std::fs::write(&path, text).expect("the design is written");
        ParityProject::new(&path).elaborate("Top").unwrap_or_else(|refused| panic!("{refused}")).nodes().count()
    }
}

#[test]
fn a_diode_has_an_internal_node_for_each_series_resistance_that_is_positive() {
    let none = DiodeNodes::count("rs: 0.0");
    assert_eq!(DiodeNodes::count("rs: 10.0"), none + 1, "rs above zero adds the anode node");
    assert_eq!(DiodeNodes::count("rs: 10.0, jsw: 1e-14, rsw: Some(3.0)"), none + 2, "rsw given adds the sidewall node");
    assert_eq!(DiodeNodes::count("rs: 0.0, jsw: 1e-14"), none, "no sidewall resistance given: the sidewall shares the junction");
}
