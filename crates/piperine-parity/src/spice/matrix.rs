//! The matrix of a model (design §6.2): the rows are conditions, the columns are analyses, and a cell is one twin or a
//! recorded reason it has none. `matrix.toml` writes the cells; a tolerance is never written there: a cell names the
//! `ToleranceContract` constant that judges it.

use std::path::Path;

use crate::contract::ToleranceContract;
use crate::spice::deck::AnalysisCard;

/// Why a `matrix.toml` was refused: the sentence names the file or the cell and what is wrong.
#[derive(Clone, Debug, PartialEq)]
pub struct MatrixRefusal {
    /// The sentence.
    pub message: String,
}

impl MatrixRefusal {
    /// A refusal that says `message`.
    fn new(message: impl Into<String>) -> MatrixRefusal {
        MatrixRefusal { message: message.into() }
    }
}

impl std::fmt::Display for MatrixRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

/// A `ToleranceContract` named by its constant: the only way a cell says how close the two simulators must be.
#[derive(Clone, Copy, Debug)]
pub struct ContractName {
    name: &'static str,
    contract: ToleranceContract,
}

impl ContractName {
    /// Every contract of `contract.rs`, by the name of its constant.
    const ALL: [ContractName; 11] = [
        ContractName { name: "DC_VOLTAGE", contract: ToleranceContract::DC_VOLTAGE },
        ContractName { name: "DC_CURRENT", contract: ToleranceContract::DC_CURRENT },
        ContractName { name: "AC_MAGNITUDE", contract: ToleranceContract::AC_MAGNITUDE },
        ContractName { name: "AC_PHASE", contract: ToleranceContract::AC_PHASE },
        ContractName { name: "TRAN_VOLTAGE", contract: ToleranceContract::TRAN_VOLTAGE },
        ContractName { name: "TF_RATIO", contract: ToleranceContract::TF_RATIO },
        ContractName { name: "PZ_ROOT", contract: ToleranceContract::PZ_ROOT },
        ContractName { name: "SENSITIVITY", contract: ToleranceContract::SENSITIVITY },
        ContractName { name: "NOISE", contract: ToleranceContract::NOISE },
        ContractName { name: "STATISTICAL", contract: ToleranceContract::STATISTICAL },
        ContractName { name: "FLICKER_BANK", contract: ToleranceContract::FLICKER_BANK },
    ];

    /// The contract whose constant is called `name`; a name that is no constant is refused, listing the constants.
    pub fn resolve(name: &str) -> Result<ContractName, MatrixRefusal> {
        ContractName::ALL.iter().find(|candidate| candidate.name == name).copied().ok_or_else(|| {
            let known: Vec<&str> = ContractName::ALL.iter().map(|candidate| candidate.name).collect();
            MatrixRefusal::new(format!("`{name}` is no constant of ToleranceContract; the contracts are {}", known.join(", ")))
        })
    }

    /// The name of the constant.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The contract.
    pub fn contract(&self) -> ToleranceContract {
        self.contract
    }
}

/// What the cell of a matrix holds.
#[derive(Clone, Debug)]
pub enum CellBody {
    /// A twin, `<case>.cir` and `<case>.msl` beside the matrix, compared on `quantities` under `contract`.
    Twin {
        /// The name of the pair of files.
        case: String,
        /// What is compared: `v(out)`.
        quantities: Vec<String>,
        /// The contract that judges the comparison.
        contract: ContractName,
        /// The instance of the twin whose stimulus is the input of a pole-zero run, when the cell has one.
        input: Option<String>,
        /// The windows of time a transient cell compares, when the cell names them (`compared`); empty, every row.
        compared: Vec<TimeWindow>,
    },
    /// No twin, and the reason there is none.
    Refused {
        /// The reason.
        reason: String,
    },
    /// Neither: the gate of matrix completeness fails on it.
    Empty,
}

/// A window of time a transient cell compares, both ends included, in seconds: written in `matrix.toml` as a pair of
/// SPICE values (`["2.4n", "3.9n"]`), the times of the deck, not a tolerance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeWindow {
    /// The first time compared.
    pub from: f64,
    /// The last time compared.
    pub to: f64,
}

