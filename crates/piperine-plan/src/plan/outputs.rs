//! The history sites only the host reads (Part V §17.2 rule 1, ABI §6.1): a `ddt`, a `delay`, a convolution or a last-accepted read
//! whose output reaches no contribution, no limit, no event, no reaction and no record of the body, and so no solve. Such a site has
//! no output pin and no output term. Its history term names no pin: a function of its own writes the site's input there, the solver
//! applies the operator to the history of the accepted solutions, and what the host observes reads the output of the term. So a site
//! the host prints adds no unknown and no state that the truncation test measures.

use std::collections::BTreeSet;

use piperine_ir::{Body, DependencyTarget as Query};

use super::{BodyPlan, PlanPins, PlanSource, PlanTerm};

/// The history sites of a body whose output only the host reads, each as the read of its output.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutputSites {
    /// The reads.
    sites: BTreeSet<PlanSource>,
}

impl OutputSites {
    /// The sites of `body` that nothing a solve or an event runs reads, itself or through another site.
    pub(crate) fn of(body: Body<'_>) -> OutputSites {
        let mut waiting: Vec<Query> = Self::solve_reads(body);
        let mut solved = BTreeSet::new();
        while let Some(query) = waiting.pop() {
            for site in Self::read_by(body, query) {
                if solved.insert(site) {
                    waiting.extend(Self::queries(body, site));
                }
            }
        }
        OutputSites { sites: Self::all(body).filter(|site| !solved.contains(site)).collect() }
    }

    /// Whether the site whose output `source` reads is one of them.
    pub fn holds(&self, source: PlanSource) -> bool {
        self.sites.contains(&source)
    }

    /// The sites, each as the read of its output.
    pub fn iter(&self) -> impl Iterator<Item = PlanSource> + '_ {
        self.sites.iter().copied()
    }

    /// Every history site of `body`.
    fn all(body: Body<'_>) -> impl Iterator<Item = PlanSource> {
        let numbered = |count: usize, source: fn(u32) -> PlanSource| (0..count as u32).map(source);
        numbered(body.derivatives().len(), PlanSource::Derivative)
            .chain(numbered(body.delays().len(), PlanSource::Delay))
            .chain(numbered(body.convolutions().len(), PlanSource::Convolution))
            .chain(numbered(body.last_accepted().len(), PlanSource::LastAccepted))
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

    /// The history sites whose output `query` reads.
    fn read_by(body: Body<'_>, query: Query) -> Vec<PlanSource> {
        let derivatives = body.derivative_reads(query).into_iter().map(PlanSource::Derivative);
        let delays = body.delay_reads(query).into_iter().map(PlanSource::Delay);
        let convolutions = body.convolution_reads(query).into_iter().map(PlanSource::Convolution);
        let last_accepted = body.last_accepted_reads(query).into_iter().map(PlanSource::LastAccepted);
        derivatives.chain(delays).chain(convolutions).chain(last_accepted).collect()
    }

    /// What the site whose output `site` reads is computed from.
    fn queries(body: Body<'_>, site: PlanSource) -> Vec<Query> {
        match site {
            PlanSource::Derivative(k) => vec![Query::Derivative(k), Query::DerivativeAbstol(k)],
            PlanSource::Delay(k) => vec![Query::DelayInput(k), Query::DelayTime(k), Query::DelayMaximum(k)],
            PlanSource::Convolution(k) if (k as usize) < body.convolutions().len() => {
                vec![Query::ConvolutionInput(k), Query::ConvolutionSecondIntegral(k), Query::ConvolutionSteady(k), Query::ConvolutionResponse(k)]
            }
            PlanSource::LastAccepted(k) => vec![Query::LastAcceptedInput(k)],
            _ => Vec::new(),
        }
    }
}

impl PlanTerm {
    /// The read of the output of the site whose history term this is; `None` for any other term.
    pub fn output_source(self) -> Option<PlanSource> {
        match self {
            PlanTerm::DerivativeState(k) => Some(PlanSource::Derivative(k)),
            PlanTerm::DelayHistory(k) => Some(PlanSource::Delay(k)),
            PlanTerm::ConvolutionHistory(k) => Some(PlanSource::Convolution(k)),
            PlanTerm::LastAcceptedHistory(k) => Some(PlanSource::LastAccepted(k)),
            _ => None,
        }
    }

    /// The name of the function that writes the history term of a site only the host reads: `d0.output`.
    pub(crate) fn output_name(self) -> String {
        match self {
            PlanTerm::DerivativeState(k) => format!("d{k}.output"),
            PlanTerm::DelayHistory(k) => format!("delay{k}.output"),
            PlanTerm::ConvolutionHistory(k) => format!("convolution{k}.output"),
            PlanTerm::LastAcceptedHistory(k) => format!("last_accepted{k}.output"),
            other => format!("{other:?}.output"),
        }
    }
}

impl PlanPins {
    /// Whether `term` is the history term of a site only the host reads.
    pub(crate) fn is_output(&self, term: PlanTerm) -> bool {
        term.output_source().is_some_and(|source| self.outputs.holds(source))
    }

    /// The position in the shape of the history term whose output `source` reads, for a site only the host reads.
    pub(crate) fn output_term(&self, source: PlanSource) -> Option<u32> {
        self.output_terms.get(&source).copied()
    }

    /// Notes where the history terms of the sites only the host reads stand among `terms`, every term of the shape.
    pub(crate) fn note_output_terms(&mut self, terms: &[PlanTerm]) {
        let outputs = terms.iter().enumerate().filter_map(|(position, term)| Some((term.output_source()?, position as u32)));
        self.output_terms = outputs.filter(|(source, _)| self.outputs.holds(*source)).collect();
    }
}
