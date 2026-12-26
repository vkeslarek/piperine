//! The history sites of a body (ABI §6.1): a `ddt` that is no whole addend, a `delay`, a `convolve` and a `last_accepted`. Each has a
//! private continuous output pin, an unknown `u`, a `FLOW` term `u` and a term `-x` of its operator, `x` being the site's input: the
//! row `u - op(x) = 0`. What the operator takes besides the input is written by functions: a value the solver keeps for the analysis
//! into a private `F64` pin that the history term names, a part of a convolution's kernel into the term itself (ABI §6.1.1). None
//! declares a partial (ABI §7.3, condition 4). The time of a delay is a write of the `terms` function.
//!
//! The four operators differ by rows of names and functions (`HistoryNames`), never by a path of their own.

use std::collections::BTreeMap;

use piperine_abi::layout::F64;
use piperine_abi::raw::GROUND;
use piperine_abi::shape::specification::{ContinuousPinSpecification, DelayInterpolation, DiscretePinSpecification, Linkage, TermEnd, TermOperator, TermSpecification};
use piperine_ir::{Body, DependencyTarget as Query, HistoryInterpolation, HistoryOperator, HistoryRole, HistorySite, HistorySiteId};

use super::{BodyPlan, FunctionPlan, OutputSites, PlanMode, PlanPins, PlanShape, PlanSource, PlanTarget, PlanTerm, ReadSet};
use crate::prepared::PreparedValues;

/// What the shape and the generated code call the parts of the sites of one operator.
#[derive(Debug)]
pub struct HistoryNames {
    /// What the names of a site's pins, terms and variables begin with, before its index.
    stem: &'static str,
    /// The output: its pin, its term and the variable that holds it.
    pub output: &'static str,
    /// The history term.
    pub history: &'static str,
    /// The variable that holds the input.
    pub input: &'static str,
    /// The operator of the history term.
    operator: TermOperator,
    /// The functions of the site.
    functions: &'static [HistoryFunction],
}

/// A function of a history site: what computes some of the arguments of its operator.
#[derive(Debug, PartialEq, Eq)]
pub struct HistoryFunction {
    /// Its name in the shape, after the site's.
    pub name: &'static str,
    /// What it computes, in words: the name of the generated function, after the site's.
    pub what: &'static str,
    /// The arguments it computes.
    pub roles: &'static [HistoryRole],
}

impl HistoryFunction {
    /// Whether the function computes the kernel of a convolution, which the solver asks for as the analysis runs; every other one
    /// belongs to the parameter cone.
    pub fn is_kernel(&self) -> bool {
        self.roles.iter().any(|role| role.is_kernel())
    }
}

