//! [`TermStructure`]: which of the partials of the `terms` of a body its structure has, read from the table of the block's
//! partials (`Body::partials`, derivatives design 6.6). A partial it does not have is 0 at every iterate, so it is not
//! declared and no solver stamps it.

use piperine_ir::{Body, BodyPartials, ExpressionId, IrContribution, PartialCode, ReadColumn};

use super::{PlanSource, PlanTerm};
use piperine_ir::{BranchKind, HistorySiteId, Operator, QuantityRole, Terminal};

/// The structure of the terms of one body whose partials are written.
pub(super) struct TermStructure<'a> {
    body: Body<'a>,
    code: &'a PartialCode,
    /// The contributions of the body's `analog` block, walked once for every question asked of them.
    contributions: Vec<IrContribution<'a>>,
}

impl<'a> TermStructure<'a> {
    /// The structure of `body`; `None` where its partials are not written, or where a history site over its own locals
    /// keeps the body on the dual numbers: every partial of what its terms read is declared.
    pub(super) fn of(body: Body<'a>) -> Option<TermStructure<'a>> {
        let Some(BodyPartials::Written { terms: code, .. }) = body.partials() else { return None };
        // code that reads noise responses as 0 is not the structure of the block: a noise analysis reads more
        if !code.quiet.is_empty() || body.history_sites().iter().any(|(_, site)| !site.locals.is_empty()) {
            return None;
        }
        Some(TermStructure { body, code, contributions: body.contributions() })
    }

    /// Whether the term `term` can move with `source`.
    pub(super) fn moves(&self, term: PlanTerm, source: PlanSource) -> bool {
        let Some(column) = Self::column(source) else { return true };
        match term {
            PlanTerm::Flow(b) => self.moves_through_a_sum(b, Some(QuantityRole::Flow), Operator::Direct, column),
            PlanTerm::Charge(b) => self.moves_through_a_sum(b, None, Operator::Ddt, column),
            PlanTerm::Current(b) => column == ReadColumn::Flow(b),
            PlanTerm::HistoryOutput(site) => column == ReadColumn::History(site),
            PlanTerm::History(site) => self.history_input(site, column),
            PlanTerm::Signal(_) => true,
            PlanTerm::Eq(b) => {
                let Some(branch) = self.body.branches().get(b as usize) else { return true };
                let end = |end: Terminal| matches!((end, column), (Terminal::Node(n), ReadColumn::Node(held)) if n == held);
                let switch_flow = branch.kind == BranchKind::Switch && column == ReadColumn::Flow(b);
                end(branch.plus) || end(branch.minus) || switch_flow || self.moves_through_a_sum(b, None, Operator::Direct, column)
            }
        }
    }

    /// Whether a contribution of `operator` to branch `b`, of `quantity` where one is asked, moves with `column`.
    fn moves_through_a_sum(&self, b: u32, quantity: Option<QuantityRole>, operator: Operator, column: ReadColumn) -> bool {
        // a potential branch has one sum, whichever quantity its contributions name
        let quantity = quantity.filter(|_| self.body.branches().get(b as usize).is_some_and(|branch| branch.kind != BranchKind::Potential));
        self.contributions
            .iter()
            .filter(|contribution| contribution.branch == b && quantity.is_none_or(|asked| contribution.quantity == asked))
            .any(|contribution| contribution.addends.iter().any(|addend| addend.operator == operator && self.moving(addend.value, column)))
    }

    /// Whether the input of history site `site` moves with `column`.
    fn history_input(&self, site: HistorySiteId, column: ReadColumn) -> bool {
        let input = self.body.history_sites().get(site).and_then(|data| data.arguments().next());
        input.is_none_or(|(_, argument)| self.moving(argument, column))
    }

    /// Whether the root `value` of the block has a tangent by `column`.
    fn moving(&self, value: ExpressionId, column: ReadColumn) -> bool {
        self.code.partials.get(&value).is_some_and(|partials| partials.iter().any(|(held, _)| *held == column))
    }

    /// The column of the read `source`; `None` for a read the table has no column of.
    fn column(source: PlanSource) -> Option<ReadColumn> {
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
