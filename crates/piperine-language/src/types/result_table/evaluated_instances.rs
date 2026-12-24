//! The `Types` methods of `types::evaluated_instances`.

use crate::pom::DeclarationId;
use crate::stack::Stack;
use crate::types::{ConstTerm, GenericValue, Substitution, Types};
use crate::types::evaluated_instances::*;

impl Types<'_> {
    /// Notes that the evaluator runs `function` under `substitution`, when its definition deferred something to its instances. One
    /// run while a parameter still stands for a parameter is no instance. A type argument nests as deep as the chain of instances, so
    /// the walks over it have a stack of their own.
    pub(crate) fn note_evaluated(&self, function: DeclarationId, substitution: &Substitution) {
        if !self.obligations(function).is_empty() {
            Stack::wide(|| self.note_instance(function, substitution));
        }
    }

    /// [`Self::note_evaluated`] of a function that deferred something.
    pub(in crate::types) fn note_instance(&self, function: DeclarationId, substitution: &Substitution) {
        if !substitution.entries().all(|(_, value)| Self::is_an_argument(value)) {
            return;
        }
        let instance = EvaluatedInstance { function, substitution: substitution.clone() };
        let mut met = self.evaluated_instances.met.borrow_mut();
        if !met.contains(&instance) {
            met.push(instance);
        }
    }

    /// The instance the evaluator met after `earlier` others; `None` past the last.
    pub(crate) fn evaluated_instance(&self, earlier: usize) -> Option<EvaluatedInstance> {
        self.evaluated_instances.met.borrow().get(earlier).cloned()
    }

    /// Whether `value` has no parameter left in it.
    pub(in crate::types) fn is_an_argument(value: &GenericValue) -> bool {
        match value {
            GenericValue::Type(given) => !given.has_param(),
            GenericValue::Const(term) => matches!(term, ConstTerm::Value(_) | ConstTerm::Bool(_)),
            GenericValue::Function(_) | GenericValue::Closure(_) => true,
        }
    }
}
