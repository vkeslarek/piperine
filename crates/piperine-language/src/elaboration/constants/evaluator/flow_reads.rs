//! What a local of a body holds where the flow reaches a read of it (Part III §8.1.2, `presence.rs`): the presence probe reads
//! `held` of `let held = Some(0.6); if k { held = None; } .. limit(x, f, held)` by running what the body does before the read, from its
//! first statement down the blocks, arms and loops the read stands in. What such a statement cannot give at elaboration (a
//! contribution, a `let` of a probe) runs no further: every local it writes stands for its fault, which a later read of one
//! names. A branch the probe does not know leaves each local joined over its arms (`open_branches.rs`), so a param decides only when a
//! local it chose is read. An arm that returns never reaches the read. An iteration of an unrolled loop runs the ones before it;
//! in a loop that stays a loop, what an earlier iteration left is known to the run alone.

use std::collections::BTreeSet;

use piperine_ir::TypeConstant;

use super::control::IterationOutcome;
use super::open_branches::ArmOutcome;
use super::presence::ProbedLet;
use super::{Bindings, ConstEval, ConstFault, FaultExit};
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, PatternId};
use crate::types::CheckedType;

/// A read of a local inside a body: the read and every expression it stands in.
struct FlowReadPlace {
    /// The read.
    read: BodyExpressionId,
    /// The read and its ancestors.
    within: BTreeSet<BodyExpressionId>,
}

impl FlowReadPlace {
    /// The position in `expressions` of the one the read stands in.
    fn position_in(&self, expressions: &[BodyExpressionId]) -> Option<usize> {
        expressions.iter().position(|expression| self.within.contains(expression))
    }
}

impl ConstEval<'_, '_> {
    /// The local `decl` of a body read at `expr` during a probe: the value of its `let` when nothing assigns it, else what the flow
    /// of the body left in it.
    pub(super) fn probed_local(&mut self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if self.open_lets.contains(&decl) {
            return Err(ConstFault::internal(expr, "a local read by the flow that gives it its value"));
        }
        self.open_lets.push(decl);
        let outer = std::mem::take(&mut self.locals);
        let value = match self.initial_value_of(decl).filter(|_| !self.types.is_assigned(decl)) {
            Some((pattern, value)) => self.probed_let(decl, (pattern, value), bindings),
            None => self.left_by_flow(expr, decl, bindings),
        };
        self.locals = outer;
        self.open_lets.pop();
        value
    }

    /// [`Self::bound_by_let`], once in a probe for the `let` of a behaviour block over the same bindings: nothing assigns the
    /// local, so a chain of `let`s that read the ones before them is walked once and not once for each read. What the
    /// evaluation recorded of the params that decide is recorded again at each later read, so the probe ends as it would
    /// have. A value of a function's `let` follows its call, and one in the flow of a body where it is read: neither is kept.
    fn probed_let(&mut self, decl: DeclarationId, (pattern, value): (PatternId, BodyExpressionId), bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let of_a_block = matches!(self.design.declaration_data(self.design.expression_node(value).owner).kind, DeclarationKind::Behavior(_));
        let Some(probe) = self.probe.as_ref().filter(|probe| of_a_block && probe.flow.is_none() && !probe.names_nodes) else {
            return self.bound_by_let(decl, pattern, value, bindings);
        };
        if let Some(known) = probe.lets.get(&decl).filter(|known| known.bindings.is(bindings)) {
            let (found, recorded) = (known.value, known.recorded.clone());
            if let Some(probe) = self.probe.as_mut() {
                probe.record_again(&recorded);
            }
            return Ok(found);
        }
        let mark = probe.mark();
        let found = self.bound_by_let(decl, pattern, value, bindings)?;
        // a composite may belong to a region of the evaluation that ends before a later read
        if self.composite_of(found).is_none()
            && let Some(probe) = self.probe.as_mut()
        {
            let recorded = probe.recorded_since(mark);
            probe.lets.insert(decl, ProbedLet { bindings: bindings.clone(), value: found, recorded });
        }
        Ok(found)
    }

