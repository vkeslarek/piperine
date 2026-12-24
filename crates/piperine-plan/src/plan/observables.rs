//! The operating-point variables of a body (§21 rule 5, ABI §6.5): one row per observable `let`
//! (`Body::observables`) a host asked for (`Observable::observed`, set by `Ir::with_observed`) of a type with `Repr`, named by the `let` and laid out as a pin of its type holds it
//! (`PinLayout`). A function of their own, `operating_point`, writes them, in a body with an `analog` block or
//! without one: the solver evaluates it at an accepted solution only (ABI Annex D), so a Newton iteration pays nothing
//! for them and `terms` reads and writes what it did before. The solver keeps the bytes of the accepted solution for
//! the host. A `let` that can panic apart from the others is written by a function of its own (`observation_groups`), so its
//! panic loses no other value (§21 rule 6). An analog function reads no array pin (ABI §7.3, condition 3): an element of an array of carriers the value
//! reads is its mirror, which `Ir::with_observed` makes with the mark. A `let` no host reads is not carried:
//! a design pays for a variable only when a host reads it, so its functions, its fusion and its code are those of the
//! design with no named `let`.
//!
//! An explicit node the host reads (Part II §6 rule 19) is one of them, and has a readout too: a term with no end (`GROUND` on both
//! sides) of the same value, written with its partials by a function of its own, `signals`. It adds to no row, so no solve calls the
//! function; a small-signal analysis asked for the node reads its phasor, or its noise, from the partials and the solution.

use piperine_abi::shape::specification::{OperatingPointVariableSpecification, TermEnd, TermOperator, TermSpecification};
use piperine_ir::{Body, DependencyTarget as Query, ObservableFaults, ObservableScope};

use super::{BodyPlan, FunctionPlan, PlanMode, PlanPins, PlanShape, PlanTarget, PlanTerm, ReadSet};
use crate::pin::PinLayout;
use crate::prepared::PreparedValues;

impl BodyPlan {
    /// Whether observable `k` of `body` is an operating-point variable of its shape: a host asked for it and it can be one.
    pub fn carries_observable(body: Body<'_>, k: usize) -> bool {
        body.observables().get(k).is_some_and(|observable| observable.observed) && Self::can_carry_observable(body, k)
    }

    /// Whether observable `k` of `body` can be an operating-point variable: its value has a pin layout.
    pub fn can_carry_observable(body: Body<'_>, k: usize) -> bool {
        let Some(observable) = body.observables().get(k) else { return false };
        PinLayout::in_ir(body.ir(), body.ir().expression_type(observable.expression)).is_some()
    }

    /// The observables of `body` its shape carries, by index.
    pub fn carried_observables(body: Body<'_>) -> Vec<u32> {
        (0..body.observables().len()).filter(|k| Self::carries_observable(body, *k)).map(|k| k as u32).collect()
    }

    /// One operating-point variable per carried observable, named by its `let`, laid out as a pin of its type.
    pub(crate) fn operating_point_variables(s: &mut PlanShape, body: Body<'_>) {
        for k in Self::carried_observables(body) {
            let observable = &body.observables()[k as usize];
            let Some(layout) = PinLayout::in_ir(body.ir(), body.ir().expression_type(observable.expression)) else { continue };
            let fields = layout.fields();
            let abi = layout.layout(&fields);
            let at = Self::origin_text(&observable.origin);
            s.operating_point_variable(k, OperatingPointVariableSpecification::new(&observable.host_name(), &abi).origin(&at));
        }
    }

    /// The carried observables of `body`, in the groups one function writes: those with the same faults of their own
    /// (`ObservableFaults::of`) panic together or not at all, so they share one. A body whose `let`s cannot panic has one group.
    fn observation_groups(body: Body<'_>) -> Vec<Vec<u32>> {
        let mut groups: Vec<(ObservableFaults, Vec<u32>)> = Vec::new();
        for k in Self::carried_observables(body) {
            let faults = ObservableFaults::of(body, k as usize);
            match groups.iter_mut().find(|(shared, _)| *shared == faults) {
                Some((_, group)) => group.push(k),
                None => groups.push((faults, vec![k])),
            }
        }
        groups.into_iter().map(|(_, group)| group).collect()
    }

    /// The name of the function that writes group `group` of the operating-point variables.
    pub fn operating_point_name(group: usize) -> String {
        if group == 0 { "operating_point".to_string() } else { format!("operating_point{group}") }
    }

    /// The functions `operating_point`, one per group of carried observables: each reads what its values read and writes
    /// their operating-point variables, with no partial (nothing differentiates an operating-point variable).
    pub(crate) fn operating_point_functions(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, prepared: &PreparedValues, functions: &mut Vec<FunctionPlan>) {
        for (at, group) in Self::observation_groups(body).into_iter().enumerate() {
            let mut all = ReadSet::default();
            for k in &group {
                all.union(&ReadSet::target(body, Query::Observable(*k)));
            }
            let writes = group.iter().map(|k| (PlanTarget::OperatingPointVariable(*k), None)).collect();
            let plan = Self::function(PlanMode::OperatingPoint, &prepared.read_by(PlanMode::OperatingPoint, all), writes);
            Self::declare(s, pins, terms, body, &Self::operating_point_name(at), &Self::origin_text(body.origin()), &plan);
            functions.push(plan);
        }
    }

    /// The name of the readout of the explicit node the host reads as `host_name` (`Observable::host_name`): no other term ends in
    /// `.signal`.
    pub fn signal_term(host_name: &str) -> String {
        format!("{host_name}.signal")
    }

    /// One readout per explicit node the shape carries: a term that adds to no row.
    pub(crate) fn signal_terms(s: &mut PlanShape, body: Body<'_>, terms: &mut Vec<PlanTerm>) {
        for k in Self::carried_observables(body) {
            let observable = &body.observables()[k as usize];
            if observable.scope != ObservableScope::Signal {
                continue;
            }
            let (name, at) = (Self::signal_term(&observable.host_name()), Self::origin_text(&observable.origin));
            s.term(TermSpecification::new(&name, TermOperator::Direct, TermEnd::Ground, TermEnd::Ground).origin(&at));
            terms.push(PlanTerm::Signal(k));
        }
    }

    /// The function `signals`, when the body has a readout: it writes them all, each with its partials.
    pub(crate) fn signals_function(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, prepared: &PreparedValues, functions: &mut Vec<FunctionPlan>) {
        let read: Vec<(PlanTerm, ReadSet)> = terms
            .iter()
            .filter_map(|term| match term {
                PlanTerm::Signal(k) => Some((*term, ReadSet::partials(body, Query::Observable(*k)))),
                _ => None,
            })
            .collect();
        if read.is_empty() {
            return;
        }
        let mut all = ReadSet::default();
        for (term, _) in &read {
            all.union(&Self::term_set(body, *term, ReadSet::target));
        }
        let writes = read.iter().map(|(term, flowing)| (PlanTarget::Term(*term), Some(flowing))).collect();
        let plan = Self::function(PlanMode::Signals, &prepared.read_by(PlanMode::Signals, all), writes);
        Self::declare(s, pins, terms, body, "signals", &Self::origin_text(body.origin()), &plan);
        functions.push(plan);
    }
}
