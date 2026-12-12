//! The last-accepted sites of a body (§14.15, ABI §6.1.2): per site the private continuous output pin
//! `last_accepted<k>.value`, a `FLOW` term `u` and a `LAST_ACCEPTED` term `-x`, `x` being the site's input. No function
//! of its own writes the term: the terms function writes its value (`-x`) at every solve, and the solver keeps the value
//! of the last accepted one.

use piperine_abi::shape::specification::{ContinuousPinSpecification, Linkage, TermEnd, TermOperator, TermSpecification};
use piperine_ir::Body;

use super::{BodyPlan, PlanPins, PlanShape, PlanTerm};

impl BodyPlan {
    /// One private output pin per last-accepted site, after the convolution output pins (ABI §6.1).
    pub(crate) fn last_accepted_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<u32> {
        body.last_accepted()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                let at = Self::origin_text(&site.origin);
                s.continuous_pin(ContinuousPinSpecification::new(&format!("last_accepted{k}.value"), Linkage::private()).origin(&at))
            })
            .collect()
    }

    /// Last-accepted sites: the output term `u` and the history term `-x`, after the convolution terms.
    pub(crate) fn last_accepted_terms(s: &mut PlanShape, body: Body<'_>, pins: &PlanPins, terms: &mut Vec<PlanTerm>) {
        for (k, site) in body.last_accepted().iter().enumerate() {
            let (k, at) = (k as u32, Self::origin_text(&site.origin));
            let output = s.term_end(pins.last_accepted(k));
            let (value, history) = (format!("last_accepted{k}.value"), format!("last_accepted{k}.history"));
            s.term(TermSpecification::new(&value, TermOperator::Direct, output, TermEnd::Ground).origin(&at));
            terms.push(PlanTerm::LastAcceptedOutput(k));
            s.term(TermSpecification::new(&history, TermOperator::LastAccepted, output, TermEnd::Ground).origin(&at));
            terms.push(PlanTerm::LastAcceptedHistory(k));
        }
    }
}