    /// The pattern and the value of the `let` that binds the local `decl`; `None` for a name no `let` with a value binds.
    fn initial_value_of(&self, decl: DeclarationId) -> Option<(PatternId, BodyExpressionId)> {
        match self.design.statement_node(self.design.let_statement(decl)?).kind {
            BodyStatementKind::Let { pattern, initial_value: Some(value), .. } => Some((pattern, value)),
            _ => None,
        }
    }

    /// What the `let` of `pattern` and `value` gives the local `decl`: the value, or the part the pattern binds to it.
    fn bound_by_let(&mut self, decl: DeclarationId, pattern: PatternId, value: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.hold_what_it_writes(value, bindings);
        let folded = self.carried(value, bindings)?;
        self.taken_part(decl, pattern, folded, value, bindings)
    }

    /// Holds what the flow left in each local around `value` that `value` writes, for a loop in it reads what its own iterations before
    /// left, and those start from what stood ahead of it.
    pub(super) fn hold_what_it_writes(&mut self, value: BodyExpressionId, bindings: &Bindings) {
        for local in self.written_in(value) {
            if bindings.get(local).is_some() || self.locals.contains_key(&local) {
                continue;
            }
            let held = self.probed_local(value, local, bindings).unwrap_or_else(|fault| self.unknown_from(fault));
            self.locals.insert(local, held);
        }
    }

    /// The part of `folded`, the value of `value`, that `pattern` binds to `decl`.
    pub(super) fn taken_part(&mut self, decl: DeclarationId, pattern: PatternId, folded: TypeConstant, value: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if !self.matches(pattern, folded, value, bindings)? {
            return Err(ConstFault::panicked(value, "a `let` whose pattern does not match its value"));
        }
        self.locals.get(&decl).copied().ok_or_else(|| ConstFault::internal(value, "a `let` pattern that does not bind the local it names"))
    }

    /// What the local `decl` holds where the flow of its body reaches the read `read`.
    fn left_by_flow(&mut self, read: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let no_value = |what: &str| ConstFault::Dynamic { expression: read, what: what.to_string() };
        let Some(statements) = self.body_around(read) else { return Err(no_value("a name with no value yet")) };
        let place = FlowReadPlace { read, within: std::iter::successors(Some(read), |at| self.design.parent_expression(*at)).collect() };
        let (opened, depth) = (self.params_read(), self.depth);
        let outer = self.probe.as_mut().and_then(|probe| probe.flow.replace(depth));
        let reached = self.run_to(&place, &statements, bindings);
        if let Some(probe) = self.probe.as_mut() {
            // what the branches read waits beside the values they left; the read of `decl` records it
            probe.deciding.truncate(opened);
            probe.flow = outer;
        }
        match reached {
            Ok(()) => self.locals.get(&decl).copied().ok_or_else(|| no_value("a name with no value yet")),
            Err(ConstFault::Leaves { .. }) => {
                self.leaving = None;
                Err(no_value("a local where the flow never comes"))
            }
            Err(fault) => Err(fault),
        }
    }

    /// The statements of the body `read` is written in: of an `analog` block, a reaction or a function.
    fn body_around(&self, read: BodyExpressionId) -> Option<Vec<BodyStatementId>> {
        match &self.design.declaration_data(self.design.expression_node(read).owner).kind {
            DeclarationKind::Behavior(behavior) => Some(behavior.body.clone()),
            DeclarationKind::Reaction(reaction) => Some(reaction.body.statements.clone()),
            DeclarationKind::Fn(function) => function.body.as_ref().map(|body| body.statements.clone()),
            _ => None,
        }
    }

    // ---- down to the read --------------------------------------------------------------------

