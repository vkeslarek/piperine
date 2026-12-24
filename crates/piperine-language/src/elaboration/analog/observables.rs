//! The named `let`s of a body the host reads by path (§21 rule 5): a `let` at the top level of
//! the body or of an `analog` block, of a type with `Repr`, listed in the body's table with the
//! expression that holds its value at the accepted solution. The IR table keeps one entry per name,
//! with its last binding, and leaves out an `analog` `let` that shadows a param, a port, a signal or
//! a body `let` (D-14). An explicit node (§6 rule 19), which the body has no node for, is listed with them under the name of its
//! signal, so a host reads it as it reads any node.

use super::AnalogLowering;
use super::explicit_nodes::ExplicitNode;
use piperine_ir::{BodyId, Expression, Observable, ObservableScope, StatementId as LoweredStmt, UnlistedObservable, UnlistedPlacement, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::ValueLowering;
use std::collections::BTreeSet;

use crate::types::{Callee, CheckedType, ImplTarget};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, LanguageItem};

/// The operating-point variables of a body that are no `let` of an `analog` block, and the body `let`s left out of them.
#[derive(Default)]
pub(in crate::elaboration) struct BodyLets {
    /// The variables listed: the body's `let`s, and what a host asked an operator for.
    pub(in crate::elaboration) listed: Vec<Observable>,
    /// The body `let`s left out, each with what its value places.
    pub(in crate::elaboration) unlisted: Vec<UnlistedObservable>,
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
        // a `let` of an operator is read under the operator's path
        let name = format!("{}{name}", self.state.structure.frames[scope.values.frame].prefix);
        let origin = self.state.locator.declaration(binding);
        let expression = self.emit(Expression::Local(local), value_type, origin.clone());
        scope.analog.observables.push(Observable { name, scope: ObservableScope::Analog, expression, origin, observed: false, shadowed: false });
    }

    /// Lists the explicit node `node`, held in its `analog` block, its potential held by `expression`.
    pub(super) fn note_explicit_node(&mut self, scope: &mut ElaboratorScope, node: &ExplicitNode, expression: piperine_ir::ExpressionId) {
        if self.lists_explicit_node(node) {
            let observable = self.observable_of_node(node, expression);
            scope.analog.observables.extend(observable);
        }
    }

    /// The variable the explicit node `node` is to the host, its potential held by `expression`; `None` after a diagnostic.
    fn observable_of_node(&mut self, node: &ExplicitNode, expression: piperine_ir::ExpressionId) -> Option<Observable> {
        let name = self.name_of_node(node);
        let Some(nature) = self.nature_of_explicit_node(node) else {
            self.unexplained(&format!("the signal `{name}` has no nature and nothing says why"));
            return None;
        };
        Some(Observable { name, scope: ObservableScope::Signal(nature), expression, origin: self.origin_of_value(node.key), observed: false, shadowed: false })
    }

    /// The name of the explicit node `node` in the body: that of its signal, `q[1]` for an element of an array, under the operator that
    /// declares it (`l.q`).
    fn name_of_node(&self, node: &ExplicitNode) -> String {
        format!("{}{}", self.state.structure.frames[node.frame].prefix, self.name_of_value(node.key))
    }

    /// Whether the body lists the explicit node `node`: its own always, one of an operator when a host asked for it.
    fn lists_explicit_node(&self, node: &ExplicitNode) -> bool {
        node.frame == 0 || self.state.overrides.observes(&self.name_of_node(node))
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

    /// The operating-point variables of the body `module` other than the `let`s of its `analog` blocks, and the names of the body
    /// `let`s left out: the body's own `let`s (`list_body_lets`), then, of each operator of the body (§8.3), the params and the `let`s a
    /// host asked for (`StructuralOverrides::with_observed`), named under the operator (`l.r`). A design no host asks an operator's
    /// item of pays nothing for it.
    ///
    /// They are one root, whose statements run after the `analog` block (`Body::observation`): a `let` the block holds is read
    /// from its local, any other is bound there once, however many read it.
    pub(in crate::elaboration) fn body_observables(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> BodyLets {
        self.state.digital.structure.histories.is_observed = true;
        let mut solution = Self::solution_scope(scope);
        // a variable stands in the body: a local its value binds is one of the body's
        solution.values.locals = std::mem::take(&mut scope.values.locals);
        let bound = scope.analog.bound_body_lets.iter().filter_map(|(binding, local)| scope.values.local_initializers.get(local).map(|value| (*binding, *local, *value)));
        solution.values.named.open_root_over(solution.values.locals.len(), bound);
        let mut lets = BodyLets::default();
        self.list_body_lets(&mut solution, module, &mut lets);
        for frame in 1..self.state.structure.frames.len() {
            if !self.structure().is_operator(frame) || !self.state.overrides.observes_under(&self.state.structure.frames[frame].prefix) {
                continue;
            }
            let operator = self.state.structure.frames[frame].module;
            let entry = self.structure().enter_frame(&mut solution, frame);
            self.list_operator_params(&mut solution, &mut lets);
            self.list_body_lets(&mut solution, operator, &mut lets);
            self.structure().leave_frame(&mut solution, entry);
        }
        lets.observation = solution.values.named.close();
        lets.observation.append(&mut solution.values.pending);
        scope.values.locals = std::mem::take(&mut solution.values.locals);
        self.state.digital.structure.histories.is_observed = false;
        lets
    }

    /// Lists the params of the operator `scope.frame` a host asked for.
    fn list_operator_params(&mut self, scope: &mut ElaboratorScope, lets: &mut BodyLets) {
        for (param, name, checked) in self.structure().observed_params(scope) {
            if !self.checked_has_repr(&checked) {
                continue;
            }
            let origin = self.state.locator.declaration(param);
            let lowered = self.observable_value(scope, &name, &checked, |values, scope| values.structure().lower_operator_param(scope, param, &checked));
            lets.listed.extend(lowered.map(|expression| Observable { name, scope: ObservableScope::Body, expression, origin, observed: false, shadowed: false }));
        }
    }

    /// Lists the `let`s at the top level of the body `module`, the module of the frame `scope.frame`, each lowered where it stands at
    /// the accepted solution (a `limit` is its operand there, §14.7.4), in source order. A `let` whose value places a primitive (`delay`,
    /// `ddt`, `convolve`) or a module with a result, and any `let` of an operator, is listed for a host that asks for it alone: it
    /// reads the site or the instance the body holds, and a design no host asks it of keeps its code as it is. One left out is named
    /// (`UnlistedObservable`, with what it places). A value of a type with `Repr` only: a closure, a module, an event or a string is no
    /// operating-point variable.
    fn list_body_lets(&mut self, scope: &mut ElaboratorScope, module: DeclarationId, lets: &mut BodyLets) {
        let declared = self.state.design.declaration_data(module).children.clone();
        let design = self.state.design;
        let bindings: Vec<DeclarationId> = declared
            .iter()
            .filter_map(|item| match &design.declaration_data(*item).kind {
                DeclarationKind::Let(item) => Some(design.names_defined_by(item.pattern)),
                _ => None,
            })
            .flatten()
            .map(|(_, binding)| binding)
            .collect();
        let prefix = self.state.structure.frames[scope.values.frame].prefix.clone();
        for child in bindings {
            // §21 rule 5 lists a top-level, named `let` of a type with `Repr`, and no other: a generated `let`, a type with no `Repr`
            // (a placement of a module with no result among them: its path names the instance) and a binding with no name are no
            // operating-point variable, and a host path to one names nothing, `E0801`; these are the rule's own exclusions, not skips
            let Some(value) = self.listed_body_let(child) else { continue };
            let Some(checked) = self.typed_local(child).filter(|checked| self.checked_has_repr(checked)) else { continue };
            let Some(name) = self.state.design.declaration_data(child).name.as_ref().map(|name| format!("{prefix}{}", name.text)) else { continue };
            let origin = self.state.locator.declaration(child);
            if !self.state.overrides.observes(&name) {
                if scope.values.frame != 0 {
                    continue;
                }
                if let Some(placement) = self.placement_in(value) {
                    lets.unlisted.push(UnlistedObservable { name, placement, origin });
                    continue;
                }
            }
            let read = origin.clone();
            let expression = self.observable_value(scope, &name, &checked, |values, scope| values.lower_body_binding(scope, child, read));
            lets.listed.extend(expression.map(|expression| Observable { name, scope: ObservableScope::Body, expression, origin, observed: false, shadowed: false }));
        }
        self.list_explicit_nodes(scope, lets);
    }

    /// Lists the explicit nodes of the frame `scope.frame`, each read by its name as the node it is written as (§6 rule 19); one held in
    /// its `analog` block was noted there. One of an operator is listed for a host that asks for it, as a `let` of it is.
    fn list_explicit_nodes(&mut self, scope: &mut ElaboratorScope, lets: &mut BodyLets) {
        let nodes: Vec<ExplicitNode> = self.state.digital.structure.explicit_nodes.of_frame(scope.values.frame).cloned().collect();
        for node in nodes.into_iter().filter(|node| self.lists_explicit_node(node)).collect::<Vec<_>>() {
            let (name, value) = (self.name_of_node(&node), node.signal.value);
            let read = self.expression_origin(value);
            let expression = self.within_element(scope, &node, |analog, scope| analog.observable_value(scope, &name, &CheckedType::F64, |values, scope| values.lower_named_value(scope, node.key, value, read)));
            lets.listed.extend(expression.and_then(|expression| self.observable_of_node(&node, expression)));
        }
    }

    /// The value of the variable `name`, checked as `checked` (a type with `Repr`) and lowered with `lower` in the root `scope` has open:
    /// a read of the local that holds it, or its value where no local does; `None` after a diagnostic, never silently. A type with
    /// `Repr` has a stored value type and lowers to an IR type with `Repr` (the IR's types mirror the checked ones), so a miss of either
    /// is a broken invariant, `P0004`; a lowering that gives no value is explained by a diagnostic of the run, here or at an
    /// earlier read of the same value, and one that is not is `P0004` too.
    fn observable_value(&mut self, scope: &mut ElaboratorScope, name: &str, checked: &CheckedType, lower: impl FnOnce(&mut ValueLowering<'_, '_, '_>, &mut ElaboratorScope) -> Option<piperine_ir::ExpressionId>) -> Option<piperine_ir::ExpressionId> {
        if self.values().held_value_type(checked).is_none() {
            self.internal_error(&format!("the body `let` `{name}` has a type with `Repr` and no stored value type"));
            return None;
        }
        let Some(expression) = lower(&mut self.values(), scope) else {
            self.unexplained(&format!("the body `let` `{name}` lowered to no value and reported nothing"));
            return None;
        };
        if !Self::has_repr(&self.type_of(expression)) {
            self.internal_error(&format!("the body `let` `{name}` has a type with `Repr` and lowered to a value with none"));
            return None;
        }
        Some(expression)
    }

    /// What `expression`, or an expression inside it, places: the first module (by the order of the walk) when it places one, whose
    /// placement is inlined; else a primitive when it calls one that adds a site, such as `noise` or `ddt`, or a function that reaches the past of a carrier; `None` when it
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
            None => calls.iter().any(|callee| self.makes_a_site(*callee)).then_some(UnlistedPlacement::Primitive),
        }
    }

    /// Whether a call of `callee` adds a site of the solver: a core module, or a function over a carrier, itself or in a function.
    fn makes_a_site(&self, callee: Callee) -> bool {
        match callee {
            Callee::Core(item) => item.is_core_module() || item.reads_a_carrier(),
            Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function } => {
                let reach = self.function_reach(function);
                reach.reads_history || reach.limits
            }
            _ => false,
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

    /// What `child` is computed from when it is a `let` written at the top level of its module and not generated. A `let` bound to a
    /// placement of a module with a result (`let l = Load(d);`) is one: its value is the result of that instance.
    fn listed_body_let(&mut self, child: DeclarationId) -> Option<crate::pom::BodyExpressionId> {
        let value = self.body_let_source(child)?;
        let parent = self.state.design.declaration_data(child).parent?;
        let DeclarationKind::Let(_) = &self.state.design.declaration_data(parent).kind else { return None };
        let generated = self.state.design.declaration_data(parent).parent.is_some_and(|owner| self.state.structure.generated.of(owner).is_some());
        (!generated).then_some(value)
    }

    /// Names on the built `body` the `let`s that are not listed because their value places a primitive or a module and no host asked for
    /// them.
    pub(in crate::elaboration) fn list_unlisted(&mut self, body: BodyId, unlisted: Vec<UnlistedObservable>) {
        for UnlistedObservable { name, placement, origin } in unlisted {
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
