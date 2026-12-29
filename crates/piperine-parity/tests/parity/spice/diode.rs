//! Scope: the parity of the diodes of `std::spice::diode` and of the shared junction functions of `std::spice::junction`
//! with ngspice-47 (design §6.2): the functions against the C original on a committed grid, the diode's matrices walked
//! against the real oracle.
//! A matrix of many compiles is walked over its covering set (`spice::covering`); `full_matrices` walks it whole.

use std::path::Path;

use piperine_parity::contract::ToleranceContract;
use piperine_parity::project::ParityProject;

use super::family_matrix::{FamilyMatrix, Pinned};
use super::function_grid::{FunctionGrid, GridRow};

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

/// At a grading of 1 the integral of the capacitance is the logarithm, below the boundary and above it, and the charge
/// moves continuously to it from the power form.
#[test]
fn the_junction_charge_at_an_exponent_of_one_is_the_limit_of_the_power_form() {
    let (capacitance, potential, coefficient) = (2.2e-12, 0.7_f64, 0.5_f64);
    let boundary = coefficient * potential;
    // below `fc * vj` the logarithm; above it the linearization of `diotemp.c` with `m = 1`
    let limit = |voltage: f64| {
        if voltage < boundary {
            -potential * capacitance * (-voltage / potential).ln_1p()
        } else {
            let start = -potential * (1.0 - coefficient).ln();
            let f2 = (1.0 - coefficient) * (1.0 - coefficient);
            let linear = (1.0 - coefficient * 2.0) * (voltage - boundary) + (voltage * voltage - boundary * boundary) / (potential + potential);
            capacitance * start + capacitance / f2 * linear
        }
    };
    let voltages = [-2.0, 0.3, 0.6];
    let mut grid = FunctionGrid::read("diode", "std::spice::junction");
    grid.rows = voltages
        .iter()
        .flat_map(|&voltage| [1.0, 0.999999].map(|grading| GridRow { function: "depletion_charge".to_string(), arguments: vec![voltage, capacitance, potential, grading, coefficient], expected: limit(voltage) }))
        .collect();
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let values = grid.evaluate(scratch.path());
    for (pair, voltage) in values.chunks(2).zip(voltages) {
        let expected = limit(voltage);
        assert!(ToleranceContract::FUNCTION_GRID.holds(expected, pair[0]), "at {voltage} V: {:e}, the logarithm gives {expected:e}", pair[0]);
        assert!(((pair[1] - pair[0]) / expected).abs() < 1e-5, "at {voltage} V: m = 0.999999 gives {:e}, m = 1 gives {:e}", pair[1], pair[0]);
    }
}

/// The diode's matrices: `tests/spice/diode/<matrix>`.
pub(super) struct DiodeMatrix;

impl DiodeMatrix {
    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    pub(super) fn walk(name: &str) -> (usize, usize) {
        FamilyMatrix::totals(FamilyMatrix::walk("diode", name))
    }
}

#[test]
fn the_diode_currents_match_ngspice_in_every_cell_of_their_matrix() {
    let (cells, comparisons) = DiodeMatrix::walk("currents");
    assert!(cells >= 13 && comparisons >= cells, "the matrix compared {comparisons} quantities in {cells} cells");
}

#[test]
fn the_diodes_match_ngspice_in_the_covering_set_of_their_matrix() {
    FamilyMatrix::covered("diode", "diodes", &[], Pinned { cells: 62, features: 138, walked: 34 });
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
