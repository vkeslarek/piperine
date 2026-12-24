//! The instances of generic functions the evaluator ran (§3.8.3). A call in a const position (the value of a param, a `const`) is
//! evaluated and never lowered, so what its definition deferred to the instantiation is held for the instances named here.

use std::cell::RefCell;

use crate::pom::DeclarationId;
use crate::stack::Stack;
use super::{ConstTerm, GenericValue, Substitution, Types};

/// A generic function the evaluator ran and what its parameters stood for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EvaluatedInstance {
    /// The function.
    pub(crate) function: DeclarationId,
    /// What its parameters, those of its `impl` or its trait among them, were replaced by.
    pub(crate) substitution: Substitution,
}

/// The instances the evaluators of one check and of the runs over it met, each once, in the order met.
#[derive(Debug, Clone, Default)]
pub(super) struct EvaluatedInstances {
    /// The instances.
    met: RefCell<Vec<EvaluatedInstance>>,
}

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
    fn note_instance(&self, function: DeclarationId, substitution: &Substitution) {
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
    fn is_an_argument(value: &GenericValue) -> bool {
        match value {
            GenericValue::Type(given) => !given.has_param(),
            GenericValue::Const(term) => matches!(term, ConstTerm::Value(_) | ConstTerm::Bool(_)),
            GenericValue::Function(_) | GenericValue::Closure(_) => true,
        }
    }
}
