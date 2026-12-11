//! Scope: the grids of the shared functions of `std::spice`: a function of the library against the C original of ngspice-47 on a
//! committed grid (`reference.c` prints it), run through the compiled design.

use std::path::{Path, PathBuf};

use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};

/// One row of a `grid.tsv`: a function of a library namespace, its arguments and the value the reference program returns
/// (`reference.c`, printed with 17 significant digits).
pub struct GridRow {
    /// The function.
    pub function: String,
    /// Its arguments.
    pub arguments: Vec<f64>,
    /// The value of the C original.
    pub expected: f64,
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

/// The grid of the functions of one namespace, run through the compiled design.
pub struct FunctionGrid {
    /// The rows, in the order of the file.
    pub rows: Vec<GridRow>,
    namespace: String,
}

impl FunctionGrid {
    /// The relative bound of the criterion of the shared functions: each function equals its C original to 1e-12 relative.
    const RELATIVE_BOUND: f64 = 1e-12;

    /// The grid `tests/spice/<family>/functions/grid.tsv` holds, for the functions of `namespace`.
    pub fn read(family: &str, namespace: &str) -> FunctionGrid {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(family).join("functions/grid.tsv");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        FunctionGrid { rows: text.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).map(GridRow::parse).collect(), namespace: namespace.to_string() }
    }

    /// The names of the functions of the grid, each once.
    pub fn functions(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.rows.iter().map(|row| row.function.as_str()).collect();
        names.dedup();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// The text of the design: a module per function that holds its node at the function's value, and a top that places
    /// one of them for each row.
    fn source(&self) -> String {
        let mut text = format!("use {}::{{{}}};\n", self.namespace, self.functions().join(", "));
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
    pub fn evaluate(&self, directory: &Path) -> Vec<f64> {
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
    pub fn differences(&self, values: &[f64]) -> Vec<String> {
        self.rows
            .iter()
            .zip(values)
            .filter(|(row, value)| (row.expected - **value).abs() > Self::RELATIVE_BOUND * row.expected.abs().max(value.abs()))
            .map(|(row, value)| format!("{}({:?}) = {value:e}, the reference program gives {:e}", row.function, row.arguments, row.expected))
            .collect()
    }
}
