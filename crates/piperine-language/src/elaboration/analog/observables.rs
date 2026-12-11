//! The named `let`s of a body the host reads by path (§21 rule 5): a `let` at the top level of
//! the body or of an `analog` block, of a type with `Repr`, listed in the body's table with the
//! expression that holds its value at the accepted solution. The IR table keeps one entry per name,
//! with its last binding, and leaves out an `analog` `let` that shadows a param, a port, a signal or
//! a body `let` (D-14).

use super::AnalogLowering;
use piperine_ir::{BodyId, Expression, Observable, ObservableScope, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use std::collections::BTreeSet;

use crate::types::{Callee, CheckedType};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind};

impl AnalogLowering<'_, '_, '_> {
    /// The initializers of the `let`s among `statements`, the statements of an `analog` block.
    pub(in crate::elaboration) fn top_level_initializers(&self, statements: &[BodyStatementId]) -> BTreeSet<BodyExpressionId> {
        let initializers = statements.iter().filter_map(|statement| match &self.state.design.statement_node(*statement).kind {
            BodyStatementKind::Let { initial_value, .. } => *initial_value,
            _ => None,
        });
        initializers.collect()
    }

    /// Notes the `let` `binding`, held by `local`, as an observable when it sits at the top level of an
    /// `analog` block: not in a nested block, an arm, a loop or an inlined call.
    pub(in crate::elaboration) fn note_observable(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, local: u32, initializer: BodyExpressionId) {
        let top_level = scope.analog.in_analog_block && scope.analog.top_level_initializers.contains(&initializer);
        let Some(name) = self.state.design.declaration_data(binding).name.as_ref().map(|name| name.text.clone()) else { return };
        let value_type = scope.values.locals[local as usize].value_type.clone();
        if !top_level || !Self::has_repr(&value_type) {
            return;
        }
        let origin = self.state.locator.declaration(binding);
        let expression = self.emit(Expression::Local(local), value_type, origin.clone());
        scope.analog.observables.push(Observable { name, scope: ObservableScope::Analog, expression, origin, observed: false });
    }

    /// Whether a value of `value_type` has a `Repr`: a number, a `bool`, an integer, and an array, a tuple, an `Option`, a
    /// struct or an enum of them. A function, `()` and the types that exist only while elaborating have none.
    fn has_repr(value_type: &ValueType) -> bool {
        match value_type {
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::Bool | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::Struct(_) | ValueType::Enum(_) => true,
            ValueType::Array(element, _) | ValueType::Option(element) => Self::has_repr(element),
            ValueType::Tuple(parts) => parts.iter().all(Self::has_repr),
            ValueType::Fn(..) | ValueType::Unit => false,
        }
    }

    /// The `let`s at the top level of the body `module`, each lowered where it stands at the accepted solution (a `limit` is its
    /// operand there, §14.7.4), as the observables of the body, in source order.
    pub(in crate::elaboration) fn body_observables(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> Vec<Observable> {
        let lets = self.state.design.declaration_data(module).children.clone();
        let bindings: Vec<DeclarationId> = lets.iter().flat_map(|declared| self.state.design.declaration_data(*declared).children.clone()).collect();
        let mut listed = Vec::new();
        for child in bindings {
            let Some(value) = self.listed_body_let(child) else { continue };
            // a `let` that places a core module (a `ddt`, a `delay`) makes a site where it stands: it is listed by its reads
            if self.places_a_module(value) {
                continue;
            }
            // a value of a type with `Repr` only: a closure, a module, an event, a string is no operating-point variable
            if !self.typed_local(child).is_some_and(|checked| Self::checked_has_repr(&checked)) {
                continue;
            }
            let mut standalone = Self::standalone_scope(scope);
            standalone.analog.at_solution = true;
            standalone.analog.value_input = true;
            let Some(expression) = self.values().lower_expression(&mut standalone, value) else { continue };
            if !Self::has_repr(&self.type_of(expression)) {
                continue;
            }
            let Some(name) = self.state.design.declaration_data(child).name.as_ref().map(|name| name.text.clone()) else { continue };
            listed.push(Observable { name, scope: ObservableScope::Body, expression, origin: self.state.locator.declaration(child), observed: false });
        }
        listed
    }

    /// Whether a value of the checked type `checked` has a `Repr`: a number, a `bool`, an integer, a unit enum, a struct, and
    /// an array, a tuple or an `Option` of them.
    fn checked_has_repr(checked: &CheckedType) -> bool {
        match checked {
            CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::Enum(_) | CheckedType::Struct(_) => true,
            CheckedType::Array(element, _) | CheckedType::Option(element) => Self::checked_has_repr(element),
            CheckedType::Tuple(parts) => parts.iter().all(Self::checked_has_repr),
            _ => false,
        }
    }

    /// Whether `expression` or an expression inside it is a call of something that is no function: a module, whose
    /// lowering adds a site or an instance to the body.
    fn places_a_module(&self, expression: BodyExpressionId) -> bool {
        let mut inside = vec![expression];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut inside);
        inside.into_iter().any(|node| matches!(self.state.design.expression_node(node).kind, BodyExpressionKind::Call { .. }) && !matches!(self.state.types.callee(node), Some(Callee::Function(_))))
    }

    /// The value of `child` when it is a `let` written at the top level of its module, not generated and not a placement.
    fn listed_body_let(&mut self, child: DeclarationId) -> Option<crate::pom::BodyExpressionId> {
        let value = self.body_let_value(child)?;
        let parent = self.state.design.declaration_data(child).parent?;
        let DeclarationKind::Let(_) = &self.state.design.declaration_data(parent).kind else { return None };
        let generated = self.state.design.declaration_data(parent).parent.is_some_and(|owner| self.state.structure.generated.of(owner).is_some());
        let peeled = self.peel_parentheses(value);
        let placement = matches!(self.state.design.expression_node(peeled).kind, BodyExpressionKind::Call { .. }) && self.structure().result_callee(peeled).is_some();
        (!generated && !placement).then_some(value)
    }

    /// Lists `observables` on the built `body`, the body's `let`s first so that an `analog` `let` of their name is the shadowing one.
    pub(in crate::elaboration) fn list_observables(&mut self, body: BodyId, observables: Vec<Observable>) {
        for observable in observables {
            let listed = self.state.builder.observable(body, observable);
            self.built(listed);
        }
    }
}
