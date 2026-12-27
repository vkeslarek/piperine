//! The written partials of a block (derivatives design 6): [`Differentiation::with_partials`] writes the block again with,
//! beside each statement, the tangent of what it gives by each column it depends on, in the rules of the dual numbers
//! ([`super::dual_rules::DualRules`]), and says for each root and column what the root's tangent is.
//!
//! A column is one differentiable read of the body ([`ReadColumn`]). The work has two halves. [`LaneAnalysis`] finds what
//! every local, part and result depends on, writing nothing; `PartialWriter` then writes the code in one pass: each value
//! statement once, followed by the tangent statements of its target. The block given is not changed.

use std::collections::{BTreeMap, BTreeSet};

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{HistorySiteId, Local};

use super::lane_analysis::LaneAnalysis;
use super::partial_writer::PartialWriter;
use super::{Differentiation, NotDifferentiable};

/// One differentiable read of a body: a column of its partials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum ReadColumn {
    /// The potential of the pin of node `n` of the body.
    Node(u32),
    /// The flow of branch `n` of the body, the unknown of its potential contributions.
    Flow(u32),
    /// The output of a history site.
    History(HistorySiteId),
    /// The result of the limiting site of this index.
    Limit(u32),
    /// The AC stimulus site of this index.
    Stimulus(u32),
    /// The input of the noise source of this index.
    Noise(u32),
}

impl std::fmt::Display for ReadColumn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadColumn::Node(index) => write!(f, "node {index}"),
            ReadColumn::Flow(index) => write!(f, "flow b{index}"),
            ReadColumn::History(site) => write!(f, "history {site}"),
            ReadColumn::Limit(index) => write!(f, "limit L{index}"),
            ReadColumn::Stimulus(index) => write!(f, "stim S{index}"),
            ReadColumn::Noise(index) => write!(f, "noise{index}"),
        }
    }
}

/// A block with its partials written.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PartialCode {
    /// The statements written: those of the block given, each tangent statement after the statement it is the tangent of.
    pub statements: Vec<StatementId>,
    /// The locals the code reads: those given, then the tangent locals and the temporaries.
    pub locals: Vec<Local>,
    /// The expression of the code written that holds the value of each root.
    pub roots: BTreeMap<ExpressionId, ExpressionId>,
    /// The tangent of each root given by each column it depends on, absent where it is 0 by structure. It is read where the
    /// root's value is: in the statement that holds it, or after the statements for a root no statement holds.
    pub partials: BTreeMap<ExpressionId, Vec<(ReadColumn, ExpressionId)>>,
    /// How many tangent statements were written.
    pub tangent_statements: usize,
}

impl PartialCode {
    /// The expression of the tangent of the root `root` of the block given by `column`, `None` where it is 0.
    pub fn partial(&self, root: ExpressionId, column: ReadColumn) -> Option<ExpressionId> {
        self.partials.get(&root)?.iter().find(|(held, _)| *held == column).map(|(_, tangent)| *tangent)
    }
}

impl Differentiation<'_> {
    /// The form named when a written partial meets a function value that moves: a call chosen at run time, or a function
    /// given to a function.
    pub const FUNCTION_VALUE_IN_A_PARTIAL: &'static str = "a call through a function value with a written partial";

    /// The form named for a method that has no slope rule: a broken invariant of the rules, never a source they refuse.
    pub const METHOD_WITHOUT_A_SLOPE: &'static str = "a method with no slope rule";

    /// The form named when the writer meets a call the analysis did not: a broken invariant of the two halves.
    pub const CALL_NOT_ANALYSED: &'static str = "a call the analysis of the written partials did not meet";

    /// Writes `statements`, over the locals `locals`, again with the tangents of `roots` by each column of `columns`. A
    /// root is an expression the statements hold, or one read after them.
    pub fn with_partials(builder: &mut IrBuilder, locals: Vec<Local>, statements: &[StatementId], roots: &[ExpressionId], columns: &[ReadColumn]) -> Result<PartialCode, NotDifferentiable> {
        let analysis = LaneAnalysis::of(builder, locals.len(), statements, roots, columns);
        if let Some(refused) = analysis.refused {
            return Err(refused);
        }
        let asked: BTreeSet<ExpressionId> = roots.iter().copied().collect();
        PartialWriter::of_body(builder, analysis, locals, asked).write_block(statements, roots)
    }
}
