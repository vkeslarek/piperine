//! [`WrittenBlock`]: the block of a body with its partials written out (`Body::partials`, derivatives design 6.5) as the
//! printer reads it: its statements and locals in place of the body's, and the tangent of each value a term is made of.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Body, BodyPartials, ExpressionId, Ir, PartialCode, ReadColumn, Statement, StatementId};
use piperine_plan::PlanSource;

use crate::print::Text;
use crate::print::contribution::{ContributionSums, StatementTree};

/// The written block of one body.
#[derive(Debug)]
pub(crate) struct WrittenBlock<'a> {
    /// The table of the body.
    pub(crate) code: &'a PartialCode,
    /// The tangents of each value of the written code that a term reads.
    tangents: BTreeMap<ExpressionId, &'a [(ReadColumn, ExpressionId)]>,
    /// The columns each sum of the contributions has a tangent by.
    sums: BTreeMap<String, BTreeSet<ReadColumn>>,
}

impl<'a> WrittenBlock<'a> {
    /// The written block of `body`, whose contributions sum as `sums` says; `None` where the body keeps no table, refused
    /// a form, keeps code that reads noise responses as 0, or has a history site over its own locals, whose input the
    /// table does not hold.
    pub(crate) fn of(body: Body<'a>, sums: &ContributionSums) -> Option<WrittenBlock<'a>> {
        Self::reading(body, Self::terms_code(body)?, sums, false)
    }

    /// The written code of the readouts of `body`, as [`WrittenBlock::of`] is that of its terms.
    pub(crate) fn of_explicit_node_values(body: Body<'a>, sums: &ContributionSums) -> Option<WrittenBlock<'a>> {
        let Some(BodyPartials::Written { explicit_node_values, .. }) = body.partials() else { return None };
        Self::reading(body, explicit_node_values.as_ref()?, sums, false)
    }

    /// The written code of the terms of `body` in an analysis that injects no noise, its noise responses read as 0
    /// (`PartialCode::quiet`); `None` where the body keeps none.
    pub(crate) fn quiet_of(body: Body<'a>, sums: &ContributionSums) -> Option<WrittenBlock<'a>> {
        Self::reading(body, Self::terms_code(body)?, sums, true)
    }

    /// The code of the terms `body` keeps.
    fn terms_code(body: Body<'a>) -> Option<&'a PartialCode> {
        match body.partials() {
            Some(BodyPartials::Written { terms, .. }) => Some(terms),
            _ => None,
        }
    }

    /// The written code `code` of `body`, one that reads noise responses as 0 when `quiet`, and every read when not.
    fn reading(body: Body<'a>, code: &'a PartialCode, sums: &ContributionSums, quiet: bool) -> Option<WrittenBlock<'a>> {
        if code.quiet.is_empty() == quiet || body.history_sites().iter().any(|(_, site)| !site.locals.is_empty()) {
            return None;
        }
        let tangents: BTreeMap<ExpressionId, &[(ReadColumn, ExpressionId)]> = code.roots.iter().filter_map(|(root, written)| Some((*written, code.partials.get(root)?.as_slice()))).collect();
        let mut block = WrittenBlock { code, tangents, sums: BTreeMap::new() };
        block.sum_columns(body.ir(), sums);
        Some(block)
    }

    /// Notes the columns of the sum each contribution of the written statements adds to.
    fn sum_columns(&mut self, ir: &'a Ir, sums: &ContributionSums) {
        let mut found: BTreeMap<String, BTreeSet<ReadColumn>> = BTreeMap::new();
        for statement in &self.code.statements {
            StatementTree::holds(ir, *statement, |id| {
                if let Statement::Contribute { branch, quantity, addends } = ir.statement(id) {
                    for addend in addends {
                        let columns = found.entry(sums.sum(*branch, *quantity, addend.operator)).or_default();
                        columns.extend(self.tangents_of(addend.value).iter().map(|(column, _)| *column));
                    }
                }
                false
            });
        }
        self.sums = found;
    }

    /// The statements of the block itself: all but those of the body's observation.
    pub(crate) fn block(&self) -> Vec<StatementId> {
        self.code.statements.iter().enumerate().filter(|(at, _)| !self.code.observation.contains(at)).map(|(_, id)| *id).collect()
    }

    /// The statements the functions of an accepted solution run: the block's and the observation's.
    pub(crate) fn observed(&self) -> Vec<StatementId> {
        self.code.statements.clone()
    }

    /// The expression of the code written that holds the value of `source`: `source` itself where the table holds no root
    /// of it, its locals standing where they did.
    pub(crate) fn value(&self, source: ExpressionId) -> ExpressionId {
        self.code.roots.get(&source).copied().unwrap_or(source)
    }

    /// Whether the value `written` is a root of the table, one whose tangents it holds.
    pub(crate) fn holds_root(&self, written: ExpressionId) -> bool {
        self.code.roots.values().any(|held| *held == written)
    }

    /// The tangents of the value `written`, each with its column.
    pub(crate) fn tangents_of(&self, written: ExpressionId) -> &'a [(ReadColumn, ExpressionId)] {
        self.tangents.get(&written).copied().unwrap_or(&[])
    }

    /// The tangent of the value `written` by `column`, `None` where it is 0.
    pub(crate) fn tangent(&self, written: ExpressionId, column: ReadColumn) -> Option<ExpressionId> {
        self.tangents_of(written).iter().find(|(held, _)| *held == column).map(|(_, tangent)| *tangent)
    }

    /// Whether the sum `sum` has a tangent by `column`.
    pub(crate) fn has_sum(&self, sum: &str, column: ReadColumn) -> bool {
        self.sums.get(sum).is_some_and(|columns| columns.contains(&column))
    }

    /// The columns of the sum `sum`.
    pub(crate) fn columns_of_sum<'s>(&'s self, sum: &str) -> impl Iterator<Item = ReadColumn> + 's {
        self.sums.get(sum).into_iter().flatten().copied()
    }

    /// The variable of the tangent by `column` of the variable `name`: `b0_flow_dn1_`.
    pub(crate) fn variable(name: &str, column: ReadColumn) -> String {
        let tag = match column {
            ReadColumn::Node(n) => format!("n{n}"),
            ReadColumn::Flow(b) => format!("f{b}"),
            ReadColumn::History(site) => format!("h{site}"),
            ReadColumn::Limit(k) => format!("l{k}"),
            ReadColumn::Stimulus(k) => format!("s{k}"),
            ReadColumn::Noise(k) => format!("e{k}"),
        };
        Text::generated(&format!("{name}d{tag}"))
    }

    /// The column of the read `source`; `None` for a read no partial is taken against.
    pub(crate) fn column(source: PlanSource) -> Option<ReadColumn> {
        Some(match source {
            PlanSource::Node(n) => ReadColumn::Node(n),
            PlanSource::BranchFlow(b) => ReadColumn::Flow(b),
            PlanSource::History(site) => ReadColumn::History(site),
            PlanSource::LimitValue(k) => ReadColumn::Limit(k),
            PlanSource::StimulusValue(k) => ReadColumn::Stimulus(k),
            PlanSource::NoiseValue(k) => ReadColumn::Noise(k),
            _ => return None,
        })
    }
}
