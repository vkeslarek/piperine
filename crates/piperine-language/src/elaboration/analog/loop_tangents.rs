//! A `ddx` written inside a loop that stays a loop (§14.2.3, "The unit"): its value is the forward tangent of the locals the
//! loop carries from one iteration to the next. Where the outermost such loop opens, each `f64` local in reach gets a tangent
//! twin for every probe a `ddx` of the loop names, started from the tangent of the value it held before the loop; every
//! `let m = e` of the loop binds `m$tangent = tangent(e)` beside it and every assignment `m = e` writes
//! `m$tangent = tangent(e)` ahead of it, under the same control flow, because they are lowered where the primal statement is.
//! The `ddx` then reads the twins: its argument is lowered over the real locals and differentiated with each local
//! standing for its twin (`Differentiation::of_held`). A local that carries a real value and has no twin is refused
//! by name, never read as constant.

use super::AnalogLowering;
use piperine_ir::{BinaryOp, Differentiation, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Place, Projection, Statement, StatementId as LoweredStmt, Variable};
use std::collections::BTreeMap;

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, DeclarationId};
use crate::refusal::forms::ValueForm;
use crate::types::Callee;

/// The tangent twins of the locals of the loop being lowered against one probe.
pub(in crate::elaboration) struct LoopTangents {
    /// What the tangent is taken against.
    pub(in crate::elaboration) variable: Variable,
    /// The twin local of each local that has one, by the index of the local.
    pub(in crate::elaboration) twins: BTreeMap<u32, u32>,
    /// The `let`s bound before the loop opened: a closure among them captured its values there (§1.5.14).
    pub(in crate::elaboration) outer_lets: std::collections::BTreeSet<DeclarationId>,
}

