//! The walker of a matrix: for each cell that has a twin it runs the `.cir` in ngspice and the compiled `.msl`, each
//! with the analysis the `.cir`'s card states, and compares every quantity under the cell's contract. The analyses are
//! the eight of design §6.1 (`op`, `dc`, `ac`, `tran`, `noise`, `tf`, `pz`, `sens`) and the harmonics of a transient (`distortion`).

use std::path::{Path, PathBuf};

use crate::contract::ToleranceContract;
use crate::ngspice::{Ngspice, NgspiceReference};
use crate::spice::deck::{AnalysisKind, Deck};
use crate::spice::matrix::{Cell, CellBody, Matrix};
use crate::spice::oracle::SpiceOracle;
use crate::spice::recorded::RecordedPoints;
use crate::spice::run::{CellRun, DistortionComparison, NoiseComparison, OperatingPointComparison, Quantity, RootsComparison, SensitivityComparison, SmallSignalComparison, SweepComparison, TransferComparison, TransientComparison};
use crate::spice::shared_twin::SharedTwin;

/// What a walk compared in one cell.
#[derive(Clone, Debug, PartialEq)]
pub struct WalkedCell {
    /// The condition of the cell.
    pub condition: String,
    /// The analysis of the cell.
    pub analysis: String,
    /// The comparisons made: one for each quantity at each point.
    pub comparisons: usize,
}

/// What a twin is run with: the fields a cell of a matrix states.
pub struct TwinRun<'a> {
    /// The analysis, as a matrix names it.
    pub analysis: &'a str,
    /// The case: the `.cir` and the `.msl` of the model's directory.
    pub case: &'a str,
    /// The quantities compared, as written.
    pub quantities: &'a [String],
    /// The contract that judges them.
    pub contract: ToleranceContract,
    /// The instance whose stimulus is the input of a pole-zero run.
    pub input: Option<String>,
}

/// The walk of the matrix of one model.
pub struct MatrixWalker {
    directory: PathBuf,
    matrix: Matrix,
    oracle: Ngspice,
}

impl MatrixWalker {
    /// The walker of the matrix `matrix.toml` of `directory` holds, against `oracle`. A matrix that is refused or
    /// incomplete is no walker: the message names each cell.
    pub fn new(directory: &Path, oracle: Ngspice) -> Result<MatrixWalker, String> {
        let matrix = Matrix::read(directory).map_err(|refusal| refusal.to_string())?;
        let incomplete = matrix.incomplete(directory);
        if !incomplete.is_empty() {
            return Err(incomplete.join("\n"));
        }
        Ok(MatrixWalker { directory: directory.to_path_buf(), matrix, oracle })
    }

    /// Runs every twin of the matrix. Fails, without a comparison, when the oracle is not the
    /// reference release or a cell asks for what the walker does not run; fails with the contract's own report when a
    /// quantity differs.
    pub fn walk(&self) -> Result<Vec<WalkedCell>, String> {
        SpiceOracle::gate(&self.oracle)?;
        self.matrix.cells().iter().filter(|cell| matches!(cell.body, CellBody::Twin { .. })).map(|cell| self.twin(cell)).collect()
    }

    /// Runs the twins of the cells whose case is `case` only, the others untouched: a part of a matrix walks the
    /// cases it is given one by one, so a case that fails does not end the others.
    pub fn walk_case(&self, case: &str) -> Result<Vec<WalkedCell>, String> {
        SpiceOracle::gate(&self.oracle)?;
        let mut walked = Vec::new();
        for cell in self.matrix.cells() {
            if matches!(&cell.body, CellBody::Twin { case: named, .. } if named == case) {
                walked.push(self.twin(cell)?);
            }
        }
        if walked.is_empty() {
            return Err(format!("no cell of the matrix has the case `{case}`"));
        }
        Ok(walked)
    }

    /// The name a cell's run is reported under: the model's directory and the case.
    fn label(&self, case: &str) -> String {
        format!("{}-{case}", self.directory.file_name().and_then(|name| name.to_str()).unwrap_or("model"))
    }

