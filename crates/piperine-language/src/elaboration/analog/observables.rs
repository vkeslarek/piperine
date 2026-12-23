//! The named `let`s of a body the host reads by path (§21 rule 5): a `let` at the top level of
//! the body or of an `analog` block, of a type with `Repr`, listed in the body's table with the
//! expression that holds its value at the accepted solution. The IR table keeps one entry per name,
//! with its last binding, and leaves out an `analog` `let` that shadows a param, a port, a signal or
//! a body `let` (D-14).

use super::AnalogLowering;
use piperine_ir::{BodyId, Expression, Observable, ObservableScope, StatementId as LoweredStmt, UnlistedPlacement, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use std::collections::BTreeSet;

use crate::types::{Callee, CheckedType, ImplTarget};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, LanguageItem};

/// A named `let` of a body that is no operating-point variable: its name, what its value places, where it is written.
type UnlistedLet = (String, UnlistedPlacement, piperine_ir::IrOrigin);

/// The named `let`s of a body (§21 rule 5).
pub(in crate::elaboration) struct BodyObservables {
    /// The operating-point variables, in source order.
    pub(in crate::elaboration) listed: Vec<Observable>,
    /// The `let`s whose value places a primitive or a module.
    pub(in crate::elaboration) unlisted: Vec<UnlistedLet>,
    /// The statements that bind what the listed ones read and no `analog` statement binds.
    pub(in crate::elaboration) observation: Vec<LoweredStmt>,
}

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
        if !top_level || !Self::has_repr(&value_type) || !self.typed_local(binding).is_some_and(|checked| self.checked_has_repr(&checked)) {
            return;
        }
        let origin = self.state.locator.declaration(binding);
        let expression = self.emit(Expression::Local(local), value_type, origin.clone());
        scope.analog.observables.push(Observable { name, scope: ObservableScope::Analog, expression, origin, observed: false, shadowed: false });
    }

    /// Whether a value of `value_type` has a `Repr`: a number, a `bool`, an integer, and an array, a tuple, an `Option`, a
    /// struct or an enum of them. A function, `()` and the types that exist only while elaborating have none.
    fn has_repr(value_type: &ValueType) -> bool {
        match value_type {
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::Bool | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::Struct(_) | ValueType::Enum(_) => true,
            ValueType::Array(element, _) => Self::has_repr(element),
            ValueType::Tuple(parts) => parts.iter().all(Self::has_repr),
            ValueType::Fn(..) | ValueType::Unit | ValueType::Text => false,
        }
    }

    /// The `let`s at the top level of the body `module`, each lowered where it stands at the accepted solution (a `limit` is its
    /// operand there, §14.7.4), as the observables of the body, in source order, and the names of the ones left out because their value
    /// places a primitive (`delay`, `ddt`, `convolve`) or a module with a result: listing one would lower the placement again, a site
    /// added to every design that never reads it or a second inlined copy, so the host that names it is refused by name
    /// (`UnlistedObservable`, with what it places). A value of a type with `Repr` only: a closure, a module, an event or a string is no
    /// operating-point variable.
    ///
    /// They are one root, whose statements run after the `analog` block (`Body::observation`): a `let` the block holds is read
    /// from its local, any other is bound there once, however many read it.
    pub(in crate::elaboration) fn body_observables(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> BodyObservables {
        let mut solution = Self::solution_scope(scope);
        // a variable stands in the body: a local its value binds is one of the body's
        solution.values.locals = std::mem::take(&mut scope.values.locals);
        let bound = scope.analog.bound_body_lets.iter().filter_map(|(binding, local)| scope.values.local_initializers.get(local).map(|value| (*binding, *local, *value)));
        solution.values.named.open_root_over(solution.values.locals.len(), bound);
        let (listed, unlisted) = self.lower_body_observables(&mut solution, module);
        let mut observation = solution.values.named.close();
        observation.append(&mut solution.values.pending);
        scope.values.locals = std::mem::take(&mut solution.values.locals);
        BodyObservables { listed, unlisted, observation }
    }

    /// The `let`s [`Self::body_observables`] lists and those it names, each value lowered in the root `solution` has open.
    fn lower_body_observables(&mut self, solution: &mut ElaboratorScope, module: DeclarationId) -> (Vec<Observable>, Vec<UnlistedLet>) {
        let lets = self.state.design.declaration_data(module).children.clone();
        let bindings: Vec<DeclarationId> = lets.iter().flat_map(|declared| self.state.design.declaration_data(*declared).children.clone()).collect();
        let mut listed = Vec::new();
        let mut unlisted = Vec::new();
        for child in bindings {
            // §21 rule 5 lists a top-level, named `let` of a type with `Repr`, and no other: a generated `let`, a type with no `Repr`
            // (a placement of a module with no result among them: its path names the instance) and a binding with no name are no
            // operating-point variable, and a host path to one names nothing, `E0801`; these are the rule's own exclusions, not skips
            let Some(value) = self.listed_body_let(child) else { continue };
            let Some(checked) = self.typed_local(child).filter(|checked| self.checked_has_repr(checked)) else { continue };
            let Some(name) = self.state.design.declaration_data(child).name.as_ref().map(|name| name.text.clone()) else { continue };
            let origin = self.state.locator.declaration(child);
            // a `let` that places a core module (a `ddt`, a `delay`) makes a site where it stands, and one that places a module inlines
            // it where it stands: it is named, with what it places, not listed
            if let Some(placement) = self.placement_in(value) {
                unlisted.push((name, placement, origin));
                continue;
            }
            if let Some(expression) = self.observable_value(solution, &name, (child, value), &checked) {
                listed.push(Observable { name, scope: ObservableScope::Body, expression, origin, observed: false, shadowed: false });
            }
        }
        (listed, unlisted)
    }

    /// The value of the body `let` `binding`, named `name`, written `value` and checked as `checked` (a type with `Repr`): a read of the
    /// local that holds it, or its value where no local does; `None` after a diagnostic, never silently. A type with `Repr` has a stored
    /// value type and lowers to an IR type with `Repr` (the IR's types mirror the checked ones), so a miss of either is a broken
    /// invariant, `P0004`; a lowering that gives no value has reported why, and one that has not is `P0004` too.
    fn observable_value(&mut self, solution: &mut ElaboratorScope, name: &str, (binding, value): (DeclarationId, BodyExpressionId), checked: &CheckedType) -> Option<piperine_ir::ExpressionId> {
        if self.value_type(checked).is_none() {
            self.internal_error(&format!("the body `let` `{name}` has a type with `Repr` and no stored value type"));
            return None;
        }
        let reported = self.state.diagnostics.len();
        let origin = self.state.locator.declaration(binding);
        let Some(expression) = self.values().lower_named_value(solution, binding, value, origin) else {
            if self.state.diagnostics.len() == reported {
                self.internal_error(&format!("the body `let` `{name}` lowered to no value and reported nothing"));
            }
            return None;
        };
        if !Self::has_repr(&self.type_of(expression)) {
            self.internal_error(&format!("the body `let` `{name}` has a type with `Repr` and lowered to a value with none"));
            return None;
        }
        Some(expression)
    }

    /// What `expression`, or an expression inside it, places: the first module (by the order of the walk) when it places one, whose
    /// placement is inlined; else a primitive when it calls a core module such as `ddt` or `delay`, which adds a site; `None` when it
    /// places neither.
    fn placement_in(&self, expression: BodyExpressionId) -> Option<UnlistedPlacement> {
        let mut inside = vec![expression];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut inside);
        let calls: Vec<Callee> = inside.into_iter().filter(|node| matches!(self.state.design.expression_node(*node).kind, BodyExpressionKind::Call { .. })).filter_map(|node| self.state.types.callee(node)).collect();
        let module = calls.iter().find_map(|callee| match callee {
            Callee::Module(declaration) => Some(self.state.design.declaration_data(*declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone())),
            _ => None,
        });
        match module {
            Some(name) => Some(UnlistedPlacement::Module(name)),
            None => calls.iter().any(|callee| matches!(callee, Callee::Core(item) if item.is_core_module())).then_some(UnlistedPlacement::Primitive),
        }
    }

    /// Whether a value of the checked type `checked` has a `Repr`: a number, a `bool`, an integer, a struct or an enum that derives
    /// `Repr` or writes `impl Repr`, and an array, a tuple or an `Option` of them.
    fn checked_has_repr(&self, checked: &CheckedType) -> bool {
        match checked {
            CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) => true,
            CheckedType::Enum(nominal) | CheckedType::Struct(nominal) => self.declares_repr(nominal.declaration) && nominal.arguments.iter().all(|argument| match argument {
                crate::types::GenericValue::Type(held) => self.checked_has_repr(held),
                _ => true,
            }),
            CheckedType::Array(element, _) => self.checked_has_repr(element),
            CheckedType::Tuple(parts) => parts.iter().all(|part| self.checked_has_repr(part)),
            _ => false,
        }
    }

    /// Whether the struct or enum `declaration` derives `Repr` or has an `impl Repr` (§2): one that does neither does not cross
    /// the ABI, so its value is no operating-point variable (§21 rule 5).
    fn declares_repr(&self, declaration: DeclarationId) -> bool {
        let written = self.state.impls.impls().iter().any(|entry| entry.language_trait == Some(LanguageItem::Repr) && matches!(entry.target, ImplTarget::Declared(target) if target == declaration));
        written || self.state.types.derives(declaration, LanguageItem::Repr)
    }

    /// The value of `child` when it is a `let` written at the top level of its module and not generated. A `let` bound to a
    /// placement of a module with a result (`let l = Load(d);`) is one: its value places that module, so `placement_in` names it
    /// unlisted, and the host's path to it is refused by name (L104), as `let viaload = 2.0 * Load(d);` is.
    fn listed_body_let(&mut self, child: DeclarationId) -> Option<crate::pom::BodyExpressionId> {
        let value = self.body_let_value(child)?;
        let parent = self.state.design.declaration_data(child).parent?;
        let DeclarationKind::Let(_) = &self.state.design.declaration_data(parent).kind else { return None };
        let generated = self.state.design.declaration_data(parent).parent.is_some_and(|owner| self.state.structure.generated.of(owner).is_some());
        (!generated).then_some(value)
    }

    /// Names on the built `body` the `let`s that are not listed because their value places a primitive or a module.
    pub(in crate::elaboration) fn list_unlisted(&mut self, body: BodyId, unlisted: Vec<UnlistedLet>) {
        for (name, placement, origin) in unlisted {
            let built = self.state.builder.unlisted_observable(body, name, placement, origin);
            self.built(built);
        }
    }

    /// Lists `observables` on the built `body`, the body's `let`s first so that an `analog` `let` of their name is the shadowing one.
    pub(in crate::elaboration) fn list_observables(&mut self, body: BodyId, observables: Vec<Observable>) {
        for mut observable in observables {
            self.own_each([&mut observable.expression]);
            let listed = self.state.builder.observable(body, observable);
            self.built(listed);
        }
    }
}
