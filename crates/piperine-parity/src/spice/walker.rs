//! The walker of a matrix: for each cell that has a twin it runs the `.cir` in ngspice and the `.msl` on each backend and
//! compares every quantity under the cell's contract. A cell it cannot run is refused by name, never skipped.

use std::path::{Path, PathBuf};

use piperine_solver::prelude::AnalysisContext;

use crate::backend::Backend;
use crate::bench::Bench;
use crate::contract::{Coordinate, Point};
use crate::ngspice::{Ngspice, NgspiceReference};
use crate::spice::matrix::{Cell, CellBody, Matrix};
use crate::spice::oracle::SpiceOracle;

/// What a walk compared in one cell.
#[derive(Clone, Debug, PartialEq)]
pub struct WalkedCell {
    /// The condition of the cell.
    pub condition: String,
    /// The analysis of the cell.
    pub analysis: String,
    /// The comparisons made: one for each quantity on each backend.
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

    /// Runs every twin of the matrix on each of `backends`. Fails, without a comparison, when the oracle is not the
    /// reference release or a cell asks for what the walker does not run yet; fails with the contract's own report when a
    /// quantity differs.
    pub fn walk(&self, backends: &[Backend]) -> Result<Vec<WalkedCell>, String> {
        SpiceOracle::gate(&self.oracle)?;
        let mut walked = Vec::new();
        for cell in self.matrix.cells() {
            if let CellBody::Twin { .. } = cell.body {
                walked.push(self.twin(cell, backends)?);
            }
        }
        Ok(walked)
    }

    /// The comparisons of one cell.
    fn twin(&self, cell: &Cell, backends: &[Backend]) -> Result<WalkedCell, String> {
        let CellBody::Twin { case, quantities, contract } = &cell.body else { return Err(format!("{} has no twin", cell.label())) };
        if cell.analysis != "op" {
            return Err(format!("{} is of analysis `{}`, which the walker does not run yet: only `op` is (GAPS.md L100)", cell.label(), cell.analysis));
        }
        let label = format!("{}-{case}", self.directory.file_name().and_then(|name| name.to_str()).unwrap_or("model"));
        let reference = self.oracle.run_file(&label, &self.directory.join(format!("{case}.cir")));
        let mut comparisons = 0;
        for backend in backends {
            let mut bench = Bench::load_file_on(&label, self.directory.join(format!("{case}.msl")), *backend);
            let solved = bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().map_err(|error| format!("{label}: the operating point does not solve on {}: {error}", backend.name()))?;
            for quantity in quantities {
                let node = MatrixWalker::node_of(quantity).ok_or_else(|| format!("{} compares `{quantity}`, which the walker does not read yet: only `v(<node>)` is (GAPS.md L100)", cell.label()))?;
                let actual = solved.get_node(&bench.node(node)).ok_or_else(|| format!("{label}: the solve holds no `{quantity}` on {}", backend.name()))?;
                if let NgspiceReference::Golden(golden) = &reference {
                    let at = Point::new(&label, quantity, Coordinate::OperatingPoint).with_ngspice(golden.version()).with_backend(backend.name());
                    contract.contract().assert(&at, golden.printed(quantity), actual);
                    comparisons += 1;
                }
            }
        }
        Ok(WalkedCell { condition: cell.condition.clone(), analysis: cell.analysis.clone(), comparisons })
    }

    /// The node of a quantity written `v(<node>)`.
    fn node_of(quantity: &str) -> Option<&str> {
        quantity.strip_prefix("v(")?.strip_suffix(')')
    }
}
