//! Scope: the parity of the diodes of `std::spice::diode` and of the shared junction functions of `std::spice::junction`
//! with ngspice-47 (design §6.2): the functions against the C original on a committed grid, the diode's matrices walked
//! against the real oracle.

use std::path::{Path, PathBuf};

use piperine_parity::ngspice::Ngspice;
use piperine_parity::project::ParityProject;
use piperine_parity::spice::walker::MatrixWalker;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};

/// One row of `tests/spice/diode/functions/grid.tsv`: a function of `std::spice::junction`, its arguments and the value
/// the reference program returns (`reference.c`, printed with 17 significant digits).
struct GridRow {
    function: String,
    arguments: Vec<f64>,
    expected: f64,
}

impl GridRow {
    /// The row a line of the grid holds: the function, then its arguments, then the C value.
    fn parse(line: &str) -> GridRow {
        let mut fields = line.split('\t');
        let function = fields.next().expect("a function name").to_string();
        let mut numbers: Vec<f64> = fields.map(|field| field.parse().unwrap_or_else(|_| panic!("`{field}` is no number"))).collect();
        let expected = numbers.pop().expect("a value");
        GridRow { function, arguments: numbers, expected }
    }
}

/// The grid of the junction functions, run through the compiled design.
struct JunctionGrid {
    rows: Vec<GridRow>,
}

impl JunctionGrid {
    /// The relative bound of the criterion of the junction functions: each function equals its C original to 1e-12 relative.
    const RELATIVE_BOUND: f64 = 1e-12;

    /// The grid `tests/spice/diode/functions/grid.tsv` holds.
    fn read() -> JunctionGrid {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/diode/functions/grid.tsv");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        JunctionGrid { rows: text.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).map(GridRow::parse).collect() }
    }

    /// The names of the functions of the grid, each once.
    fn functions(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.rows.iter().map(|row| row.function.as_str()).collect();
        names.dedup();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// The text of the design: a module per function that holds its node at the function's value, and a top that places
    /// one of them for each row.
    fn source(&self) -> String {
        let mut text = format!("use std::spice::junction::{{{}}};\n", self.functions().join(", "));
        for function in self.functions() {
            let count = self.rows.iter().find(|row| row.function == function).map(|row| row.arguments.len()).expect("a row");
            let params: Vec<String> = (0..count).map(|index| format!("a{index}: f64;")).collect();
            let arguments: Vec<String> = (0..count).map(|index| format!("a{index}")).collect();
            text.push_str(&format!("module Held_{function}(o: Electrical) {{ {} }}\nanalog for Held_{function} {{ v(o, gnd) +> {function}({}); }}\n", params.join(" "), arguments.join(", ")));
        }
        text.push_str("module Top() {\n");
        for (index, row) in self.rows.iter().enumerate() {
            let bindings: Vec<String> = row.arguments.iter().enumerate().map(|(position, value)| format!("a{position}: {value:?}")).collect();
            text.push_str(&format!("    signal o{index}: Electrical;\n    let h{index} = Held_{}{{ {} }}(o{index});\n", row.function, bindings.join(", ")));
        }
        text.push_str("}\n");
        text
    }

    /// The value each row's node takes at the operating point of the compiled design.
    fn evaluate(&self, directory: &Path) -> Vec<f64> {
        let path: PathBuf = directory.join("junction_grid.msl");
        std::fs::write(&path, self.source()).expect("the bench is written");
        let mut running = ParityProject::new(&path).compile("Top").unwrap_or_else(|refused| panic!("{refused}"));
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        (0..self.rows.len())
            .map(|index| {
                let node = running.ir.node_at(&format!("Top.o{index}")).unwrap_or_else(|| panic!("node o{index}"));
                solved.get_node(&NodeIdentifier::Anonymous(node.id().index())).expect("the node has a value")
            })
            .collect()
    }

    /// The rows whose value differs from the C original beyond the bound, as sentences.
    fn differences(&self, values: &[f64]) -> Vec<String> {
        self.rows
            .iter()
            .zip(values)
            .filter(|(row, value)| (row.expected - **value).abs() > Self::RELATIVE_BOUND * row.expected.abs().max(value.abs()))
            .map(|(row, value)| format!("{}({:?}) = {value:e}, the reference program gives {:e}", row.function, row.arguments, row.expected))
            .collect()
    }
}

#[test]
fn every_junction_function_equals_the_reference_program_on_the_grid() {
    let grid = JunctionGrid::read();
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let values = grid.evaluate(scratch.path());
    let differences = grid.differences(&values);
    assert!(differences.is_empty(), "{} of {} rows differ:\n{}", differences.len(), grid.rows.len(), differences.join("\n"));
}

#[test]
fn the_grid_has_every_function_of_the_junction_module() {
    let grid = JunctionGrid::read();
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
    let grid = JunctionGrid::read();
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let values = grid.evaluate(scratch.path());
    let unmoved: Vec<(f64, f64)> = grid.rows.iter().zip(&values).filter(|(row, _)| row.function == "limitlog" && row.arguments[0] == row.arguments[1]).map(|(row, value)| (row.arguments[0], *value)).collect();
    assert!(unmoved.len() >= 5, "the grid holds {} unmoved rows", unmoved.len());
    for (argument, value) in unmoved {
        assert_eq!(argument, value, "limitlog(x, x) must be x, as `limit` asks (§18 rule 8)");
    }
}

/// The diode's matrices: `tests/spice/diode/<matrix>`.
struct DiodeMatrix;

impl DiodeMatrix {
    /// The directory of the matrix `name`.
    fn directory(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/diode").join(name)
    }

    /// Walks the matrix `name` against ngspice-47 and returns the number of cells and of comparisons.
    fn walk(name: &str) -> (usize, usize) {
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
