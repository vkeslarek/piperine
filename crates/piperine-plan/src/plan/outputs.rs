//! How the plan gives each history site of a body (MSL Part V §17.1 rule 1, §17.2 rule 1, ABI §6.1): a `ddt`, a `delay`, a convolution
//! or a last-accepted read is a definition, one term that names no pin, whose operator's result is its output. A solve that reads it
//! reads that output, and the solver gives the output its unknown; an output only the host reads is computed after a solution is
//! found, by a function of its own, and adds no unknown and no state that the truncation test measures.
//!
//! The one exception is a site whose value reads its own output within the solve, directly or through other sites: an equation, not a
//! definition. It keeps a private output pin, the term `u` and the term `-x` of its operator: the row `u - op(x) = 0`.

use std::collections::BTreeSet;

use piperine_ir::{Body, DependencyTarget as Query, HistoryOperator, HistorySiteId};

use super::{BodyPlan, HistoryNames, PlanPins, PlanSource, PlanTerm};

/// How the plan gives the history sites of a body.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutputSites {
    /// Every site of the body.
    sites: BTreeSet<HistorySiteId>,
    /// Those only the host reads.
    host: BTreeSet<HistorySiteId>,
    /// Those a solve reads whose value reads its own output: each keeps a private pin.
    pinned: BTreeSet<HistorySiteId>,
}

impl OutputSites {
    /// The sites of `body`: which nothing a solve or an event runs reads, itself or through another site, and which of the
    /// others read their own output.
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
        let sites: BTreeSet<HistorySiteId> = body.history_sites().iter().map(|(site, _)| site).collect();
        let host = sites.iter().copied().filter(|site| !solved.contains(site)).collect();
        let pinned = solved.iter().copied().filter(|site| Self::reads_itself(body, *site)).collect();
        OutputSites { sites, host, pinned }
    }

    /// Whether the value of `site` reads its own output within a solve. A `last_accepted` gives a value kept from the last
    /// point whatever its input does (§14.15.3), so no read passes through one.
    fn reads_itself(body: Body<'_>, site: HistorySiteId) -> bool {
        let inputs = |of: HistorySiteId| {
            let moves = of.operator != HistoryOperator::LastAccepted;
            let roles = of.operator.roles().iter().filter(move |_| moves);
            roles.flat_map(move |(role, _)| body.history_reads(Query::History(of, *role))).collect::<Vec<_>>()
        };
        let mut waiting = inputs(site);
        let mut seen = BTreeSet::new();
        while let Some(read) = waiting.pop() {
            if read == site {
                return true;
            }
            if seen.insert(read) {
                waiting.extend(inputs(read));
            }
        }
        false
    }

    /// Whether only the host reads `site`.
    pub fn is_host_only(&self, site: HistorySiteId) -> bool {
        self.host.contains(&site)
    }

    /// Whether `site` keeps a private output pin.
    pub fn is_pinned(&self, site: HistorySiteId) -> bool {
        self.pinned.contains(&site)
    }

    /// The sites whose one term names no pin.
    pub fn defined(&self) -> impl Iterator<Item = HistorySiteId> + '_ {
        self.sites.iter().copied().filter(|site| !self.is_pinned(*site))
    }

    /// The name of the term of `site` that applies its operator: the host's name of the quantity where a solve reads the
    /// output of that term (`d0.rate`), else the name of the history (`d0.state`).
    pub fn operator_term_name(&self, site: HistorySiteId) -> String {
        let names = HistoryNames::of(site.operator);
        let part = if self.is_pinned(site) || self.is_host_only(site) { names.history } else { names.output };
        HistoryNames::name(site, part)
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
        matches!(term, PlanTerm::History(site) if self.outputs.is_host_only(site))
    }

    /// The position in the shape of the history term whose output `source` reads, for a site with no pin.
    pub(crate) fn output_term(&self, source: PlanSource) -> Option<u32> {
        let PlanSource::History(site) = source else { return None };
        self.output_terms.get(&site).copied()
    }

    /// Notes where the history terms of the sites with no pin stand among `terms`, every term of the shape.
    pub(crate) fn note_output_terms(&mut self, terms: &[PlanTerm]) {
        self.output_terms = self.outputs.defined().map(|site| (site, BodyPlan::term_position(terms, PlanTerm::History(site)))).collect();
    }
}
