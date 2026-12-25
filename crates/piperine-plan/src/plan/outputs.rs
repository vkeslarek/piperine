//! The history sites only the host reads (Part V §17.2 rule 1, ABI §6.1): a `ddt`, a `delay`, a convolution or a last-accepted read
//! whose output reaches no contribution, no limit, no event, no reaction and no record of the body, and so no solve. Such a site has
//! no output pin and no output term. Its history term names no pin: a function of its own writes the site's input there, the solver
//! applies the operator to the history of the accepted solutions, and what the host observes reads the output of the term. So a site
//! the host prints adds no unknown and no state that the truncation test measures.

use std::collections::BTreeSet;

use piperine_ir::{Body, DependencyTarget as Query, HistorySiteId};

use super::{BodyPlan, PlanPins, PlanSource, PlanTerm};

/// The history sites of a body whose output only the host reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutputSites {
    /// The sites.
    sites: BTreeSet<HistorySiteId>,
}

impl OutputSites {
    /// The sites of `body` that nothing a solve or an event runs reads, itself or through another site.
    pub(crate) fn of(body: Body<'_>) -> OutputSites {
        let mut waiting: Vec<Query> = Self::solve_reads(body);
        let mut solved = BTreeSet::new();
        while let Some(query) = waiting.pop() {
            for site in body.history_reads(query) {
                if solved.insert(site) {
                    waiting.extend(site.operator.roles().iter().map(|(role, _)| Query::History(site, *role)));
                }
            }
        }
        OutputSites { sites: body.history_sites().iter().map(|(site, _)| site).filter(|site| !solved.contains(site)).collect() }
    }

    /// Whether `site` is one of them.
    pub fn holds(&self, site: HistorySiteId) -> bool {
        self.sites.contains(&site)
    }

    /// The sites.
    pub fn iter(&self) -> impl Iterator<Item = HistorySiteId> + '_ {
        self.sites.iter().copied()
    }

    /// What a solve, an event or a reaction of `body` runs: all but what the host observes and the densities of the noise sources.
    fn solve_reads(body: Body<'_>) -> Vec<Query> {
        let numbered = |count: usize, query: fn(u32) -> Query| (0..count as u32).map(query);
        let events = [Query::Guard, Query::Cross, Query::At, Query::Ttol, Query::Etol];
        numbered(body.branches().len(), Query::Flow)
            .chain(numbered(body.branches().len(), Query::Charge))
            .chain(numbered(body.limits().len(), Query::Limit))
            .chain(numbered(body.stimuli().len(), Query::Stimulus))
            .chain(numbered(body.params().len(), Query::Check))
            .chain(numbered(body.drives().len(), Query::Drive))
            .chain(numbered(body.drives().len(), Query::DriveAfter))
            .chain(events.into_iter().flat_map(|query| numbered(body.events().len(), query)))
            .chain(numbered(body.reactions().len(), Query::Reaction))
            .chain(BodyPlan::bound_steps(body).into_iter().map(Query::BoundStep))
            .chain(numbered(body.traces().len(), Query::Trace))
            .chain([Query::Fault])
            .collect()
    }
}

impl PlanPins {
    /// Whether `term` is the history term of a site only the host reads.
    pub(crate) fn is_output(&self, term: PlanTerm) -> bool {
        matches!(term, PlanTerm::History(site) if self.outputs.holds(site))
    }

    /// The position in the shape of the history term whose output `source` reads, for a site only the host reads.
    pub(crate) fn output_term(&self, source: PlanSource) -> Option<u32> {
        let PlanSource::History(site) = source else { return None };
        self.output_terms.get(&site).copied()
    }

    /// Notes where the history terms of the sites only the host reads stand among `terms`, every term of the shape.
    pub(crate) fn note_output_terms(&mut self, terms: &[PlanTerm]) {
        self.output_terms = self.outputs.iter().map(|site| (site, BodyPlan::term_position(terms, PlanTerm::History(site)))).collect();
    }
}
