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
    /// The `ddt` sites the code reads as 0, noise responses all: where it is not empty, the code is that of the terms in an
    /// analysis that injects no noise, and holds neither the observation nor the observables (derivatives design 6.10).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quiet: Vec<crate::model::HistorySiteId>,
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

    /// The most tangent statements of a block that is written in scalars. The code of a block grows with them, one for
    /// each value and read it moves with, and so does the time `rustc` takes: of the standard models BSIM4 has 4 480 in
    /// its terms, BSIM4SOI 32 548, HiSIM_HV1 47 329 and HiSIM_HV2 103 986 with self heating, which compile in under a
    /// minute; a block of 183 639 took 58 s of `rustc` and 2.7 GB.
    pub const MOST_TANGENT_STATEMENTS: usize = 200_000;

    /// The most tangent statements of a block with noise responses that is written whole. A larger one is written without
    /// them: HiSIM2 is over it, mostly by its noise responses.
    pub const MOST_STATEMENTS_WITH_NOISE_RESPONSES: usize = 80_000;

    /// What [`BodyPartials::Refused`](super::BodyPartials::Refused) says of a block over
    /// [`Differentiation::MOST_TANGENT_STATEMENTS`].
    pub const TOO_MANY_TANGENTS: &'static str = "a block of more tangents than are written in scalars";

    /// Writes `statements`, over the locals `locals`, again with the tangents of `roots` by each column of `columns`. A
    /// root is an expression the statements hold, or one read after them.
    pub fn with_partials(builder: &mut IrBuilder, locals: Vec<Local>, statements: &[StatementId], observation: &[StatementId], roots: &[ExpressionId], columns: &[ReadColumn]) -> Result<PartialCode, NotDifferentiable> {
        Self::with_values_only(builder, locals, statements, observation, roots, columns, &BTreeSet::new())
    }

    /// [`Differentiation::with_partials`], no tangent following the assignments `values_only`, whose locals no root reads.
    pub(super) fn with_values_only(builder: &mut IrBuilder, locals: Vec<Local>, statements: &[StatementId], observation: &[StatementId], roots: &[ExpressionId], columns: &[ReadColumn], values_only: &BTreeSet<StatementId>) -> Result<PartialCode, NotDifferentiable> {
        let all: Vec<StatementId> = statements.iter().chain(observation).copied().collect();
        let mut analysis = LaneAnalysis::of(builder, locals.len(), &all, roots, columns);
        let sums = analysis.sum_tangents(builder, &all);
        if let Some(refused) = analysis.refused {
            return Err(refused);
        }
        if sums > Self::MOST_SUM_TANGENTS {
            return Err(NotDifferentiable { form: Self::TOO_MANY_SUM_TANGENTS, origin: Self::no_origin(), pass: None });
        }
        let asked: BTreeSet<ExpressionId> = roots.iter().copied().collect();
        let mut writer = PartialWriter::of_body(builder, analysis, locals, asked);
        writer.values_only = values_only.clone();
        let code = writer.write_block(statements, observation, roots)?;
        if code.tangent_statements > Self::MOST_TANGENT_STATEMENTS {
            return Err(NotDifferentiable { form: Self::TOO_MANY_TANGENTS, origin: Self::no_origin(), pass: None });
        }
        Ok(code)
    }
}
