//! The value a `let` has is the value its source had where the `let` was bound, for every kind of value (§14.2.3, "The unit"):
//! code that stands alone (a `ddx` value, a site input, the value a `let` holds after an assignment) reads a block-local `let` as
//! its source expression, and a source that reads another `let` reads what that `let` held where the first was bound, not what
//! it holds when the read is made. So `let d = m * m; m = m * 10.0;` leaves `d` the `m` it was bound over, whether `d` holds a
//! number, a `limit`, an `Option`, a closure or an aggregate, and a `let` bound again (the next iteration of a loop, a second
//! `let` of the name) binds anew.
//!
//! One mechanism holds it: binding a `let` ([`ValueLowering::bind_source`]) forgets whatever the name held and records the
//! [`BoundEnvironment`] of the point, the values held by the assigned `let`s and the results of the `limit`s; a read of the
//! `let`'s source is made inside that environment ([`ElaboratorScope::enter_environment_of`]).

use super::ValueLowering;
use piperine_ir::ExpressionId as LoweredExpr;
use std::collections::BTreeMap;

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, DesignDiagnostic};
use crate::types::CheckedType;

/// What the `let`s held at one point: the values the assignments left, the `let`s no assignment let be named, the replays of
/// loops, and the results of the `limit`s the `let`s bound.
#[derive(Default)]
pub(in crate::elaboration) struct BoundEnvironment {
    /// The value each assigned `let` held (`ValueScope::assigned_values`).
    pub(in crate::elaboration) assigned_values: BTreeMap<DeclarationId, LoweredExpr>,
    /// The `let`s that could not be named, with the diagnostics a read is refused by (`ValueScope::unreadable`).
    pub(in crate::elaboration) unreadable: BTreeMap<DeclarationId, Vec<DesignDiagnostic>>,
    /// The `let`s that held the replay of a loop (`ValueScope::replay_held`).
    pub(in crate::elaboration) replay_held: BTreeMap<DeclarationId, Vec<DesignDiagnostic>>,
    /// The `let`s bound to the result of a `limit` (`AnalogScope::limit_results`).
    pub(in crate::elaboration) limit_results: BTreeMap<DeclarationId, LoweredExpr>,
}

impl ValueLowering<'_, '_, '_> {
    /// Binds the `let` `binding` to its source `source`: what the name held before is forgotten, and the values the `let`s hold
    /// here are what its source reads from now on.
    pub(in crate::elaboration) fn bind_source(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, source: BodyExpressionId) {
        scope.values.assigned_values.remove(&binding);
        scope.values.unreadable.remove(&binding);
        scope.values.replay_held.remove(&binding);
        scope.analog.limit_results.remove(&binding);
        scope.values.let_sources.insert(binding, source);
        scope.values.let_environment.insert(binding, std::rc::Rc::new(scope.current_environment()));
    }

    /// Whether `binding` is a `let` of a block in a module body whose value is a function held by a variant: such a value
    /// builds nothing until it is called (§3 rule 6), so the name stands for its source and is read where it is called.
    pub(super) fn holds_function_in_a_module_body(&self, binding: DeclarationId) -> bool {
        let mut held = self.typed_local(binding);
        let mut wrapped = false;
        while let Some(payload) = held.as_ref().and_then(|ty| ty.optional_payload(self.state.design)).cloned() {
            held = Some(payload);
            wrapped = true;
        }
        let parent = self.state.design.declaration_data(binding).parent;
        let in_a_module_body = parent.is_some_and(|owner| matches!(self.state.design.declaration_data(owner).kind, DeclarationKind::Let(_) | DeclarationKind::Module(_)));
        wrapped && matches!(held, Some(CheckedType::Fn(..))) && in_a_module_body && !self.state.types.is_assigned(binding)
    }
}