    /// The comparisons of one cell.
    fn twin(&self, cell: &Cell) -> Result<WalkedCell, String> {
        let CellBody::Twin { case, quantities, contract, input } = &cell.body else { return Err(format!("{} has no twin", cell.label())) };
        let twin = TwinRun { analysis: &cell.analysis, case, quantities, contract: contract.contract(), input: input.clone() };
        let comparisons = self.run(&twin, RecordedPoints::default())?;
        Ok(WalkedCell { condition: cell.condition.clone(), analysis: cell.analysis.clone(), comparisons })
    }

    /// Runs a twin whose cells record a deviation of ngspice: the points of `recorded` are held to their two numbers,
    /// every other to the contract, and each recorded point has to be reached. The number of comparisons made.
    pub fn walk_recorded(&self, twin: &TwinRun, recorded: RecordedPoints) -> Result<usize, String> {
        SpiceOracle::gate(&self.oracle)?;
        self.run(twin, recorded)
    }

    /// The comparisons of one twin.
    fn run(&self, twin: &TwinRun, recorded: RecordedPoints) -> Result<usize, String> {
        let label = self.label(twin.case);
        let kind = AnalysisKind::named(twin.analysis).ok_or_else(|| format!("{label} is of analysis `{}`, which the walker does not run", twin.analysis))?;
        let deck = Deck::read(&self.directory.join(format!("{}.cir", twin.case)))?;
        let stated = if kind == AnalysisKind::Distortion { AnalysisKind::Transient } else { kind };
        if deck.card().kind() != stated {
            return Err(format!("{label} names the analysis `{}` and `{}.cir` states `.{}`", twin.analysis, twin.case, deck.card().kind().command()));
        }
        let reference = self.reference(kind, &label, &deck, twin.quantities)?;
        let bench = SharedTwin::read(&self.directory, twin.case)?.load(&label, &Quantity::observed(twin.quantities));
        let mut run = CellRun { label, bench, reference, card: deck.card().clone(), quantities: twin.quantities.to_vec(), contract: twin.contract, input: twin.input.clone(), temperature: deck.temperature()?, tolerances: deck.tolerances()?, recorded };
        let comparisons = MatrixWalker::compare(kind, &deck, &mut run)?;
        if run.golden().is_some() {
            run.recorded.require_every_point()?;
        }
        Ok(comparisons)
    }

    /// The oracle's run of the deck with the control block the walker writes.
    fn reference(&self, kind: AnalysisKind, label: &str, deck: &Deck, quantities: &[String]) -> Result<NgspiceReference, String> {
        let control = CellRun::control(kind, deck, label, quantities)?;
        let scratch = tempfile::tempdir().map_err(|error| format!("{label}: no scratch directory: {error}"))?;
        let netlist = scratch.path().join("deck.cir");
        std::fs::write(&netlist, deck.ngspice_text(&control)).map_err(|error| format!("{label}: cannot write the deck: {error}"))?;
        Ok(self.oracle.run_file(label, &netlist))
    }

    /// The comparison of `kind` over `run`.
    fn compare(kind: AnalysisKind, deck: &Deck, run: &mut CellRun) -> Result<usize, String> {
        match kind {
            AnalysisKind::OperatingPoint => OperatingPointComparison { run }.compare(),
            AnalysisKind::DirectCurrentSweep => SweepComparison { run }.compare(),
            AnalysisKind::SmallSignal => SmallSignalComparison { run }.compare(),
            AnalysisKind::Transient => TransientComparison { run }.compare(),
            AnalysisKind::Noise => NoiseComparison { run }.compare(),
            AnalysisKind::TransferFunction => TransferComparison { run }.compare(),
            AnalysisKind::PoleZero => RootsComparison { run }.compare(),
            AnalysisKind::Sensitivity => SensitivityComparison { run }.compare(),
            AnalysisKind::Distortion => {
                let (fundamental, vector) = deck.fourier().ok_or_else(|| format!("{}: a distortion cell's deck holds no `.four` card", run.label))?;
                DistortionComparison { run, fundamental, vector: vector.to_string() }.compare()
            }
        }
    }
}
