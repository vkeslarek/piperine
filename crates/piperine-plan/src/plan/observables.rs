//! The operating-point variables of a body (§21 rule 5, ABI §6.5): one row per observable `let`
//! (`Body::observables`) a host asked for (`Observable::observed`, set by `Ir::with_observed`) of a type with `Repr`, named by the `let` and laid out as a pin of its type holds it
//! (`PinLayout`). One function of their own, `operating_point`, writes them all, in a body with an `analog` block or
//! without one: the solver evaluates it at an accepted solution only (ABI Annex D), so a Newton iteration pays nothing
//! for them and `terms` reads and writes what it did before. The solver keeps the bytes of the accepted solution for
//! the host. An observable whose value reads an array carrier is not carried: an analog function reads no array pin
//! (ABI §7.3, condition 3), and the host refuses its path by name (`GAPS.md` H20). A `let` no host reads is not carried:
//! a design pays for a variable only when a host reads it, so its functions, its fusion and its code are those of the
//! design with no named `let`.

use piperine_abi::shape::specification::OperatingPointVariableSpecification;
use piperine_ir::{Body, DependencyTarget as Query, ValueType};

use super::{BodyPlan, FunctionPlan, PlanMode, PlanPins, PlanShape, PlanSource, PlanTarget, PlanTerm, ReadSet};
use crate::pin::PinLayout;

impl BodyPlan {
    /// Whether observable `k` of `body` is an operating-point variable of its shape: a host asked for it and it can be one.
    pub fn carries_observable(body: Body<'_>, k: usize) -> bool {
        body.observables().get(k).is_some_and(|observable| observable.observed) && Self::can_carry_observable(body, k)
    }

    /// Whether observable `k` of `body` can be an operating-point variable: its value has a pin layout and reads no array
    /// carrier.
    pub fn can_carry_observable(body: Body<'_>, k: usize) -> bool {
        let Some(observable) = body.observables().get(k) else { return false };
        PinLayout::in_ir(body.ir(), body.ir().expression_type(observable.expression)).is_some() && !Self::observable_reads_an_array(body, k)
    }

    /// Whether the value of observable `k` of `body` reads a carrier that holds an array (an array of carriers, `count`, or one
    /// carrier of an array type), which no analog function reads.
    pub fn observable_reads_an_array(body: Body<'_>, k: usize) -> bool {
        let set = ReadSet::target(body, Query::Observable(k as u32));
        set.0.iter().any(|source| match source {
            PlanSource::Carrier(c) | PlanSource::CarrierPrevious(c) | PlanSource::CarrierChanged(c) | PlanSource::Others(c) | PlanSource::Whole(c) | PlanSource::Element(c, _, _) => {
                body.carriers().get(*c as usize).is_some_and(|carrier| carrier.count.is_some() || matches!(carrier.value_type, ValueType::Array(..)))
            }
            _ => false,
        })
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

    /// The function `operating_point`, when the body carries an observable: it reads what each value reads and writes
    /// every operating-point variable, with no partial (nothing differentiates an operating-point variable).
    pub(crate) fn operating_point_function(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        let carried = Self::carried_observables(body);
        if carried.is_empty() {
            return;
        }
        let mut all = ReadSet::default();
        for k in &carried {
            all.union(&ReadSet::target(body, Query::Observable(*k)));
        }
        let writes = carried.iter().map(|k| (PlanTarget::OperatingPointVariable(*k), None)).collect();
        let plan = Self::function(PlanMode::OperatingPoint, &all, writes);
        Self::declare(s, pins, terms, body, "operating_point", &Self::origin_text(body.origin()), &plan);
        functions.push(plan);
    }
}
