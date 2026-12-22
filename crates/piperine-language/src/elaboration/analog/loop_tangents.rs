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

/// The tangent twins of the locals of the loop being lowered against one probe.
pub(in crate::elaboration) struct LoopTangents {
    /// What the tangent is taken against.
    pub(in crate::elaboration) variable: Variable,
    /// The twin local of each local that has one, by the index of the local.
    pub(in crate::elaboration) twins: BTreeMap<u32, u32>,
    /// The `let`s bound before the loop opened: a closure among them captured its values there (§1.5.14).
    pub(in crate::elaboration) outer_lets: std::collections::BTreeSet<DeclarationId>,
    /// The highest order of tangent a `ddx` of the loop's body reads (`tangent_order.rs`): the deepest nesting of `ddx`, through
    /// the arguments of a `ddx` and the locals the loop writes from one. A twin is a local like any other and has twins of its
    /// own, up to this order, so a `ddx` of a value that read a `ddx` (written inside it, or stored in a local an earlier
    /// iteration wrote) reads the tangent of that tangent; a loop whose calls are all first order has first-order twins only.
    pub(in crate::elaboration) depth: usize,
}

impl AnalogLowering<'_, '_, '_> {
    /// Opens the twins of the outermost loop that stays a loop, which `body` is the body of: one set for each probe a
    /// `ddx` written in it names. Their starting statements are declared before the statement the loop stands in.
    pub(in crate::elaboration) fn open_loop_tangents(&mut self, scope: &mut ElaboratorScope, body: &BlockNode) {
        if !scope.values.loops.is_empty() || scope.digital.no_locals {
            return;
        }
        let variables = self.ddx_variables_of(scope, body);
        let reach = super::tangent_order::TangentOrder::new(self.state.design, self.state.types).of_body(body);
        if reach.unbounded {
            // a `ddx` that reads, through what the loop carries, a value made from its own result reads a tangent one order
            // higher each iteration: no twins of a fixed order hold it, so the loop needs a constant trip count (it is unrolled,
            // one copy per iteration), as a site does, and is `E0416` without one, never cut off at an order (§14.2.3)
            let message = "a `ddx` that reads its own result through what a loop carries needs a loop with a constant trip count: each iteration would read a tangent one order higher than the last, so the loop is unrolled, and a `while`, a `loop` or a `for` whose trip count does not fold cannot be (§14.2.3, §11 rule 12)".to_string();
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0416", message, body.span, "a `ddx` of its own result in a loop that is not unrolled"));
        }
        let depth = reach.order;
        let mut opened = Vec::new();
        for variable in variables {
            opened.extend(self.open_twins(scope, variable, body.span, depth));
        }
        for _ in 1..depth {
            opened = self.open_twins_of_twins(scope, opened, body.span);
        }
        // a call of a closure is read as its body where it stands, so the tangent written beside each statement differentiates
        // the body (a closure bound before the loop holds what it captured there), never a call through a pointer (§14.2.3)
        if !scope.values.loop_tangents.is_empty() {
            scope.values.expand_closure_calls = true;
        }
    }

    /// The twins, against every probe, of the twins `opened` just started (each with the expression it started from, which
    /// reads no local): the tangent of that start. Returns the twins started, for the next order.
    fn open_twins_of_twins(&mut self, scope: &mut ElaboratorScope, opened: Vec<(u32, LoweredExpr)>, span: Span) -> Vec<(u32, LoweredExpr)> {
        let origin = self.state.locator.origin(scope.values.file, span);
        let mut next = Vec::new();
        for (twin, started) in opened {
            for at in 0..scope.values.loop_tangents.len() {
                let variable = scope.values.loop_tangents[at].variable;
                let reported = self.state.diagnostics.len();
                let Some(tangent) = self.differentiated(scope, started, variable, None, span, &origin) else {
                    self.state.diagnostics.truncate(reported);
                    continue;
                };
                let mut twins = std::mem::take(&mut scope.values.loop_tangents[at].twins);
                next.push(self.start_twin(scope, twin, tangent, &mut twins));
                scope.values.loop_tangents[at].twins = twins;
            }
        }
        next
    }

    /// A twin of `local` that starts, before the loop, from `started`: declared ahead of the statement the loop stands in and
    /// recorded in `twins`. Returns the twin with its start.
    fn start_twin(&mut self, scope: &mut ElaboratorScope, local: u32, started: LoweredExpr, twins: &mut BTreeMap<u32, u32>) -> (u32, LoweredExpr) {
        let twin = self.new_twin(scope, local);
        let statement = self.state.builder.statement(Statement::Let { local: twin, initial_value: started });
        scope.values.pending.push(statement);
        twins.insert(local, twin);
        (twin, started)
    }

    /// Closes the twins of the loop that has been lowered.
    pub(in crate::elaboration) fn close_loop_tangents(&mut self, scope: &mut ElaboratorScope) {
        if !scope.values.loop_tangents.is_empty() {
            scope.values.expand_closure_calls = false;
        }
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
            if self.state.types.core_item(expression) != Some(crate::pom::LanguageItem::Ddx) {
                continue;
            }
            let BodyExpressionKind::Call { arguments, .. } = self.state.design.expression_node(expression).kind.clone() else { continue };
            let Some(probe) = arguments.get(1) else { continue };
            let reported = self.state.diagnostics.len();
            // a probe of a node chosen at run time names the variable of each arm
            let mut open: Vec<Vec<BodyExpressionId>> = self.probe_nodes(probe.value).into_iter().collect();
            while let Some(nodes) = open.pop() {
                if let Some(choice) = self.run_choice(scope, &nodes) {
                    open.extend([choice.otherwise, choice.then]);
                    continue;
                }
                if let Some((variable, _)) = self.ddx_variable_of(scope, probe.value, &nodes) && !variables.contains(&variable) {
                    variables.push(variable);
                }
            }
            self.state.diagnostics.truncate(reported);
        }
        variables
    }

    /// The twins against `variable` of every `f64` local in reach whose value before the loop can be named; `span` is the loop
    /// body's.
    /// Returns the twins started, each with its start.
    fn open_twins(&mut self, scope: &mut ElaboratorScope, variable: Variable, span: Span, depth: usize) -> Vec<(u32, LoweredExpr)> {
        let mut opened = Vec::new();
        let reachable: Vec<(DeclarationId, u32)> = scope.values.local_index.iter().map(|(binding, local)| (*binding, *local)).collect();
        let mut twins = BTreeMap::new();
        for (binding, local) in reachable {
            let named = (scope.values.let_sources.contains_key(&binding) || scope.values.pattern_values.contains_key(&binding)) && !scope.values.unreadable.contains_key(&binding);
            if !named || !Differentiation::has_tangent(&self.state.builder, &scope.values.locals[local as usize].value_type) {
                continue;
            }
            let Some(started) = self.tangent_before_loop(scope, binding, variable) else { continue };
            opened.push(self.start_twin(scope, local, started, &mut twins));
        }
        opened.extend(self.open_option_twins(scope, variable, &mut twins));
        opened.extend(self.open_bound_twins(scope, variable, span, &mut twins));
        let outer_lets = scope.values.let_sources.keys().copied().collect();
        scope.values.loop_tangents.push(LoopTangents { variable, twins, outer_lets, depth });
        opened
    }

    /// The twins of the locals in reach that hold the value a statement bound them to and have no source of their own to read
    /// again (a name a pattern bound, a local of a loop's replay): each starts from the tangent of that value (`bound_tangent`). A local with no such value keeps no twin, and a tangent that reads it is refused by name.
    fn open_bound_twins(&mut self, scope: &mut ElaboratorScope, variable: Variable, span: Span, twins: &mut BTreeMap<u32, u32>) -> Vec<(u32, LoweredExpr)> {
        let mut opened = Vec::new();
        let mut bound: Vec<u32> = scope.values.local_index.values().copied().collect();
        bound.extend(scope.values.options.values().map(|(_, payload)| *payload));
        bound.sort_unstable();
        bound.dedup();
        for local in bound {
            let held = &scope.values.locals[local as usize];
            if twins.contains_key(&local) || !Differentiation::has_tangent(&self.state.builder, &held.value_type) {
                continue;
            }
            let reported = self.state.diagnostics.len();
            let Some(started) = self.bound_tangent(scope, local, variable, span) else {
                self.state.diagnostics.truncate(reported);
                continue;
            };
            opened.push(self.start_twin(scope, local, started, twins));
        }
        opened
    }

    /// The tangent against `variable` of the value the local `local` was bound to, read where the loop opens: a block that binds
    /// again, in order, `local` and every local its value reads (each still holds the value it was bound to), whose value is
    /// `local`. `None` when one of them was assigned since.
    fn bound_tangent(&mut self, scope: &mut ElaboratorScope, local: u32, variable: Variable, span: Span) -> Option<LoweredExpr> {
        let chain = self.bound_chain(scope, local)?;
        let origin = self.state.locator.origin(scope.values.file, span);
        let mut statements = Vec::with_capacity(chain.len());
        for link in chain {
            let initial_value = Self::held_value(scope, link)?;
            statements.push(self.state.builder.statement(Statement::Let { local: link, initial_value }));
        }
        let value_type = scope.values.locals[local as usize].value_type.clone();
        let read = self.emit(Expression::Local(local), value_type.clone(), origin.clone());
        let block = self.emit(Expression::Block { statements, value: Some(read) }, value_type, origin.clone());
        self.differentiated(scope, block, variable, None, span, &origin)
    }

    /// The lowered `value` as it reads where no local is held: `value` itself when it reads none, else a block that binds again, in
    /// order, every local it reads (each still holds the value it was bound to) and whose value is `value`. `None` when one of them
    /// was assigned since it was bound, or bound to no value of its own.
    pub(in crate::elaboration) fn standing_value(&mut self, scope: &ElaboratorScope, value: LoweredExpr, span: Span) -> Option<LoweredExpr> {
        let mut chain = std::collections::BTreeSet::new();
        for local in self.free_locals(value) {
            chain.extend(self.bound_chain(scope, local)?);
        }
        if chain.is_empty() {
            return Some(value);
        }
        let statements = chain.into_iter().map(|link| Self::held_value(scope, link).map(|initial_value| self.state.builder.statement(Statement::Let { local: link, initial_value }))).collect::<Option<Vec<_>>>()?;
        let value_type = self.type_of(value);
        let origin = self.state.locator.origin(scope.values.file, span);
        Some(self.emit(Expression::Block { statements, value: Some(value) }, value_type, origin))
    }

    /// `local` and the locals the value it holds reads, transitively, in the order they were bound; `None` when one of them
    /// holds no value that can be named (`held_value`).
    fn bound_chain(&self, scope: &ElaboratorScope, local: u32) -> Option<Vec<u32>> {
        let mut chain = std::collections::BTreeSet::new();
        let mut open = vec![local];
        while let Some(link) = open.pop() {
            if !chain.insert(link) {
                continue;
            }
            let value = Self::held_value(scope, link)?;
            open.extend(self.free_locals(value));
        }
        Some(chain.into_iter().collect())
    }

    /// The value the local `local` holds where the code being lowered stands: the value a statement bound it to, until an
    /// assignment writes it; then, for a `let`, what the assignments written straight-line before left in it (`assignments.rs`,
    /// a value that reads no local). `None` for a local assigned where that value cannot be named (in a loop, under a form the
    /// assignments do not track).
    fn held_value(scope: &ElaboratorScope, local: u32) -> Option<LoweredExpr> {
        if let Some(bound) = scope.values.bound_values.get(&local) {
            return Some(*bound);
        }
        let (binding, _) = scope.values.local_index.iter().find(|(_, index)| **index == local)?;
        scope.values.assigned_values.get(binding).copied()
    }

    /// The locals the lowered `expression` reads that it does not bind itself (a `let` of a block inside it, a closure's
    /// parameter, a loop's variable).
    pub(in crate::elaboration) fn free_locals(&self, expression: LoweredExpr) -> Vec<u32> {
        let (expressions, statements) = self.reached(expression);
        let mut bound = std::collections::BTreeSet::new();
        for statement in statements {
            if let Some(Statement::Let { local, .. }) = self.state.builder.statement_kind(statement) {
                bound.insert(*local);
            }
        }
        let mut read = std::collections::BTreeSet::new();
        for at in expressions {
            match self.state.builder.expression_kind(at) {
                Some(Expression::Local(local)) => {
                    read.insert(*local);
                }
                Some(Expression::Closure { params, .. }) => bound.extend(params.iter().copied()),
                Some(Expression::ForRange { local, .. }) => {
                    bound.insert(*local);
                }
                _ => {}
            }
        }
        read.difference(&bound).copied().collect()
    }

    /// The twins of the payload locals of the `Option` lets in reach: the payload is a local of its own, the tangent of the
    /// payload of the value the `let` was bound to.
    fn open_option_twins(&mut self, scope: &mut ElaboratorScope, variable: Variable, twins: &mut BTreeMap<u32, u32>) -> Vec<(u32, LoweredExpr)> {
        let mut opened = Vec::new();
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
            opened.push(self.start_twin(scope, payload, started, twins));
        }
        opened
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
        // the params of a closure the value holds take the ids after the table's own, which the body declares
        let own = scope.values.locals.len();
        standalone.values.locals = scope.values.locals.clone();
        let held = self.values().value_before(&mut standalone, binding);
        let nameless = held.is_some_and(|held| self.values().binds_only_closure_params(held, own..standalone.values.locals.len()));
        let tangent = match held {
            Some(held) if nameless => {
                scope.adopt_standalone(&mut standalone);
                scope.values.locals = std::mem::take(&mut standalone.values.locals);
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
    /// beside it, and each twin bound so, below the loop's depth, gets its own the same way. Appended to `out`.
    pub(in crate::elaboration) fn bind_twins(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, local: u32, initial: LoweredExpr, span: Span) {
        let Some(depth) = scope.values.loop_tangents.first().map(|tangents| tangents.depth) else { return };
        let origin = self.state.locator.origin(scope.values.file, span);
        let mut open = std::collections::VecDeque::from([(local, initial)]);
        while let Some((bound, value)) = open.pop_front() {
            if self.twin_order(scope, bound) >= depth || !Differentiation::has_tangent(&self.state.builder, &scope.values.locals[bound as usize].value_type) {
                continue;
            }
            for at in 0..scope.values.loop_tangents.len() {
                let (variable, held) = (scope.values.loop_tangents[at].variable, scope.values.loop_tangents[at].twins.clone());
                if self.reads_local_with_no_twin(scope, value, &held, span) {
                    continue;
                }
                let Some(tangent) = self.differentiated(scope, value, variable, Some(&held), span, &origin) else { continue };
                let twin = self.new_twin(scope, bound);
                out.push(self.state.builder.statement(Statement::Let { local: twin, initial_value: tangent }));
                scope.values.loop_tangents[at].twins.insert(bound, twin);
                open.push_back((twin, tangent));
            }
        }
    }

    /// How many twins deep `local` is: 0 for a local of the program, one more than the local it is the twin of.
    fn twin_order(&self, scope: &ElaboratorScope, local: u32) -> usize {
        let mut order = 0;
        let mut at = local;
        while let Some(of) = scope.values.loop_tangents.iter().find_map(|tangents| tangents.twins.iter().find(|(_, twin)| **twin == at).map(|(of, _)| *of)) {
            order += 1;
            at = of;
        }
        order
    }

    /// The assignment of `place` the value `value` (through `operator` for `op=`), in a loop that has twins: each twin of the local
    /// gets the tangent of the value assigned at the same place (a field, an element, the whole local), and each twin's own twin
    /// the tangent of that, each order written ahead of the one below it, so every tangent reads the values before the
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
        let mut orders: Vec<Vec<LoweredStmt>> = Vec::new();
        let mut current = vec![(place.local, assigned)];
        while !current.is_empty() {
            let mut written = Vec::new();
            let mut next = Vec::new();
            for (local, value) in current {
                for at in 0..scope.values.loop_tangents.len() {
                    let (variable, held) = (scope.values.loop_tangents[at].variable, scope.values.loop_tangents[at].twins.clone());
                    let Some(twin) = held.get(&local).copied() else { continue };
                    if self.reads_local_with_no_twin(scope, value, &held, span) {
                        continue;
                    }
                    let Some(tangent) = self.differentiated(scope, value, variable, Some(&held), span, &origin) else { continue };
                    written.push(self.state.builder.statement(Statement::Assign { place: Place { local: twin, path: place.path.clone() }, operator: None, value: tangent }));
                    next.push((twin, tangent));
                }
            }
            orders.push(written);
            current = next;
        }
        for written in orders.into_iter().rev() {
            out.extend(written);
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

    /// Whether the lowered `value`, whose tangent a twin takes, reads a local that holds a real value and has no twin in `twins`:
    /// the tangent would read it as constant, so the read is refused by name, never a silent zero. A twin (against any probe)
    /// with no twin of its own in `twins` is not such a local: the tangent that reads it is of an order past the depth, which
    /// no `ddx` of the loop reads (`tangent_order.rs`).
    fn reads_local_with_no_twin(&mut self, scope: &ElaboratorScope, value: LoweredExpr, twins: &BTreeMap<u32, u32>, span: Span) -> bool {
        let is_twin = |local: &u32| scope.values.loop_tangents.iter().any(|tangents| tangents.twins.values().any(|twin| twin == local));
        let untwinned = self.free_locals(value).into_iter().any(|local| !twins.contains_key(&local) && !is_twin(&local) && Differentiation::has_tangent(&self.state.builder, &scope.values.locals[local as usize].value_type));
        if untwinned {
            self.refuse(scope.values.file, span, ValueForm::NameWithNoValueHere);
        }
        untwinned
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