impl HistoryNames {
    /// The names of `operator`.
    pub fn of(operator: HistoryOperator) -> &'static HistoryNames {
        match operator {
            HistoryOperator::Derivative => &HistoryNames {
                stem: "d",
                output: "rate",
                history: "state",
                input: "state",
                operator: TermOperator::TimeDerivative,
                functions: &[HistoryFunction { name: "abstol", what: "abstol", roles: &[HistoryRole::AbsoluteTolerance] }],
            },
            HistoryOperator::Delay => &HistoryNames {
                stem: "delay",
                output: "value",
                history: "history",
                input: "input",
                operator: TermOperator::Delay,
                functions: &[HistoryFunction { name: "max", what: "maximum", roles: &[HistoryRole::Maximum] }],
            },
            HistoryOperator::Convolution => &HistoryNames {
                stem: "convolution",
                output: "value",
                history: "history",
                input: "input",
                operator: TermOperator::Convolution,
                functions: &[
                    HistoryFunction { name: "kernel", what: "kernel", roles: &[HistoryRole::SecondIntegral] },
                    HistoryFunction { name: "steady", what: "steady", roles: &[HistoryRole::Steady] },
                    HistoryFunction { name: "response", what: "response", roles: &[HistoryRole::Response] },
                    HistoryFunction { name: "tolerances", what: "tolerances", roles: &[HistoryRole::RelativeTolerance, HistoryRole::AbsoluteTolerance] },
                ],
            },
            HistoryOperator::LastAccepted => &HistoryNames { stem: "last_accepted", output: "value", history: "history", input: "input", operator: TermOperator::LastAccepted, functions: &[] },
        }
    }

    /// The names of the parts of site `id`: `d0.rate` for its part `rate`.
    pub fn name(id: HistorySiteId, part: &str) -> String {
        format!("{}{}.{part}", Self::of(id.operator).stem, id.index)
    }

    /// The variable of a part of site `id`, before the mark of a generated name: `d0_rate` for its part `rate`.
    pub fn variable(id: HistorySiteId, part: &str) -> String {
        format!("{}{}_{part}", Self::of(id.operator).stem, id.index)
    }

    /// The name of what a function writes for the argument `role` of site `id`: its pin, or the part of the history term.
    pub fn argument(id: HistorySiteId, role: HistoryRole) -> String {
        let part = |part: &str| format!("{}.{part}", Self::name(id, Self::of(id.operator).history));
        match (Self::pin(role), role) {
            (Some(pin), _) => Self::name(id, pin),
            (None, HistoryRole::SecondIntegral) => part("KERNEL_VALUE"),
            (None, HistoryRole::Steady) => part("STEADY_GAIN"),
            (None, HistoryRole::Response) => part("RESPONSE"),
            (None, HistoryRole::Time) => part("TIME"),
            (None, _) => Self::name(id, Self::of(id.operator).history),
        }
    }

    /// The name of the pin of the argument `role`; `None` for one that has none: the input, the time of a delay and the parts of a
    /// kernel are writes of the history term.
    fn pin(role: HistoryRole) -> Option<&'static str> {
        match role {
            HistoryRole::Maximum => Some("max"),
            HistoryRole::RelativeTolerance => Some("reltol"),
            HistoryRole::AbsoluteTolerance => Some("abstol"),
            HistoryRole::Input | HistoryRole::SecondIntegral | HistoryRole::Steady | HistoryRole::Response | HistoryRole::Time => None,
        }
    }
}

impl PlanMode {
    /// The history site this function computes arguments of, and which; `None` for any other function.
    pub fn history(self) -> Option<(HistorySiteId, &'static HistoryFunction)> {
        match self {
            PlanMode::History(site, function) => Some((site, function)),
            _ => None,
        }
    }
}

impl PlanPins {
    /// The output pin of history site `id`; `GROUND` for one of `outputs` and for a site the body does not have.
    pub fn history(&self, id: HistorySiteId) -> u32 {
        self.histories.get(&id).copied().unwrap_or(GROUND)
    }

    /// The pin of the argument `role` of history site `id`; `None` when it has none, and the solver takes the session's value.
    pub fn history_argument(&self, id: HistorySiteId, role: HistoryRole) -> Option<u32> {
        self.history_arguments.get(&(id, role)).copied()
    }
}

impl BodyPlan {
    /// The query of what computes the argument `role` of `site`; `None` for one the site leaves to the session (`HistorySite::computed`).
    fn history_query(id: HistorySiteId, site: &HistorySite, role: HistoryRole) -> Option<Query> {
        site.computed(role).map(|(role, _)| Query::History(id, role))
    }

    /// One private output pin per history site, after the branch flow pins; none for one of `outputs`.
    pub(crate) fn history_pins(s: &mut PlanShape, body: Body<'_>, outputs: &OutputSites) -> BTreeMap<HistorySiteId, u32> {
        let solved = body.history_sites().iter().filter(|(id, _)| !outputs.holds(*id));
        solved.map(|(id, site)| {
            let name = HistoryNames::name(id, HistoryNames::of(id.operator).output);
            (id, s.continuous_pin(ContinuousPinSpecification::new(&name, Linkage::private()).origin(&Self::origin_text(&site.origin))))
        }).collect()
    }

    /// The private `F64` pins of the arguments the sites of `operators` give that the solver keeps for the analysis, each written by a
    /// function of the parameter cone and named by the history term of its site.
    pub(crate) fn history_argument_pins(s: &mut PlanShape, body: Body<'_>, operators: &[HistoryOperator]) -> Vec<((HistorySiteId, HistoryRole), u32)> {
        let mut pins = Vec::new();
        for (id, site) in body.history_sites().iter().filter(|(id, _)| operators.contains(&id.operator)) {
            for role in HistoryNames::of(id.operator).functions.iter().flat_map(|function| function.roles) {
                let Some(part) = HistoryNames::pin(*role).filter(|_| Self::history_query(id, site, *role).is_some()) else { continue };
                let name = HistoryNames::name(id, part);
                let pin = DiscretePinSpecification::new(&name, &F64, Linkage::private());
                pins.push(((id, *role), s.discrete_pin(pin.origin(&Self::origin_text(&site.origin)))));
            }
        }
        pins
    }