impl TimeWindow {
    /// Whether `time` lies in the window.
    pub fn contains(&self, time: f64) -> bool {
        self.from <= time && time <= self.to
    }

    /// Whether `windows` lets `time` be compared: every time when there is no window, else a time inside one.
    pub fn admits(windows: &[TimeWindow], time: f64) -> bool {
        windows.is_empty() || windows.iter().any(|window| window.contains(time))
    }
}

/// One cell: a condition under an analysis.
#[derive(Clone, Debug)]
pub struct Cell {
    /// The row: what is set up (`forward`, `three temperatures`).
    pub condition: String,
    /// The column: `op`, `dc`, `ac`, `tran`, `noise`, `tf`, `pz`, `sens`, `distortion`.
    pub analysis: String,
    /// The twin, or the reason, or neither.
    pub body: CellBody,
}

impl Cell {
    /// The words that name the cell in a message.
    pub fn label(&self) -> String {
        format!("the cell of condition `{}` under analysis `{}`", self.condition, self.analysis)
    }
}

/// The matrix of one model.
#[derive(Clone, Debug)]
pub struct Matrix {
    cells: Vec<Cell>,
}

impl Matrix {
    /// The analyses a cell may name.
    const ANALYSES: [&'static str; 9] = ["op", "dc", "ac", "tran", "noise", "tf", "pz", "sens", "distortion"];

    /// The keys a cell may hold; any other key, a number among them, is refused.
    const KEYS: [&'static str; 8] = ["condition", "analysis", "case", "quantities", "contract", "reason", "input", "compared"];

    /// The matrix `matrix.toml` of `directory` holds.
    pub fn read(directory: &Path) -> Result<Matrix, MatrixRefusal> {
        let path = directory.join("matrix.toml");
        let text = std::fs::read_to_string(&path).map_err(|error| MatrixRefusal::new(format!("{}: {error}", path.display())))?;
        Matrix::parse(&text).map_err(|refusal| MatrixRefusal::new(format!("{}: {refusal}", path.display())))
    }

    /// The matrix the text of a `matrix.toml` writes.
    pub fn parse(text: &str) -> Result<Matrix, MatrixRefusal> {
        let table: toml::Table = text.parse().map_err(|error| MatrixRefusal::new(format!("not TOML: {error}")))?;
        let cells = table.get("cell").and_then(toml::Value::as_array).ok_or_else(|| MatrixRefusal::new("holds no `[[cell]]`"))?;
        let mut parsed = Vec::new();
        for (index, cell) in cells.iter().enumerate() {
            let table = cell.as_table().ok_or_else(|| MatrixRefusal::new(format!("cell {} is not a table", index + 1)))?;
            parsed.push(Matrix::cell(index + 1, table)?);
        }
        Ok(Matrix { cells: parsed })
    }

    /// One cell from its table.
    fn cell(number: usize, table: &toml::Table) -> Result<Cell, MatrixRefusal> {
        for (key, value) in table {
            if value.is_integer() || value.is_float() {
                return Err(MatrixRefusal::new(format!("cell {number}: `{key}` is a number; a matrix writes no number, and a tolerance is the `ToleranceContract` a cell names by its constant")));
            }
            if !Matrix::KEYS.contains(&key.as_str()) {
                return Err(MatrixRefusal::new(format!("cell {number}: `{key}` is no key of a cell; the keys are {}", Matrix::KEYS.join(", "))));
            }
        }
        let condition = Matrix::text(number, table, "condition")?.ok_or_else(|| MatrixRefusal::new(format!("cell {number} has no `condition`")))?;
        let analysis = Matrix::text(number, table, "analysis")?.ok_or_else(|| MatrixRefusal::new(format!("cell {number} has no `analysis`")))?;
        if !Matrix::ANALYSES.contains(&analysis.as_str()) {
            return Err(MatrixRefusal::new(format!("cell {number}: `{analysis}` is no analysis; the analyses are {}", Matrix::ANALYSES.join(", "))));
        }
        let body = Matrix::body(number, table)?;
        Ok(Cell { condition, analysis, body })
    }

    /// The windows under `compared`: an array of pairs of SPICE values, each pair a window `[from, to]` with `from < to`;
    /// none when the key is absent; a refusal naming the cell otherwise.
    fn windows(number: usize, table: &toml::Table) -> Result<Vec<TimeWindow>, MatrixRefusal> {
        let Some(value) = table.get("compared") else { return Ok(Vec::new()) };
        let refusal = |why: &str| MatrixRefusal::new(format!("cell {number}: `compared` {why}; write pairs of SPICE values, `[[\"0\", \"2.4n\"], [\"3.1n\", \"3.9n\"]]`"));
        let pairs = value.as_array().ok_or_else(|| refusal("is not an array"))?;
        let mut windows = Vec::new();
        for pair in pairs {
            let ends = pair.as_array().filter(|ends| ends.len() == 2).ok_or_else(|| refusal("holds an entry that is not a pair"))?;
            let mut times = Vec::new();
            for end in ends {
                let text = end.as_str().ok_or_else(|| refusal("holds an end that is not a string"))?;
                times.push(AnalysisCard::number(text).map_err(|error| refusal(error.as_str()))?);
            }
            if times[0] >= times[1] {
                return Err(refusal("holds a window whose start is not before its end"));
            }
            windows.push(TimeWindow { from: times[0], to: times[1] });
        }
        if windows.is_empty() {
            return Err(refusal("is empty"));
        }
        Ok(windows)
    }

    /// The string under `key`, none when the key is absent, a refusal when it is not a string.
    fn text(number: usize, table: &toml::Table, key: &str) -> Result<Option<String>, MatrixRefusal> {
        match table.get(key) {
            None => Ok(None),
            Some(toml::Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(MatrixRefusal::new(format!("cell {number}: `{key}` is not a string"))),
        }
    }

    /// The twin, the reason, or neither.
    fn body(number: usize, table: &toml::Table) -> Result<CellBody, MatrixRefusal> {
        let case = Matrix::text(number, table, "case")?;
        let reason = Matrix::text(number, table, "reason")?;
        match (case, reason) {
            (Some(_), Some(_)) => Err(MatrixRefusal::new(format!("cell {number} has a twin and a reason: it is one or the other"))),
            (None, Some(reason)) => Ok(CellBody::Refused { reason }),
            (None, None) => Ok(CellBody::Empty),
            (Some(case), None) => {
                let contract = Matrix::text(number, table, "contract")?.ok_or_else(|| MatrixRefusal::new(format!("cell {number}: the twin `{case}` names no `contract`")))?;
                let quantities = table.get("quantities").and_then(toml::Value::as_array).ok_or_else(|| MatrixRefusal::new(format!("cell {number}: the twin `{case}` lists no `quantities`")))?;
                let quantities: Result<Vec<String>, MatrixRefusal> = quantities.iter().map(|quantity| quantity.as_str().map(str::to_string).ok_or_else(|| MatrixRefusal::new(format!("cell {number}: a quantity is not a string")))).collect();
                let contract = ContractName::resolve(&contract).map_err(|refusal| MatrixRefusal::new(format!("cell {number}: {refusal}")))?;
                Ok(CellBody::Twin { case, quantities: quantities?, contract, input: Matrix::text(number, table, "input")?, compared: Matrix::windows(number, table)? })
            }
        }
    }

    /// The cells, in the order the file writes them.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The cells that break matrix completeness (a cell is a twin or a reason), one sentence each: a cell with no twin and no reason, and a cell
    /// whose twin is missing a file of `directory`.
    pub fn incomplete(&self, directory: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for cell in &self.cells {
            match &cell.body {
                CellBody::Empty => found.push(format!("{} has no twin and no recorded reason", cell.label())),
                CellBody::Refused { reason } if reason.trim().is_empty() => found.push(format!("{} has an empty reason", cell.label())),
                CellBody::Refused { .. } => {}
                CellBody::Twin { case, .. } => {
                    for extension in ["cir", "msl"] {
                        if !directory.join(format!("{case}.{extension}")).is_file() {
                            found.push(format!("{} names the twin `{case}`, which has no `{case}.{extension}` in {}", cell.label(), directory.display()));
                        }
                    }
                }
            }
        }
        found
    }
}