impl AnalogLowering<'_, '_, '_> {
    /// Opens the twins of the outermost loop that stays a loop, which `body` is the body of: one set for each probe a
    /// `ddx` written in it names. Their starting statements are declared before the statement the loop stands in.
    pub(in crate::elaboration) fn open_loop_tangents(&mut self, scope: &mut ElaboratorScope, body: &BlockNode) {
        if !scope.values.loops.is_empty() || scope.digital.no_locals {
            return;
        }
        for variable in self.ddx_variables_of(scope, body) {
            self.open_twins(scope, variable);
        }
    }

    /// Closes the twins of the loop that has been lowered.
    pub(in crate::elaboration) fn close_loop_tangents(&mut self, scope: &mut ElaboratorScope) {
        scope.values.loop_tangents.clear();
    }

    /// The distinct probes the `ddx` calls written in `body` name, in order.
    fn ddx_variables_of(&mut self, scope: &mut ElaboratorScope, body: &BlockNode) -> Vec<Variable> {
        let walk = crate::pom::BodyWalk::new(self.state.design);
        let mut expressions = Vec::new();
        for statement in walk.nested_statements(&body.statements) {
            for own in walk.statement_own_expressions(statement) {
                walk.descendants_depth_first(own, &mut expressions);
            }
        }
        let mut variables: Vec<Variable> = Vec::new();
        for expression in expressions {
            if !matches!(self.state.types.callee(expression), Some(Callee::CoreFunction(crate::pom::LanguageItem::Ddx))) {
                continue;
            }
            let BodyExpressionKind::Call { arguments, .. } = self.state.design.expression_node(expression).kind.clone() else { continue };
            let Some(probe) = arguments.get(1) else { continue };
            let reported = self.state.diagnostics.len();
            let named = self.ddx_variable(scope, probe.value);
            self.state.diagnostics.truncate(reported);
            if let Some((variable, _)) = named && !variables.contains(&variable) {
                variables.push(variable);
            }
        }
        variables
    }

    /// The twins against `variable` of every `f64` local in reach whose value before the loop can be named.
    fn open_twins(&mut self, scope: &mut ElaboratorScope, variable: Variable) {
        let reachable: Vec<(DeclarationId, u32)> = scope.values.local_index.iter().map(|(binding, local)| (*binding, *local)).collect();
        let mut twins = BTreeMap::new();
        for (binding, local) in reachable {
            let named = scope.values.let_sources.contains_key(&binding) && !scope.values.unreadable.contains_key(&binding);
            if !named || !Differentiation::has_tangent(&self.state.builder, &scope.values.locals[local as usize].value_type) {
                continue;
            }
            let Some(started) = self.tangent_before_loop(scope, binding, variable) else { continue };
            let twin = self.new_twin(scope, local);
            let statement = self.state.builder.statement(Statement::Let { local: twin, initial_value: started });
            scope.values.pending.push(statement);
            twins.insert(local, twin);
        }
        self.open_option_twins(scope, variable, &mut twins);
        let outer_lets = scope.values.let_sources.keys().copied().collect();
        scope.values.loop_tangents.push(LoopTangents { variable, twins, outer_lets });
    }

    /// The twins of the payload locals of the `Option` lets in reach: the payload is a local of its own, the tangent of the
    /// payload of the value the `let` was bound to.
    fn open_option_twins(&mut self, scope: &mut ElaboratorScope, variable: Variable, twins: &mut BTreeMap<u32, u32>) {
        let options: Vec<(DeclarationId, u32)> = scope.values.options.iter().map(|(binding, (_, payload))| (*binding, *payload)).collect();
        for (binding, payload) in options {
            let carried = Differentiation::has_tangent(&self.state.builder, &scope.values.locals[payload as usize].value_type);
            if !carried || !scope.values.let_sources.contains_key(&binding) {
                continue;
            }
            let reported = self.state.diagnostics.len();
            let started = self.option_payload_tangent(scope, binding, variable);
            let Some(started) = started else {
                self.state.diagnostics.truncate(reported);
                continue;
            };
            let twin = self.new_twin(scope, payload);
            let statement = self.state.builder.statement(Statement::Let { local: twin, initial_value: started });
            scope.values.pending.push(statement);
            twins.insert(payload, twin);
        }
    }

    /// The tangent against `variable` of the payload of the `Option` the `let` `binding` was bound to, read where no local is
    /// readable; `None` after a diagnostic.
    fn option_payload_tangent(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, variable: Variable) -> Option<LoweredExpr> {
        let source = scope.values.let_sources.get(&binding).copied()?;
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.differentiated = true;
        standalone.analog.value_input = true;
        standalone.analog.read_limit_sites = true;
        let pair = self.values().lower_option(&mut standalone, source)?;
        if !standalone.values.locals.is_empty() {
            return None;
        }
        scope.adopt_standalone(&mut standalone);
        let span = self.state.design.declaration_data(binding).span;
        let origin = self.state.locator.origin(scope.values.file, span);
        self.differentiated(scope, pair.value, variable, None, span, &origin)
    }

    /// The tangent against `variable` of the value the `let` `binding` holds before the loop, read where no local is
    /// readable; `None` after a diagnostic, which is dropped: the local has no twin and a `ddx` that reads it is refused.
    fn tangent_before_loop(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, variable: Variable) -> Option<LoweredExpr> {
        let reported = self.state.diagnostics.len();
        let span = self.state.design.declaration_data(binding).span;
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.differentiated = true;
        standalone.analog.value_input = true;
        standalone.analog.read_limit_sites = true;
        let held = self.values().value_before(&mut standalone, binding);
        let nameless = standalone.values.locals.is_empty();
        let tangent = match held {
            Some(held) if nameless => {
                scope.adopt_standalone(&mut standalone);
                let origin = self.state.locator.origin(scope.values.file, span);
                self.differentiated(scope, held, variable, None, span, &origin)
            }
            _ => None,
        };
        if tangent.is_none() {
            self.state.diagnostics.truncate(reported);
        }
        tangent
    }

    /// A new mutable local, the tangent twin of `local`: a value of its own type, whose `f64` parts are the tangents.
    fn new_twin(&mut self, scope: &mut ElaboratorScope, local: u32) -> u32 {
        let (name, value_type) = (format!("{}$tangent", scope.values.locals[local as usize].name), scope.values.locals[local as usize].value_type.clone());
        scope.values.locals.push(Local { name, value_type, mutable: true });
        scope.values.locals.len() as u32 - 1
    }

    /// The twins of the loop being lowered for `variable`; `None` outside such a loop.
    pub(in crate::elaboration) fn twins_of(&self, scope: &ElaboratorScope, variable: Variable) -> Option<BTreeMap<u32, u32>> {
        scope.values.loop_tangents.iter().find(|tangents| tangents.variable == variable).map(|tangents| tangents.twins.clone())
    }

    /// The local `local` just bound to `initial`, in a loop that has twins: each gets the tangent of `initial`, bound
    /// beside it. Appended to `out`.
    pub(in crate::elaboration) fn bind_twins(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, local: u32, initial: LoweredExpr, span: Span) {
        if scope.values.loop_tangents.is_empty() || !Differentiation::has_tangent(&self.state.builder, &scope.values.locals[local as usize].value_type) {
            return;
        }
        let origin = self.state.locator.origin(scope.values.file, span);
        for at in 0..scope.values.loop_tangents.len() {
            let (variable, held) = (scope.values.loop_tangents[at].variable, scope.values.loop_tangents[at].twins.clone());
            let Some(tangent) = self.differentiated(scope, initial, variable, Some(&held), span, &origin) else { continue };
            let twin = self.new_twin(scope, local);
            out.push(self.state.builder.statement(Statement::Let { local: twin, initial_value: tangent }));
            scope.values.loop_tangents[at].twins.insert(local, twin);
        }
    }

    /// The assignment of `place` the value `value` (through `operator` for `op=`), in a loop that has twins: each twin of the local
    /// gets the tangent of the value assigned at the same place (a field, an element, the whole local), written ahead of the
    /// assignment. Appended to `out`.
    pub(in crate::elaboration) fn assign_twins(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, place: &Place, operator: Option<BinaryOp>, value: LoweredExpr, span: Span) {
        if scope.values.loop_tangents.is_empty() {
            return;
        }
        let origin = self.state.locator.origin(scope.values.file, span);
        let assigned = match operator {
            None => Some(value),
            Some(operator) => self.compound_value(scope, place, operator, value, &origin),
        };
        let Some(assigned) = assigned else { return };
        for at in 0..scope.values.loop_tangents.len() {
            let (variable, held) = (scope.values.loop_tangents[at].variable, scope.values.loop_tangents[at].twins.clone());
            let Some(twin) = held.get(&place.local).copied() else { continue };
            let Some(tangent) = self.differentiated(scope, assigned, variable, Some(&held), span, &origin) else { continue };
            out.push(self.state.builder.statement(Statement::Assign { place: Place { local: twin, path: place.path.clone() }, operator: None, value: tangent }));
        }
    }

    /// The value `place op= value` assigns: the part of the local the place names, read, with `value` applied through `operator`.
    fn compound_value(&mut self, scope: &mut ElaboratorScope, place: &Place, operator: BinaryOp, value: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut current = self.emit(Expression::Local(place.local), scope.values.locals[place.local as usize].value_type.clone(), origin.clone());
        for step in 0..place.path.len() {
            let reached = Place { local: place.local, path: place.path[..=step].to_vec() };
            let part_type = self.values().place_type(scope, &reached)?;
            current = match place.path[step] {
                Projection::Field(index) => self.emit(Expression::Field { expression: current, index }, part_type, origin.clone()),
                Projection::Index(index) => self.emit(Expression::Index { expression: current, index }, part_type, origin.clone()),
            };
        }
        let value_type = self.type_of(current);
        Some(self.emit(Expression::Binary { operator, left: current, right: value }, value_type, origin.clone()))
    }

    /// Whether a local the lowered `argument` reads, bound before it was lowered (`before` locals existed), holds a real value
    /// and has no twin in `twins`: the tangent would read it as constant, so the read is refused by name.
    pub(in crate::elaboration) fn reads_local_without_twin(&self, scope: &ElaboratorScope, argument: LoweredExpr, before: usize, twins: &BTreeMap<u32, u32>) -> bool {
        let (expressions, _) = self.reached(argument);
        expressions.into_iter().any(|expression| match self.state.builder.expression_kind(expression) {
            Some(Expression::Local(local)) => (*local as usize) < before && !twins.contains_key(local) && Differentiation::has_tangent(&self.state.builder, &scope.values.locals[*local as usize].value_type),
            _ => false,
        })
    }

    /// `ddx` of the argument `argument` of the call `call`, read inside a loop that has twins against `variable`: the
    /// argument is lowered over the real locals and differentiated with each standing for its twin.
    pub(in crate::elaboration) fn ddx_in_loop(&mut self, scope: &mut ElaboratorScope, argument: BodyExpressionId, variable: Variable, twins: &BTreeMap<u32, u32>, span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let before = scope.values.locals.len();
        // a call of a closure is read as its body, where it stands
        let expanded = std::mem::replace(&mut scope.values.expand_closure_calls, true);
        let lowered = self.values().lower_expression(scope, argument);
        scope.values.expand_closure_calls = expanded;
        let lowered = lowered?;
        if self.reads_local_without_twin(scope, lowered, before, twins) {
            self.refuse(scope.values.file, span, ValueForm::NameWithNoValueHere);
            return None;
        }
        self.differentiated(scope, lowered, variable, Some(twins), span, origin)
    }
}
