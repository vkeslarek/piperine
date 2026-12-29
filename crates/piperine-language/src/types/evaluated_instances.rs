//! The instances of generic functions the evaluator ran (§3.8.3). A call in a const position (the value of a param, a `const`) is
//! evaluated and never lowered, so what its definition deferred to the instantiation is held for the instances named here.

use std::cell::RefCell;

use crate::pom::DeclarationId;
use super::Substitution;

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
    pub(in crate::types) met: RefCell<Vec<EvaluatedInstance>>,
}
