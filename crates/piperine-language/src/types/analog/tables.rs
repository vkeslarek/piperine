//! The state of analog behaviour: the value each binding stands for.

use crate::pom::{BodyExpressionId, DeclarationId, Design};
use crate::types::stage::BindingValues;

use super::AnalogTyping;

/// What checking analog behaviour (§14) keeps: the expression each binding of the design stands for.
pub(in crate::types) struct AnalogTables {
    /// The expression each binding stands for: a `let`, a pattern of an `if let`, a `match` arm.
    bindings: BindingValues,
}

impl AnalogTables {
    /// The empty state of a check of `design`.
    pub(in crate::types) fn new(design: &Design) -> Self {
        AnalogTables { bindings: BindingValues::new(design) }
    }

    /// The expression each binding of the design stands for (`types/stage/bindings.rs`).
    pub(in crate::types) fn bindings(&self) -> &BindingValues {
        &self.bindings
    }
}

impl AnalogTyping<'_, '_> {
    /// The expression a `let` or a pattern binding stands for.
    pub(in crate::types) fn binding_initial_value(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        self.state.analog.bindings.value_of(binding)
    }
}