    /// Runs `statements` up to the read of `place`, going into the one it stands in; all of them when it stands in none.
    fn run_to(&mut self, place: &FlowReadPlace, statements: &[BodyStatementId], bindings: &Bindings) -> Result<(), ConstFault> {
        for statement in statements {
            let own = BodyWalk::new(self.design).statement_own_expressions(*statement);
            if let Some(at) = place.position_in(&own) {
                self.run_before(&own[..at], bindings)?;
                return self.run_into(place, own[at], bindings);
            }
            if let BodyStatementKind::Let { else_: Some(otherwise), .. } = self.design.statement_node(*statement).kind.clone()
                && place.position_in(&BodyWalk::new(self.design).block_expressions(&otherwise)).is_some()
            {
                self.run_before(&own, bindings)?;
                return self.run_to(place, &otherwise.statements, bindings);
            }
            if self.acts_on_locals(*statement) {
                self.exec_block(place.read, &[*statement], bindings)?;
            }
        }
        Ok(())
    }

    /// Whether `statement` binds or writes a local, or may leave the block it stands in: any other leaves the flow as it was.
    fn acts_on_locals(&self, statement: BodyStatementId) -> bool {
        matches!(self.design.statement_node(statement).kind, BodyStatementKind::Let { .. }) || !self.written_by(statement).is_empty() || self.may_leave(statement)
    }

    /// Runs `expressions`, evaluated before the one the read stands in, for what they write; what they give is not read.
    fn run_before(&mut self, expressions: &[BodyExpressionId], bindings: &Bindings) -> Result<(), ConstFault> {
        for expression in expressions {
            let written = self.written_in(*expression);
            if written.is_empty() {
                continue;
            }
            match self.exec(*expression, bindings) {
                Err(leaves @ ConstFault::Leaves { .. }) => return Err(leaves),
                Err(fault) => self.forget(written, &fault),
                Ok(_) => {}
            }
        }
        Ok(())
    }

    /// Goes into `expression`, which the read of `place` stands in, running what it evaluates before the read.
    fn run_into(&mut self, place: &FlowReadPlace, expression: BodyExpressionId, bindings: &Bindings) -> Result<(), ConstFault> {
        if expression == place.read {
            return Ok(());
        }
        let kind = self.design.expression_node(expression).kind.clone();
        match &kind {
            BodyExpressionKind::Block(block) => self.run_to(place, &block.statements, bindings),
            BodyExpressionKind::If { condition, then, else_ } if !place.within.contains(condition) => {
                self.take_condition(*condition, bindings)?;
                match else_.filter(|otherwise| place.within.contains(otherwise)) {
                    Some(otherwise) => self.run_into(place, otherwise, bindings),
                    None => self.run_to(place, &then.statements, bindings),
                }
            }
            BodyExpressionKind::Match { scrutinee, arms } if !place.within.contains(scrutinee) => {
                self.run_before(&[*scrutinee], bindings)?;
                for arm in arms {
                    let parts: Vec<BodyExpressionId> = arm.guard.into_iter().chain([arm.body]).collect();
                    let Some(at) = place.position_in(&parts) else { continue };
                    self.take_pattern(arm.pattern, *scrutinee, bindings);
                    self.run_before(&parts[..at], bindings)?;
                    return self.run_into(place, parts[at], bindings);
                }
                Ok(())
            }
            BodyExpressionKind::For { pattern, iter, body } if !place.within.contains(iter) => {
                self.run_iterations_before(expression, (*pattern, *iter), body, bindings)?;
                self.run_to(place, &body.statements, bindings)
            }
            BodyExpressionKind::While { condition, body } => {
                self.forget_what_iterations_write(expression, &[*condition], body, bindings);
                if place.within.contains(condition) {
                    return self.run_into(place, *condition, bindings);
                }
                self.take_condition(*condition, bindings)?;
                self.run_to(place, &body.statements, bindings)
            }
            BodyExpressionKind::Loop { body } => {
                self.forget_what_iterations_write(expression, &[], body, bindings);
                self.run_to(place, &body.statements, bindings)
            }
            BodyExpressionKind::Closure { params, body, .. } => {
                let called = ConstFault::Dynamic { expression, what: "a parameter of a closure".to_string() };
                for parameter in params {
                    self.bind_unknowns(parameter.pattern, &called);
                }
                self.run_into(place, *body, bindings)
            }
            _ => {
                let children = BodyWalk::new(self.design).expression_children(&kind);
                let Some(at) = place.position_in(&children) else { return Ok(()) };
                self.run_before(&children[..at], bindings)?;
                self.run_into(place, children[at], bindings)
            }
        }
    }

