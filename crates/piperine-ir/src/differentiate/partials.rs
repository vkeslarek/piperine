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
    /// Where, among the statements, stand those of the body's observation (`Body::observation`), which run at an accepted
    /// solution alone: what the block's own functions leave out.
    pub observation: std::ops::Range<usize>,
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

    /// The most tangents of the sums of a block that is written in scalars: the sum of the contributions of a branch has
    /// one for each read it moves with, and the printed code carries all of them from one of its functions to the next,
    /// so it grows with their square. A device of few reads per branch has tens (BSIM4: 77, BSIM3 SOI: 134); two coupled
    /// lines have 3742 and four 38644, whose code takes longer to compile than is allowed. Such a block keeps the dual
    /// numbers, which carry the reads by groups.
    pub const MOST_SUM_TANGENTS: usize = 1000;

    /// What [`BodyPartials::Refused`](super::BodyPartials::Refused) says of a block over
    /// [`Differentiation::MOST_SUM_TANGENTS`].
    pub const TOO_MANY_SUM_TANGENTS: &'static str = "a block of more tangents of its contributions than are written in scalars";

    /// The most pairs of a local of a called function and a lane it moves with in a block whose functions are all written
    /// out. A written function costs its statements once for each lane and each pattern of its arguments: Mos2 has 5 640
    /// pairs, BSIM4 1 667, HiSIM2 261 289 (81 functions written 1307 times, 13.7 MB of Rust).
    pub const MOST_WRITTEN_PAIRS: usize = 40_000;

    /// In a block of more than [`Differentiation::MOST_WRITTEN_PAIRS`], the most lanes of a call whose function is still
    /// written: a wider call evaluates the function once with a dual number as wide as its lanes.
    pub const WIDEST_WRITTEN_CALL: usize = 4;

    /// Writes `statements`, over the locals `locals`, again with the tangents of `roots` by each column of `columns`. A
    /// root is an expression the statements hold, or one read after them.
    pub fn with_partials(builder: &mut IrBuilder, locals: Vec<Local>, statements: &[StatementId], observation: &[StatementId], roots: &[ExpressionId], columns: &[ReadColumn]) -> Result<PartialCode, NotDifferentiable> {
        let all: Vec<StatementId> = statements.iter().chain(observation).copied().collect();
        let mut analysis = LaneAnalysis::of(builder, locals.len(), &all, roots, columns);
        let sums = analysis.sum_tangents(builder, &all);
        if let Some(refused) = analysis.refused {
            return Err(refused);
        }
        if sums > Self::MOST_SUM_TANGENTS {
            return Err(NotDifferentiable { form: Self::TOO_MANY_SUM_TANGENTS, origin: Self::no_origin(), pass: None });
        }
        if analysis.function_pairs() > Self::MOST_WRITTEN_PAIRS {
            analysis.widest_written_call = Self::WIDEST_WRITTEN_CALL;
        }
        let asked: BTreeSet<ExpressionId> = roots.iter().copied().collect();
        PartialWriter::of_body(builder, analysis, locals, asked).write_block(statements, observation, roots)
    }
}