    /// The two terms of each history site, after the branch terms: the output `u`, and the history `-x` with what its operator takes. A
    /// site only the host reads has the history alone, of value `x`, which names no pin.
    pub(crate) fn history_terms(s: &mut PlanShape, body: Body<'_>, pins: &PlanPins, terms: &mut Vec<PlanTerm>) {
        for (id, site) in body.history_sites().iter() {
            let (row, origin) = (HistoryNames::of(id.operator), Self::origin_text(&site.origin));
            let output = s.term_end(pins.history(id));
            if !pins.outputs.holds(id) {
                s.term(TermSpecification::new(&HistoryNames::name(id, row.output), TermOperator::Direct, output, TermEnd::Ground).origin(&origin));
                terms.push(PlanTerm::HistoryOutput(id));
            }
            let name = HistoryNames::name(id, row.history);
            let mut term = TermSpecification::new(&name, row.operator, output, TermEnd::Ground).origin(&origin).interpolation(Self::delay_interpolation(site.interpolation));
            for (role, _) in id.operator.roles() {
                let Some(pin) = pins.history_argument(id, *role) else { continue };
                let source = s.tolerance(pin);
                term = match (role, id.operator) {
                    (HistoryRole::Maximum, _) => term.maximum_delay(source),
                    (HistoryRole::RelativeTolerance, _) => term.compaction_relative_tolerance(source),
                    (HistoryRole::AbsoluteTolerance, HistoryOperator::Convolution) => term.compaction_absolute_tolerance(source),
                    _ => term.state_tolerance(source),
                };
            }
            s.term(term);
            terms.push(PlanTerm::History(id));
        }
    }

    /// The ABI's `delay_interpolation` of the order a delay site was folded to (§14.6, ABI §6.1).
    fn delay_interpolation(order: HistoryInterpolation) -> DelayInterpolation {
        match order {
            HistoryInterpolation::Linear => DelayInterpolation::Linear,
            HistoryInterpolation::Quadratic => DelayInterpolation::Quadratic,
            HistoryInterpolation::Mixed => DelayInterpolation::Mixed,
        }
    }

    /// Per history site, the functions of the arguments it gives.
    pub(crate) fn history_functions(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, prepared: &PreparedValues, functions: &mut Vec<FunctionPlan>) {
        for (id, site) in body.history_sites().iter() {
            for function in HistoryNames::of(id.operator).functions {
                let mut reads = ReadSet::default();
                let mut writes = Vec::new();
                for role in function.roles {
                    let Some(query) = Self::history_query(id, site, *role) else { continue };
                    reads.union(&ReadSet::target(body, query));
                    reads.0.extend(Self::called_with(terms, id, *role));
                    writes.push((PlanTarget::HistoryArgument(id, *role), None));
                }
                if writes.is_empty() {
                    continue;
                }
                let mode = PlanMode::History(id, function);
                let plan = Self::function(mode, &prepared.read_by(mode, reads), writes);
                Self::declare(s, pins, terms, body, &HistoryNames::name(id, function.name), &Self::origin_text(&site.origin), &plan);
                functions.push(plan);
            }
        }
    }

    /// What the solver calls the argument `role` of site `id` with, for one that is a function: the lag of the history term, or the
    /// analysis frequency.
    fn called_with(terms: &[PlanTerm], id: HistorySiteId, role: HistoryRole) -> Option<PlanSource> {
        match role {
            HistoryRole::SecondIntegral => Some(PlanSource::KernelLag(Self::term_position(terms, PlanTerm::History(id)))),
            HistoryRole::Response => Some(PlanSource::Frequency),
            _ => None,
        }
    }

    /// The index of `term` in the shape; out of range when the body has none.
    pub(crate) fn term_position(terms: &[PlanTerm], term: PlanTerm) -> u32 {
        terms.iter().position(|x| *x == term).unwrap_or(usize::MAX) as u32
    }

    /// The name of the function that writes the history term of site `id`, one only the host reads: `d0.output`.
    pub(crate) fn output_name(id: HistorySiteId) -> String {
        HistoryNames::name(id, "output")
    }
}
