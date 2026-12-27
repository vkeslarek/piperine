//! The written partials of a function (derivatives design 6): [`Differentiation::with_partials`] writes, beside the statements
//! of a block, the tangent of each value by each column the value depends on, in the rules of the dual numbers
//! ([`super::dual_rules::DualRules`]), and gives for each root and column the expression of the root's tangent there.
//!
//! A column is one differentiable read of the body ([`ReadColumn`]). The block is walked once per column; every walk shares
//! the value statements and passes over the tangent statements of the walks before it. A value that does not depend on a
//! column gets no tangent statement for it, and a root that does not has no entry.

use std::collections::{BTreeMap, BTreeSet};

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{HistorySiteId, Local};

use super::need::TangentNeed;
use super::shape::Tangent;
use super::block::Written;
use super::statements::TangentFrame;
use super::{Differentiation, NotDifferentiable, Variable};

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

/// A block with its partials written.
#[derive(Debug, Clone, PartialEq)]
pub struct PartialCode {
    /// The statements, the tangent statements beside those they are the tangent of.
    pub statements: Vec<StatementId>,
    /// The locals the code reads: those given, then the tangent locals and the temporaries.
    pub locals: Vec<Local>,
    /// The tangent of each root by each column, absent where it is 0 by structure. The expression is read where the root
    /// is: in the statement that holds it, or after the statements for a root no statement holds.
    pub partials: BTreeMap<(ExpressionId, ReadColumn), ExpressionId>,
    /// How many tangent statements were written.
    pub tangent_statements: usize,
}

/// What a walk of one column keeps of the roots: those to differentiate, and the tangent found for each.
#[derive(Debug, Clone, Default)]
pub(crate) struct RootTangents {
    /// The roots asked for.
    pub(crate) roots: BTreeSet<ExpressionId>,
    /// The tangent of each root met, 0 included as `None`.
    pub(crate) found: BTreeMap<ExpressionId, Option<ExpressionId>>,
    /// The tangent statements of the walks before this one, which it passes over.
    pub(crate) passed_over: BTreeSet<StatementId>,
}

impl Differentiation<'_> {
    /// The form named when a written partial meets a call of a function, which the next step writes.
    pub const CALL_IN_A_PARTIAL: &'static str = "a call of a function that moves with a written partial";

    /// The form named for a method that has no slope rule: a broken invariant of the rules, never a source they refuse.
    pub const METHOD_WITHOUT_A_SLOPE: &'static str = "a method with no slope rule";

    /// Writes the tangents of `roots`, expressions the statements `statements` over the locals `locals` hold (or read after
    /// them), by each column of `columns`.
    pub fn with_partials(builder: &mut IrBuilder, locals: Vec<Local>, statements: &[StatementId], roots: &[ExpressionId], columns: &[ReadColumn]) -> Result<PartialCode, NotDifferentiable> {
        let mut code = PartialCode { statements: statements.to_vec(), locals, partials: BTreeMap::new(), tangent_statements: 0 };
        let mut passed_over = BTreeSet::new();
        for column in columns {
            let mut frame = TangentFrame::of_body(builder, std::mem::take(&mut code.locals), &code.statements, None, TangentNeed::default(), Written::default(), BTreeMap::new());
            // every statement of the block is differentiated: what nothing reads is left out where the block is printed
            frame.unread = 1;
            frame.roots = RootTangents { roots: roots.iter().copied().collect(), found: BTreeMap::new(), passed_over: std::mem::take(&mut passed_over) };
            let mut differentiation = Differentiation { builder: &mut *builder, variable: Variable::Read(*column), frame: Some(frame), unwritable: None, signals: Default::default(), width: crate::model::ValueType::F64 };
            let walked = differentiation.walk_partials(&code.statements, roots);
            differentiation.written(walked)?;
            let Some(frame) = differentiation.frame.take() else { continue };
            let TangentFrame { locals, written, roots: found, tangent_statements, tangent_slots, .. } = frame;
            code.locals = locals;
            code.statements = written;
            code.tangent_statements += tangent_statements;
            passed_over = found.passed_over;
            passed_over.extend(tangent_slots);
            code.partials.extend(found.found.into_iter().filter_map(|(root, tangent)| Some(((root, *column), tangent?))));
        }
        Ok(code)
    }

    /// Walks `statements` against the column, then each root no statement holds.
    fn walk_partials(&mut self, statements: &[StatementId], roots: &[ExpressionId]) -> Result<(), NotDifferentiable> {
        for statement in statements {
            self.statement_in_place(*statement)?;
        }
        for root in roots {
            self.root_tangent(*root)?;
        }
        Ok(())
    }

    /// Writes what the tangent of the root `root` reads and notes it, unless the walk has met the root.
    pub(super) fn root_tangent(&mut self, root: ExpressionId) -> Result<(), NotDifferentiable> {
        if self.code()?.roots.found.contains_key(&root) {
            return Ok(());
        }
        let flat = self.flat(root, true)?;
        let tangent = match if flat.moves { self.tangent(root)? } else { Tangent::Zero } {
            Tangent::Zero => None,
            Tangent::Of(tangent) => Some(tangent),
        };
        self.code()?.roots.found.insert(root, tangent);
        Ok(())
    }
}
