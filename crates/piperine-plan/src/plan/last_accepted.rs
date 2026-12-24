//! The last-accepted sites of a body (§14.15, ABI §6.1.2): per site the private continuous output pin
//! `last_accepted<k>.value`, a `FLOW` term `u` and a `LAST_ACCEPTED` term `-x`, `x` being the site's input. No function
//! of its own writes the term: the terms function writes its value (`-x`) at every solve, and the solver keeps the value
//! of the last accepted one.

use piperine_abi::raw::GROUND;
use piperine_abi::shape::specification::{ContinuousPinSpecification, Linkage, TermOperator};
use piperine_ir::Body;

use super::{BodyPlan, HistorySite, OutputSites, PlanPins, PlanShape, PlanSource, PlanTerm};

impl BodyPlan {
    /// One private output pin per last-accepted site, after the convolution output pins (ABI §6.1); `GROUND` for one of `outputs`.
    pub(crate) fn last_accepted_pins(s: &mut PlanShape, body: Body<'_>, outputs: &OutputSites) -> Vec<u32> {
        body.last_accepted()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                if outputs.holds(PlanSource::LastAccepted(k as u32)) {
                    return GROUND;
                }
                let at = Self::origin_text(&site.origin);
                s.continuous_pin(ContinuousPinSpecification::new(&format!("last_accepted{k}.value"), Linkage::private()).origin(&at))
            })
            .collect()
    }

    /// Last-accepted sites: the output term `u` and the history term `-x`, after the convolution terms.
    pub(crate) fn last_accepted_terms(s: &mut PlanShape, body: Body<'_>, pins: &PlanPins, terms: &mut Vec<PlanTerm>) {
        for (k, site) in body.last_accepted().iter().enumerate() {
            let k = k as u32;
            let pair = HistorySite {
                name: format!("last_accepted{k}"),
                origin: Self::origin_text(&site.origin),
                output: s.term_end(pins.last_accepted(k)),
                operator: TermOperator::LastAccepted,
                planned: [PlanTerm::LastAcceptedOutput(k), PlanTerm::LastAcceptedHistory(k)],
            };
            Self::history_terms(s, pins, terms, pair, |term| term);
        }
    }
}
