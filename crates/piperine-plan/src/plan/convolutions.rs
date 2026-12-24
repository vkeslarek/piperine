//! The convolution sites of a body (§14.14, ABI §6.1.1): per site the private continuous output pin
//! `convolution<k>.value`, the `F64` tolerance pins it gives, a `FLOW` term `u` and a `CONVOLUTION` term `-x`,
//! and the functions that write the term's kernel: its second integral at the lag the solver asks for, its
//! steady gain and its frequency response, each reading only the lag or the frequency besides the parameter cone.

use piperine_abi::layout::F64;
use piperine_abi::raw::GROUND;
use piperine_abi::shape::specification::{ContinuousPinSpecification, DiscretePinSpecification, Linkage, TermOperator};
use piperine_ir::{Body, DependencyTarget as Query};

use super::{BodyPlan, FunctionPlan, HistorySite, OutputSites, PlanMode, PlanPins, PlanShape, PlanSource, PlanTarget, PlanTerm, ReadSet};
use crate::prepared::PreparedValues;

impl BodyPlan {
    /// One private output pin per convolution site, after the delay output pins (ABI §6.1); `GROUND` for one of `outputs`.
    pub(crate) fn convolution_pins(s: &mut PlanShape, body: Body<'_>, outputs: &OutputSites) -> Vec<u32> {
        body.convolutions()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                if outputs.holds(PlanSource::Convolution(k as u32)) {
                    return GROUND;
                }
                let at = Self::origin_text(&site.origin);
                s.continuous_pin(ContinuousPinSpecification::new(&format!("convolution{k}.value"), Linkage::private()).origin(&at))
            })
            .collect()
    }

    /// The private `F64` pins `convolution<k>.reltol` and `convolution<k>.abstol` of the tolerances each site
    /// gives, written by a function of the parameter cone and named by the site's `CONVOLUTION` term.
    pub(crate) fn convolution_tolerance_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<(Option<u32>, Option<u32>)> {
        body.convolutions()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                let at = Self::origin_text(&site.origin);
                let mut pin = |given: bool, what: &str| given.then(|| s.discrete_pin(DiscretePinSpecification::new(&format!("convolution{k}.{what}"), &F64, Linkage::private()).origin(&at)));
                (pin(site.relative_tolerance.is_some(), "reltol"), pin(site.absolute_tolerance.is_some(), "abstol"))
            })
            .collect()
    }

    /// Convolution sites: the output term `u` and the history term `-x` that carries the kernel and the
    /// compaction tolerances, after the delay terms.
    pub(crate) fn convolution_terms(s: &mut PlanShape, body: Body<'_>, pins: &PlanPins, terms: &mut Vec<PlanTerm>) {
        for (k, site) in body.convolutions().iter().enumerate() {
            let k = k as u32;
            let relative = s.tolerance(pins.convolution_relative_tolerance(k));
            let absolute = s.tolerance(pins.convolution_absolute_tolerance(k));
            let pair = HistorySite {
                name: format!("convolution{k}"),
                origin: Self::origin_text(&site.origin),
                output: s.term_end(pins.convolution(k)),
                operator: TermOperator::Convolution,
                planned: [PlanTerm::ConvolutionOutput(k), PlanTerm::ConvolutionHistory(k)],
            };
            Self::history_terms(s, pins, terms, pair, |term| term.compaction_relative_tolerance(relative).compaction_absolute_tolerance(absolute));
        }
    }

    /// Per convolution site: the kernel, steady-gain and response functions, then the function of the
    /// tolerances it gives. None declares a partial (ABI §7.3, condition 4).
    pub(crate) fn convolution_functions(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, prepared: &PreparedValues, functions: &mut Vec<FunctionPlan>) {
        for (k, site) in body.convolutions().iter().enumerate() {
            let (k, at) = (k as u32, Self::origin_text(&site.origin));
            let term = Self::convolution_term(terms, k);
            let mut kernel = ReadSet::target(body, Query::ConvolutionSecondIntegral(k));
            kernel.0.insert(PlanSource::KernelLag(term));
            let mut response = ReadSet::target(body, Query::ConvolutionResponse(k));
            response.0.insert(PlanSource::Frequency);
            let steady = ReadSet::target(body, Query::ConvolutionSteady(k));
            let mut planned = vec![
                (format!("convolution{k}.kernel"), Self::function(PlanMode::ConvolutionKernel(k), &prepared.read_by(PlanMode::ConvolutionKernel(k), kernel), vec![(PlanTarget::KernelValue(k), None)])),
                (format!("convolution{k}.steady"), Self::function(PlanMode::ConvolutionSteady(k), &prepared.read_by(PlanMode::ConvolutionSteady(k), steady), vec![(PlanTarget::SteadyGain(k), None)])),
                (format!("convolution{k}.response"), Self::function(PlanMode::ConvolutionResponse(k), &prepared.read_by(PlanMode::ConvolutionResponse(k), response), vec![(PlanTarget::Response(k), None)])),
            ];
            let mut tolerances = ReadSet::default();
            let mut writes = Vec::new();
            if site.relative_tolerance.is_some() {
                tolerances.union(&ReadSet::target(body, Query::ConvolutionRelativeTolerance(k)));
                writes.push((PlanTarget::ConvolutionRelativeTolerance(k), None));
            }
            if site.absolute_tolerance.is_some() {
                tolerances.union(&ReadSet::target(body, Query::ConvolutionAbsoluteTolerance(k)));
                writes.push((PlanTarget::ConvolutionAbsoluteTolerance(k), None));
            }
            if !writes.is_empty() {
                planned.push((format!("convolution{k}.tolerances"), Self::function(PlanMode::ConvolutionTolerances(k), &tolerances, writes)));
            }
            for (name, plan) in planned {
                Self::declare(s, pins, terms, body, &name, &at, &plan);
                functions.push(plan);
            }
        }
    }
}
