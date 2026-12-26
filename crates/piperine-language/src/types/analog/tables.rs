//! The state of analog behaviour: the value each binding stands for.

use crate::pom::{BodyExpressionId, BodyFieldInitializer, DeclarationId, Design};
use crate::types::stage::BindingValues;

use super::AnalogTyping;

/// What checking analog behaviour (§14) keeps: the expression each binding of the design stands for.
pub(in crate::types) struct AnalogTables {
    /// The expression each binding stands for: a `let`, a pattern of an `if let`, a `match` arm.
    bindings: BindingValues,
    /// The `analog` blocks typed, whose discarded values are judged once every declaration is (`discarded_values.rs`).
    blocks: Vec<DeclarationId>,
}

impl AnalogTables {
    /// The empty state of a check of `design`.
    pub(in crate::types) fn new(design: &Design) -> Self {
        AnalogTables { bindings: BindingValues::new(design), blocks: Vec::new() }
    }

    /// Notes what the template `expr`, one the type of its head decides, gives the params of `module`.
    pub(in crate::types) fn note_template(&mut self, design: &Design, module: DeclarationId, expr: BodyExpressionId, fields: &[BodyFieldInitializer]) {
        self.bindings.place_fields(design, module, expr, fields);
    }

    /// Notes that the `analog` block `behavior` is typed.
    pub(in crate::types) fn note_block(&mut self, behavior: DeclarationId) {
        self.blocks.push(behavior);
    }

    /// The `analog` blocks typed so far, taken.
    pub(in crate::types) fn take_blocks(&mut self) -> Vec<DeclarationId> {
        std::mem::take(&mut self.blocks)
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
