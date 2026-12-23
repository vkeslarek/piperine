//! The walker of a matrix: for each cell that has a twin it runs the `.cir` in ngspice and the compiled `.msl`, each
//! with the analysis the `.cir`'s card states, and compares every quantity under the cell's contract. The analyses are
//! the eight of design §6.1 (`op`, `dc`, `ac`, `tran`, `noise`, `tf`, `pz`, `sens`) and the harmonics of a transient (`distortion`).

use std::path::{Path, PathBuf};

use crate::bench::Bench;
use crate::ngspice::{Ngspice, NgspiceReference};
use crate::spice::deck::{AnalysisKind, Deck};
use crate::spice::matrix::{Cell, CellBody, Matrix};
use crate::spice::oracle::SpiceOracle;
use crate::spice::run::{CellRun, DistortionComparison, NoiseComparison, OperatingPointComparison, RootsComparison, SensitivityComparison, SmallSignalComparison, SweepComparison, TransferComparison, TransientComparison};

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
        self.walk_without(&[])
    }

    /// Runs the twins of every cell but those whose case is one of `split`: the heavy cells that tests of their own walk with
    /// [`walk_case`](Self::walk_case). A name of `split` that no cell has is refused, so a renamed case is not walked twice.
    pub fn walk_without(&self, split: &[&str]) -> Result<Vec<WalkedCell>, String> {
        SpiceOracle::gate(&self.oracle)?;
        let named = |cell: &Cell, name: &str| matches!(&cell.body, CellBody::Twin { case, .. } if case == name);
        if let Some(unknown) = split.iter().find(|name| !self.matrix.cells().iter().any(|cell| named(cell, name))) {
            return Err(format!("no cell of the matrix has the case `{unknown}`"));
        }
        let kept = |cell: &&Cell| matches!(cell.body, CellBody::Twin { .. }) && !split.iter().any(|name| named(cell, name));
        self.matrix.cells().iter().filter(kept).map(|cell| self.twin(cell)).collect()
    }

    /// Runs the twins of the cells whose case is `case` only, the others untouched: a test that holds one cell of a large
    /// matrix, so its memory is that cell's alone.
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

    /// The cases of the matrix's twins, each once, in the order of its cells.
    pub fn cases(&self) -> Vec<&str> {
        let mut cases: Vec<&str> = Vec::new();
        for cell in self.matrix.cells() {
            if let CellBody::Twin { case, .. } = &cell.body
                && !cases.contains(&case.as_str())
            {
                cases.push(case);
            }
        }
        cases
    }

    /// The name a cell's run is reported under: the model's directory and the case.
    fn label(&self, case: &str) -> String {
        format!("{}-{case}", self.directory.file_name().and_then(|name| name.to_str()).unwrap_or("model"))
    }

    /// The comparisons of one cell.
    fn twin(&self, cell: &Cell) -> Result<WalkedCell, String> {
        let CellBody::Twin { case, quantities, contract, input } = &cell.body else { return Err(format!("{} has no twin", cell.label())) };
        let label = self.label(case);
        let kind = AnalysisKind::named(&cell.analysis).ok_or_else(|| format!("{} is of analysis `{}`, which the walker does not run", cell.label(), cell.analysis))?;
        let deck = Deck::read(&self.directory.join(format!("{case}.cir")))?;
        let stated = if kind == AnalysisKind::Distortion { AnalysisKind::Transient } else { kind };
        if deck.card().kind() != stated {
            return Err(format!("{} names the analysis `{}` and `{case}.cir` states `.{}`", cell.label(), cell.analysis, deck.card().kind().command()));
        }
        let reference = self.reference(kind, &label, &deck, quantities)?;
        let bench = Bench::load_file(&label, self.directory.join(format!("{case}.msl")));
        let mut run = CellRun { label, bench, reference, card: deck.card().clone(), quantities: quantities.clone(), contract: contract.contract(), input: input.clone(), temperature: deck.temperature()?, tolerances: deck.tolerances()? };
        let comparisons = MatrixWalker::compare(kind, &deck, &mut run)?;
        Ok(WalkedCell { condition: cell.condition.clone(), analysis: cell.analysis.clone(), comparisons })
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
