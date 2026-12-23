//! The code of one iteration of a generation (Part III §8.2.7): the names of its loops stand for their constants in the bindings and in
//! the scope of what is lowered.

use piperine_ir::TypeConstant;

use super::{Elaboration, ElaboratorScope};
use crate::elaboration::constants::Bindings;
use crate::elaboration::structure::generation::Iteration;
use crate::types::CheckedType;

impl Elaboration<'_, '_> {
    /// Binds in `bindings` what `iteration` fixes: the names of its loops, and each `for` itself to the ordinal of the iteration in it,
    /// which tells a reader inside the loop from one that sees its array (`constants/evaluator/generated.rs`).
    pub(in crate::elaboration) fn bind_iteration(&self, bindings: &mut Bindings, iteration: &Iteration) {
        for (name, value) in &iteration.values {
            self.bind_param(bindings, *name, *value);
        }
        for (generation, ordinal) in &iteration.ordinals {
            bindings.bind(*generation, TypeConstant::Integer(i128::from(*ordinal)));
        }
    }

    /// Makes `scope` the code of `iteration`: its names stand for their constants and its ordinals name the element of each generated
    /// item.
    pub(in crate::elaboration) fn enter_iteration(&self, scope: &mut ElaboratorScope, iteration: &Iteration) {
        self.bind_iteration(&mut scope.values.unrolled, iteration);
        for (name, value) in &iteration.values {
            if let TypeConstant::Integer(index) = value
                && self.typed_local(*name) == Some(CheckedType::Str)
                && let Some(text) = self.state.constants.remembered_text(*index)
            {
                scope.digital.texts.insert(*name, text.to_string());
            }
        }
        scope.digital.ordinals = iteration.ordinals.clone();
    }

    /// Leaves the code of `iteration`, which [`Self::enter_iteration`] entered.
    pub(in crate::elaboration) fn leave_iteration(scope: &mut ElaboratorScope, iteration: &Iteration) {
        for (name, _) in &iteration.values {
            scope.values.unrolled.unbind(*name);
            scope.digital.texts.remove(name);
        }
        for (generation, _) in &iteration.ordinals {
            scope.values.unrolled.unbind(*generation);
        }
        scope.digital.ordinals.clear();
    }
}
