//! The functions of the history sites only the host reads (`OutputSites`).

use super::BodyPlanBuilder;
use crate::plan::{BodyPlan, FunctionPlan, PlanMode, PlanPins, PlanTarget, PlanTerm, ReadSet};
use piperine_ir::HistoryRole;

impl BodyPlanBuilder<'_> {
    /// `<site>.output` per site only the host reads: the site's input, with its partials, and a delay's time.
    pub(super) fn output_functions(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        let body = self.body;
        for (id, site) in body.history_sites().iter().filter(|(id, _)| pins.outputs.is_host_only(*id)) {
            let (mode, term) = (PlanMode::Output(id), PlanTerm::History(id));
            let mut all = BodyPlan::term_set(body, term, ReadSet::target);
            let flowing = BodyPlan::term_set(body, term, ReadSet::partials);
            let mut writes = vec![(PlanTarget::Term(term), Some(&flowing))];
            if site.argument(HistoryRole::Time).is_some() {
                all.union(&BodyPlan::delay_time_set(body, id));
                writes.push((PlanTarget::HistoryArgument(id, HistoryRole::Time), None));
            }
            let mut plan = BodyPlan::function(mode, &self.prepared.read_by(mode, all), writes);
            self.gradient.declare(&mut plan);
            BodyPlan::declare(&mut self.shape, pins, terms, body, &BodyPlan::output_name(id), &BodyPlan::origin_text(&site.origin), &plan);
            functions.push(plan);
        }
    }
}
