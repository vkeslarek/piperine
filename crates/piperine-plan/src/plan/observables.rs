//! The operating-point variables of a body (§21 rule 5, ABI §6.5; SM-03): one `F64` row per observable `let`
//! (`Body::observables`) of a body with an `analog` block whose value is an `f64`, named by the `let`. The `terms`
//! function writes each at every evaluation, its value where the block ends; the solver keeps the bytes of the
//! accepted solution for the host.

use piperine_abi::layout::F64;
use piperine_abi::shape::specification::OperatingPointVariableSpecification;
use piperine_ir::{Body, DependencyTarget as Query, ValueType};

use super::{BodyPlan, PlanShape, ReadSet};

impl BodyPlan {
    /// Whether observable `k` of `body` is an operating-point variable of its shape: the body has an `analog` block,
    /// whose evaluation writes it, and the value is an `f64`.
    pub fn carries_observable(body: Body<'_>, k: usize) -> bool {
        body.analog().is_some() && body.observables().get(k).is_some_and(|observable| *body.ir().expression_type(observable.expression) == ValueType::F64)
    }

    /// The observables of `body` its shape carries, by index.
    pub(crate) fn carried_observables(body: Body<'_>) -> Vec<u32> {
        (0..body.observables().len()).filter(|k| Self::carries_observable(body, *k)).map(|k| k as u32).collect()
    }

    /// One `F64` operating-point variable per carried observable, named by its `let`.
    pub(crate) fn operating_point_variables(s: &mut PlanShape, body: Body<'_>) {
        for k in Self::carried_observables(body) {
            let observable = &body.observables()[k as usize];
            let at = Self::origin_text(&observable.origin);
            s.operating_point_variable(k, OperatingPointVariableSpecification::new(&observable.name, &F64).origin(&at));
        }
    }

    /// What the value of each carried observable reads, in the order of `carried_observables`.
    pub(crate) fn observable_sets(body: Body<'_>) -> Vec<(u32, ReadSet)> {
        Self::carried_observables(body).into_iter().map(|k| (k, ReadSet::target(body, Query::Observable(k)))).collect()
    }
}
