//! The functions of the history sites only the host reads (`OutputSites`).

use super::BodyPlanBuilder;
use crate::plan::{BodyPlan, FunctionPlan, PlanMode, PlanPins, PlanTarget, PlanTerm, ReadSet};

impl BodyPlanBuilder<'_> {
    /// `<site>.output` per site only the host reads: the site's input, with its partials, and a delay's time.
    pub(super) fn output_functions(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        let body = self.body;
        for term in terms.iter().copied().filter(|term| pins.is_output(*term)) {
            let mode = PlanMode::Output(term);
            let mut all = BodyPlan::term_set(body, term, ReadSet::target);
            let flowing = BodyPlan::term_set(body, term, ReadSet::partials);
            let mut writes = vec![(PlanTarget::Term(term), Some(&flowing))];
            if let PlanTerm::DelayHistory(k) = term {
                all.union(&BodyPlan::delay_time_set(body, k));
                writes.push((PlanTarget::DelayTime(k), None));
            }
            let mut plan = BodyPlan::function(mode, &self.prepared.read_by(mode, all), writes);
            self.gradient.declare(&mut plan);
            let origin = self.site_origin(term);
            BodyPlan::declare(&mut self.shape, pins, terms, body, &term.output_name(), &origin, &plan);
            functions.push(plan);
        }
    }

    /// The `file:line:col` text of the site whose history term `term` is.
    fn site_origin(&self, term: PlanTerm) -> String {
        let body = self.body;
        let origin = match term {
            PlanTerm::DerivativeState(k) => body.derivatives().get(k as usize).map(|site| &site.origin),
            PlanTerm::DelayHistory(k) => body.delays().get(k as usize).map(|site| &site.origin),
            PlanTerm::ConvolutionHistory(k) => body.convolutions().get(k as usize).map(|site| &site.origin),
            PlanTerm::LastAcceptedHistory(k) => body.last_accepted().get(k as usize).map(|site| &site.origin),
            _ => None,
        };
        BodyPlan::origin_text(origin.unwrap_or(body.origin()))
    }
}