    /// The condition of the branch or the loop the read stands in, taken as the read finds it: the names an `if let` binds hold the parts
    /// of its value, or are unknown.
    fn take_condition(&mut self, condition: BodyExpressionId, bindings: &Bindings) -> Result<(), ConstFault> {
        match self.design.expression_node(condition).kind {
            BodyExpressionKind::Let { pattern, expression } => {
                self.run_before(&[expression], bindings)?;
                self.take_pattern(pattern, expression, bindings);
                Ok(())
            }
            _ => self.run_before(&[condition], bindings),
        }
    }

    /// Binds the names of `pattern`, which the value of `subject` met where the read stands.
    fn take_pattern(&mut self, pattern: PatternId, subject: BodyExpressionId, bindings: &Bindings) {
        if self.design.pattern_bindings(pattern).is_empty() {
            return;
        }
        let met = self.carried(subject, bindings).and_then(|value| self.matches(pattern, value, subject, bindings));
        let fault = match met {
            Ok(true) => return,
            Ok(false) => ConstFault::Dynamic { expression: subject, what: "a name of a branch this instance does not take".to_string() },
            Err(fault) => fault,
        };
        self.bind_unknowns(pattern, &fault);
    }

    // ---- loops around the read ---------------------------------------------------------------

    /// The iterations of the `for` `expression` before the one the read stands in: run when the loop is unrolled over a range (its
    /// variable is a constant of `bindings`), else what they wrote is known to the run alone.
    fn run_iterations_before(&mut self, expression: BodyExpressionId, (pattern, iter): (PatternId, BodyExpressionId), body: &BlockNode, bindings: &Bindings) -> Result<(), ConstFault> {
        self.run_before(&[iter], bindings)?;
        let variable = match self.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(binding),
            _ => None,
        };
        let unrolled = variable.and_then(|variable| bindings.get(variable)).is_some();
        if !unrolled {
            let varies = ConstFault::Dynamic { expression, what: "the variable of a loop".to_string() };
            self.bind_unknowns(pattern, &varies);
        }
        if self.written_in_block(body).is_empty() {
            return Ok(());
        }
        let first = match self.design.expression_node(self.design.inside_parentheses(iter)).kind {
            BodyExpressionKind::Range { low: Some(low), .. } => self.fold(low, bindings).ok(),
            _ => None,
        };
        let (Some(variable), Some(TypeConstant::Integer(first)), Some(TypeConstant::Integer(now))) = (variable, first, variable.and_then(|variable| bindings.get(variable))) else {
            self.forget_what_iterations_write(expression, &[], body, bindings);
            return Ok(());
        };
        let (mut trips, mark) = (0, self.arena_mark());
        for value in first..now {
            let mut earlier = bindings.clone();
            earlier.bind(variable, TypeConstant::Integer(value));
            match self.iterate(expression, body, &mut trips, mark, &earlier) {
                Ok(IterationOutcome::Next) => {}
                Ok(IterationOutcome::Done(_)) => return Err(ConstFault::Dynamic { expression, what: "a local where the flow never comes".to_string() }),
                Err(leaves @ ConstFault::Leaves { .. }) => return Err(leaves),
                Err(fault) => {
                    let written = self.written_in_block(body);
                    self.forget(written, &fault);
                }
            }
        }
        Ok(())
    }

    /// Every local `conditions` and `body` of the loop `expression` write is known to the run alone where an iteration opens. The body is
    /// run once for the params that choose what it leaves, which decide beside the run.
    fn forget_what_iterations_write(&mut self, expression: BodyExpressionId, conditions: &[BodyExpressionId], body: &BlockNode, bindings: &Bindings) {
        let mut written = self.written_in_block(body);
        written.extend(conditions.iter().flat_map(|condition| self.written_in(*condition)));
        if written.is_empty() {
            return;
        }
        let earlier = ConstFault::Dynamic { expression, what: "what an earlier iteration of a loop left".to_string() };
        self.forget(written.clone(), &earlier);
        if self.exec_block(expression, &body.statements, bindings).is_err() {
            self.leaving = None;
        }
        let opened = self.params_read();
        for local in &written {
            if let Some(fault) = self.locals.get(local).and_then(|value| self.unknown_of(*value)).cloned() {
                self.decided_by(&fault);
            }
        }
        self.decide_beside(opened, &earlier);
        self.forget(written, &earlier);
    }

    /// The locals the statements of `block` write.
    fn written_in_block(&self, block: &BlockNode) -> Vec<DeclarationId> {
        block.statements.iter().flat_map(|statement| self.written_by(*statement)).collect()
    }

    // ---- what a statement that does not fold leaves ------------------------------------------

    /// Every local of `written` stands for `fault` from here on.
    fn forget(&mut self, written: Vec<DeclarationId>, fault: &ConstFault) {
        for local in written {
            let unknown = self.unknown_from(fault.clone());
            self.locals.insert(local, unknown);
        }
    }

    /// Whether a probe goes on past the assignment to `place` whose value ended with `fault`: the local it writes then stands for the
    /// fault.
    pub(super) fn leaves_unknown(&mut self, place: BodyExpressionId, fault: &ConstFault) -> bool {
        let Some(local) = self.root_local(place).filter(|_| self.opens_branch(fault)) else { return false };
        self.forget(vec![local], fault);
        true
    }

    /// Whether a probe goes on past the statement `statement`, which ended with `fault`: every local it binds or writes then stands for
    /// the fault. Only the flow of a body and an evaluation that names nodes go on, past a statement that gives no value and leaves no block.
    pub(super) fn passes_over(&mut self, statement: BodyStatementId, fault: &ConstFault) -> bool {
        let Some(probe) = self.probe.as_ref() else { return false };
        let goes_on = probe.names_nodes || probe.flow.is_some();
        // a statement of the body itself is read by no one but through the locals it leaves, whatever its fault is
        let of_the_body = probe.names_nodes || probe.flow == Some(self.depth);
        if matches!(fault, ConstFault::Leaves { .. }) || !(of_the_body || self.opens_branch(fault)) {
            return false;
        }
        let mut written = self.written_by(statement);
        if let BodyStatementKind::Let { pattern, .. } = &self.design.statement_node(statement).kind {
            written.extend(self.design.pattern_bindings(*pattern));
        }
        self.forget(written, fault);
        goes_on && !self.gives_a_value(statement) && !self.may_leave(statement)
    }

    /// Whether `statement` is an expression that gives its block a value.
    fn gives_a_value(&self, statement: BodyStatementId) -> bool {
        match self.design.statement_node(statement).kind {
            BodyStatementKind::Expression { expression, semi: false } => self.typed(expression) != Some(CheckedType::Unit),
            _ => false,
        }
    }

    /// Whether `statement` holds a `return`, a `break`, a `continue` or a `?`.
    fn may_leave(&self, statement: BodyStatementId) -> bool {
        let mut below = Vec::new();
        for child in BodyWalk::new(self.design).statement_children(statement) {
            BodyWalk::new(self.design).descendants_depth_first(child, &mut below);
        }
        below.into_iter().any(|at| matches!(self.design.expression_node(at).kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::Try(_)))
    }

    /// Drops from `outcomes`, the arms of a branch in the flow of a body, those that return from it: the read is not reached through them.
    /// Nothing is dropped when every arm returns.
    pub(super) fn leave_out_returns(&mut self, outcomes: &mut Vec<ArmOutcome>) {
        let returns = |(result, _): &ArmOutcome| matches!(result, Err(ConstFault::Leaves { exit: FaultExit::Return, .. }));
        let of_the_body = self.probe.as_ref().is_some_and(|probe| probe.flow == Some(self.depth));
        if of_the_body && !outcomes.iter().all(returns) {
            outcomes.retain(|outcome| !returns(outcome));
            self.leaving = None;
        }
    }
}
