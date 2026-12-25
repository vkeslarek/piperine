//! The forms of phase A in a const context (part I §1.5.12, §1.7 to §1.8, §3): `let mut`,
//! assignment, `while`, `loop` and `for` over a range, `break`, `continue`, `return`, the patterns
//! of `match`, `if let`, `while let` and `let .. else`, closures, function values and recursion
//! evaluate at elaboration to the value they have at run time.
//!
//! A statement evaluates to a value or to nothing (`exec`): `()` is no [`Constant`]. An exit is an
//! `Err(ConstFault::Leaves)` the loop or function it leaves catches, so every `?` between the exit
//! and its target unwinds as it would in the source; the value a `break` or `return` carries
//! waits in `ConstEval::leaving`. A loop that runs more than 2^24 iterations and a call nested more
//! than 1 024 deep are panics (§1 rule 11, Q5): `E0104` at elaboration.
//!
//! A decision reads a value, and every value is a value (§3.3.1): an `if` takes one arm, a `match`
//! the first arm that matches, a loop runs while its condition holds. A read that has no constant
//! at elaboration is a fault at that read.

use crate::pom::LanguageItem;
use crate::types::{Callee, CheckedType, ConstTerm, GenericValue};
use std::collections::BTreeMap;
use std::sync::Arc;

use piperine_ir::TypeConstant;

use super::{Bindings, CompositeKind, ConstEval, ConstFault, FaultExit};
use super::arena_marks::ArenaMark;
use super::open_branches::OpenArm;
use super::kept_region::KeptRegion;
use crate::pom::{BodyArm, BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PatternId, BodyPatternKind, PomResolution, BodyStatementId, BodyStatementKind};

/// The arm that an `if let` or a `match` over a value known at elaboration takes.
pub(in crate::elaboration) struct TakenArm {
    /// Its position among the arms, in source order.
    pub(in crate::elaboration) position: usize,
    /// What each name its pattern binds holds.
    pub(in crate::elaboration) names: Vec<(DeclarationId, ArmValue)>,
}

/// What a name the pattern of a taken arm binds holds.
pub(in crate::elaboration) enum ArmValue {
    /// A value of any type but `str`, taken apart.
    Constant(super::ConstTree),
    /// The text of a `str`.
    Text(Arc<str>),
}

/// The most iterations one loop runs in one evaluation (Q5, §1 rule 11).
const TRIPS: u64 = 1 << 24;

/// A function as a value: a name of a `fn`, or a closure with the locals it captured by value at
/// the place it was written (§3 rule 3). The evaluator holds it in its arena of functions, named by a composite of the kind
/// `CompositeKind::Function`, so a function value is folded, bound, assigned, stored in a part and called as any value is.
#[derive(Clone)]
pub(super) enum FnValue {
    /// A `fn` item.
    Named(DeclarationId),
    /// A generic `fn` item at the arguments the check recorded where its name is written, `site`, read under `written`, the
    /// generic arguments of the instance that wrote it: they are the ones its body reads wherever the value is called.
    Instance { function: DeclarationId, site: BodyExpressionId, written: Arc<crate::types::Substitution> },
    /// A closure: where it is written, the patterns of its parameters, its body, and what it captured, the functions its locals held among them.
    Closure { site: BodyExpressionId, params: Vec<PatternId>, body: BodyExpressionId, captured: BTreeMap<DeclarationId, TypeConstant>, made: Arc<MadeIn> },
}

/// What a closure reads of the place it was written besides its captured locals (§1.5.14): the generic arguments of the
/// instance that wrote it and the params bound there, which are the ones its body reads wherever it is called.
pub(super) struct MadeIn {
    /// The generic arguments of the instance.
    pub(super) substitution: crate::types::Substitution,
    /// The params and const parameters bound there.
    pub(super) bindings: Bindings,
}

/// One argument of a call: its value, a function value as any other.
pub(super) struct ControlArgument {
    /// The value.
    pub(super) value: TypeConstant,
}

/// What a loop's body did: the loop goes on, or it ends with a value.
pub(super) enum IterationOutcome {
    /// The loop goes on.
    Next,
    /// The loop ends with what its `break` carries.
    Done(Option<TypeConstant>),
}

/// What the test of one arm of a `match` says of the subject.
enum ArmPresence {
    /// The arm is not taken.
    Fails,
    /// The arm is taken.
    Holds,
    /// The arm may be taken: its test or its guard read what the probe does not know (the fault that read it).
    Unknown(ConstFault),
}

impl<'d, 't> ConstEval<'d, 't> {
    /// `expr` evaluated as a statement or a value: `Some` value, or `None` for `()`.
    pub(super) fn exec(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        if let Some(held) = self.held_operand(expr, bindings) {
            return held.map(Some);
        }
        let kind = self.design.expression_node(expr).kind.clone();
        match &kind {
            BodyExpressionKind::Block(block) => self.exec_block(expr, &block.statements, bindings),
            BodyExpressionKind::If { condition: cond, then, else_ } => self.exec_if(expr, *cond, then, *else_, bindings),
            BodyExpressionKind::While { condition: cond, body } => self.exec_while(expr, *cond, body, bindings),
            BodyExpressionKind::Loop { body } => self.exec_loop(expr, body, bindings),
            BodyExpressionKind::For { pattern: pat, iter, body } => self.exec_for(expr, *pat, *iter, body, bindings),
            BodyExpressionKind::Assign { op, left: lhs, right: rhs } => match self.exec_assign(expr, *op, *lhs, *rhs, bindings) {
                // a probe goes on with the local unknown (`flow_reads.rs`)
                Err(fault) if self.leaves_unknown(*lhs, &fault) => Ok(None),
                assigned => assigned.map(|()| None),
            },
            BodyExpressionKind::Match { scrutinee, arms } => self.exec_match(expr, *scrutinee, arms, bindings),
            BodyExpressionKind::Break(value) => self.exit(expr, FaultExit::Break, *value, bindings),
            BodyExpressionKind::Continue => self.exit(expr, FaultExit::Continue, None, bindings),
            BodyExpressionKind::Return(value) => self.exit(expr, FaultExit::Return, *value, bindings),
            // `?` the checker resolved to the `impl` function of `Try` for a model's own type
            BodyExpressionKind::Try(operand) if let Some(Callee::Method(function)) = self.types.callee(expr) => self.exec_try(expr, function, *operand, bindings).map(Some),
            // `?` of an `Option`: its payload, or the innermost function or closure returns `None`
            BodyExpressionKind::Try(operand) if self.typed(*operand).is_some_and(|ty| ty.is_optional(self.design)) => self.exec_option_try(expr, *operand, bindings).map(Some),
            _ => self.fold(expr, bindings).map(Some),
        }
    }

    /// `operand?` of the `impl` function `function` of `Try`: the payload of the `Continue` its `branch` gives, or the function returns
    /// the payload of the `Break` (H.10). The variants of `ControlFlow` are `Continue` then `Break`.
    fn exec_try(&mut self, expr: BodyExpressionId, function: DeclarationId, operand: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let receiver = ControlArgument { value: self.fold(operand, bindings)? };
        let flow = self.apply_function(expr, function, vec![receiver])?;
        let (kind, parts) = self.parts_of(expr, flow, "the result of `Try::branch`")?;
        let payload = parts.first().copied().ok_or(ConstFault::mistyped(expr, "a form with no value where a value is needed"))?;
        // `Continue` is read from the declaration of the enum `branch` returns, not assumed to come first
        let continues_at = self.continue_position(function).ok_or(ConstFault::mistyped(expr, "a form with no value where a value is needed"))?;
        match kind {
            CompositeKind::Variant(at) if at == continues_at => Ok(payload),
            _ => {
                self.leaving = Some(payload);
                Err(ConstFault::Leaves { expression: expr, exit: FaultExit::Return })
            }
        }
    }

    /// The position of `Continue` among the variants of the enum the `Try` function `branch` returns.
    fn continue_position(&self, branch: DeclarationId) -> Option<u32> {
        let DeclarationKind::Fn(signature) = &self.design.declaration_data(branch).kind else { return None };
        let CheckedType::Enum(flow) = self.typed_written(signature.return_type?)? else { return None };
        self.design.variant_position(flow.declaration, "Continue")
    }

    /// `expr` as a value, for the forms of `exec` that may have none.
    pub(super) fn exec_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.exec(expr, bindings)?.ok_or(ConstFault::mistyped(expr, "a form with no value where a value is needed"))
    }

    /// `break`, `continue` or `return`, with its value evaluated: the fault the loop or function it
    /// leaves catches.
    fn exit(&mut self, expr: BodyExpressionId, exit: FaultExit, value: Option<BodyExpressionId>, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        self.leaving = match value {
            Some(value) => Some(self.fold(value, bindings)?),
            None => None,
        };
        Err(ConstFault::Leaves { expression: expr, exit })
    }

    /// The statements of a block: the value of the last one when it is an expression without `;`,
    /// else `None`. A `let` binds into the locals, a function value into the function values.
    pub(super) fn exec_block(&mut self, expr: BodyExpressionId, stmts: &[BodyStatementId], bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let mut value = None;
        for stmt in stmts {
            value = match self.exec_statement(expr, *stmt, bindings) {
                Err(fault) if self.passes_over(*stmt, &fault) => None,
                outcome => outcome?,
            };
        }
        Ok(value)
    }

    /// The statement `stmt` of the block `expr`: the value of an expression without `;`, else `None`.
    fn exec_statement(&mut self, expr: BodyExpressionId, stmt: BodyStatementId, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let acts_on_the_run = |what: &str| Err(ConstFault::Dynamic { expression: expr, what: what.to_string() });
        match self.design.statement_node(stmt).kind.clone() {
            BodyStatementKind::Let { pattern: pat, initial_value: Some(init), else_, .. } => self.exec_let(expr, pat, init, else_.as_ref(), bindings).map(|()| None),
            // `let x;` (§1.7.5): the checker proves it is assigned before it is read
            BodyStatementKind::Let { initial_value: None, .. } => Ok(None),
            BodyStatementKind::Expression { expression: inner, semi } => {
                let value = self.exec(inner, bindings)?;
                Ok(value.filter(|_| !semi))
            }
            // an item declared in a block is in scope there, and running the block declares nothing (EVAL-05 AC 5)
            BodyStatementKind::Empty | BodyStatementKind::Item(_) => Ok(None),
            BodyStatementKind::Contribution { .. } => acts_on_the_run("a contribution"),
            BodyStatementKind::Commit { .. } => acts_on_the_run("a commit"),
            // a signal and a reaction a block declares are structure of the run
            BodyStatementKind::Signal(_) => acts_on_the_run("a signal"),
            BodyStatementKind::Reaction(_) => acts_on_the_run("a reaction"),
        }
    }

    /// The value `local` holds after the statements `stmts` run at elaboration over `bindings` (a node chosen by a `let` its body
    /// assigns, §1.4.7). A statement that does not fold (a contribution, a `let` of a probe) runs no further: its `let` binds
    /// nothing and every local it assigns is forgotten, so a later read of one does not fold either. `None` when `local` has no scalar value
    /// then.
    pub(in crate::elaboration) fn local_after(&mut self, at: BodyExpressionId, stmts: &[BodyStatementId], local: DeclarationId, bindings: &Bindings) -> Option<TypeConstant> {
        let outer = std::mem::take(&mut self.locals);
        for stmt in stmts {
            if self.exec_block(at, &[*stmt], bindings).is_err() {
                self.leaving = None;
                for written in self.written_by(*stmt) {
                    self.locals.remove(&written);
                }
            }
        }
        let value = self.locals.get(&local).copied().filter(|value| self.composite_of(*value).is_none());
        self.locals = outer;
        value
    }

    /// The value of `expr` over `bindings` with locals of its own: what it assigns (`{ s = !s; s }`) is gone once it is folded.
    pub(in crate::elaboration) fn value_in_a_scope_of_its_own(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let outer = std::mem::take(&mut self.locals);
        let value = self.value(expr, bindings);
        self.locals = outer;
        value
    }

    /// The arm of `arms` that a `match` on `scrutinee` takes over `bindings`: the first whose pattern accepts the value and whose
    /// guard holds, with what the names its pattern binds hold. `None` when the value or a guard is not known here, or when no arm is
    /// taken.
    pub(in crate::elaboration) fn taken_arm(&mut self, scrutinee: BodyExpressionId, arms: &[BodyArm], bindings: &Bindings) -> Option<TakenArm> {
        let outer = std::mem::take(&mut self.locals);
        let taken = self.first_arm(scrutinee, arms, bindings);
        self.locals = outer;
        taken
    }

    /// [`ConstEval::taken_arm`], with the locals its own.
    fn first_arm(&mut self, scrutinee: BodyExpressionId, arms: &[BodyArm], bindings: &Bindings) -> Option<TakenArm> {
        let subject = self.fold(scrutinee, bindings).ok()?;
        for (position, arm) in arms.iter().enumerate() {
            self.locals.clear();
            match self.arm_may_hold(arm, subject, scrutinee, bindings).ok()? {
                ArmPresence::Fails => {}
                ArmPresence::Holds => return Some(TakenArm { position, names: self.arm_names(scrutinee, arm.pattern) }),
                ArmPresence::Unknown(_) => return None,
            }
        }
        None
    }

    /// The arm the `if let` whose condition is `pattern` against `scrutinee` takes over `bindings`: its block (position 0) with what
    /// the names of the pattern hold, or its `else` (position 1). `None` when the value is not known here.
    pub(in crate::elaboration) fn taken_let(&mut self, pattern: PatternId, scrutinee: BodyExpressionId, bindings: &Bindings) -> Option<TakenArm> {
        let outer = std::mem::take(&mut self.locals);
        let matched = self.fold(scrutinee, bindings).and_then(|value| self.matches(pattern, value, scrutinee, bindings));
        let names = if matched == Ok(true) { self.arm_names(scrutinee, pattern) } else { Vec::new() };
        self.locals = outer;
        matched.ok().map(|holds| TakenArm { position: usize::from(!holds), names })
    }

    /// What the names of the irrefutable `pattern` hold for each element of `iterable`, an array, a range or an iterator (§1.8.9), in order.
    pub(in crate::elaboration) fn bound_elements(&mut self, pattern: PatternId, iterable: BodyExpressionId, bindings: &Bindings) -> Result<Vec<Vec<(DeclarationId, ArmValue)>>, ConstFault> {
        let outer = std::mem::take(&mut self.locals);
        let bound = self.elements_by_name(pattern, iterable, bindings);
        self.locals = outer;
        bound
    }

    /// [`ConstEval::bound_elements`], with the locals its own.
    fn elements_by_name(&mut self, pattern: PatternId, iterable: BodyExpressionId, bindings: &Bindings) -> Result<Vec<Vec<(DeclarationId, ArmValue)>>, ConstFault> {
        let sequence = self.fold(iterable, bindings)?;
        let elements = self.elements_of(iterable, iterable, sequence)?;
        let mut bound = Vec::with_capacity(elements.len());
        for element in elements {
            self.locals.clear();
            self.matches(pattern, element, iterable, bindings)?;
            bound.push(self.arm_names(iterable, pattern));
        }
        Ok(bound)
    }

    /// The number of elements of `iterable`, an array, a range or an iterator, over `bindings`.
    pub(in crate::elaboration) fn element_count(&mut self, iterable: BodyExpressionId, bindings: &Bindings) -> Result<u64, ConstFault> {
        let outer = std::mem::take(&mut self.locals);
        let count = self.fold(iterable, bindings).and_then(|sequence| self.elements_of(iterable, iterable, sequence)).map(|elements| elements.len() as u64);
        self.locals = outer;
        count
    }

    /// What each name `pattern` bound holds, `at` the expression matched. A name that holds a function value has no constant and is
    /// left out, so a read of it is refused by name.
    fn arm_names(&self, at: BodyExpressionId, pattern: PatternId) -> Vec<(DeclarationId, ArmValue)> {
        let names = self.design.pattern_bindings(pattern).into_iter();
        names
            .filter_map(|name| {
                let value = *self.locals.get(&name)?;
                if self.typed_local(name) == Some(CheckedType::Str) {
                    return self.held_text(at, value).ok().map(|(_, text)| (name, ArmValue::Text(text)));
                }
                (!self.holds_function(value)).then(|| (name, ArmValue::Constant(self.export(value))))
            })
            .collect()
    }

    /// What the locals `statement` assigns hold after it ran as a statement over `bindings`, in a scope of its own: a loop, an
    /// assignment, an `if`. A local it did not come to assign is left out.
    pub(in crate::elaboration) fn assigned_by(&mut self, statement: BodyExpressionId, bindings: &Bindings) -> Result<Vec<(DeclarationId, TypeConstant)>, ConstFault> {
        let mut written = self.written_in(statement);
        written.sort_unstable();
        written.dedup();
        let outer = std::mem::take(&mut self.locals);
        for name in &written {
            if let Some(value) = bindings.get(*name) {
                self.locals.insert(*name, value);
            }
        }
        let outcome = self.required(|this| this.exec(statement, bindings).map(|_| ()));
        let after = std::mem::replace(&mut self.locals, outer);
        self.leaving = None;
        outcome.map(|()| written.into_iter().filter_map(|name| after.get(&name).map(|value| (name, *value))).collect())
    }

    /// The names `pattern` binds and what they hold when it matches the value of `subject` over `bindings`; `None` when it does not
    /// match.
    pub(in crate::elaboration) fn matched_names(&mut self, pattern: PatternId, subject: BodyExpressionId, bindings: &Bindings) -> Result<Option<Vec<(DeclarationId, TypeConstant)>>, ConstFault> {
        let outer = std::mem::take(&mut self.locals);
        let matched = self.required(|this| {
            let value = this.fold(subject, bindings)?;
            this.matches(pattern, value, subject, bindings)
        });
        let bound = std::mem::replace(&mut self.locals, outer);
        self.leaving = None;
        matched.map(|matches| matches.then(|| bound.into_iter().collect()))
    }

    /// The locals the statement `stmt` assigns, anywhere in it.
    pub(super) fn written_by(&self, stmt: BodyStatementId) -> Vec<DeclarationId> {
        crate::pom::BodyWalk::new(self.design).statement_children(stmt).into_iter().flat_map(|child| self.written_in(child)).collect()
    }

    /// The locals `expr` assigns, anywhere in it.
    pub(in crate::elaboration) fn written_in(&self, expr: BodyExpressionId) -> Vec<DeclarationId> {
        let mut exprs = Vec::new();
        crate::pom::BodyWalk::new(self.design).descendants_depth_first(expr, &mut exprs);
        exprs
            .into_iter()
            .filter_map(|expr| match &self.design.expression_node(expr).kind {
                BodyExpressionKind::Assign { left: lhs, .. } => self.root_local(*lhs),
                _ => None,
            })
            .collect()
    }

    /// The local a place is rooted in: `x` of `x`, `x.f` and `x[i]`.
    pub(super) fn root_local(&self, place: BodyExpressionId) -> Option<DeclarationId> {
        match &self.design.expression_node(self.design.inside_parentheses(place)).kind {
            BodyExpressionKind::Field { expression: expr, .. } | BodyExpressionKind::Index { expression: expr, .. } => self.root_local(*expr),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(local)) => Some(local),
                _ => None,
            },
            _ => None,
        }
    }

    /// `let pat = init;`, with `else { .. }` when the pattern may not match (§1.7.5, `let .. else`).
    fn exec_let(&mut self, expr: BodyExpressionId, pat: PatternId, init: BodyExpressionId, otherwise: Option<&BlockNode>, bindings: &Bindings) -> Result<(), ConstFault> {
        let value = self.carried(init, bindings)?;
        if self.matches(pat, value, init, bindings)? {
            return Ok(());
        }
        match otherwise {
            Some(block) => {
                // the `else` diverges: its exit is the fault that leaves the enclosing form
                self.exec_block(expr, &block.statements, bindings)?;
                Err(ConstFault::mistyped(expr, "a `let .. else` whose `else` does not leave"))
            }
            None => Err(ConstFault::panicked(expr, "a `let` whose pattern does not match its value")),
        }
    }

    // ---- decisions ---------------------------------------------------------------------------

    /// A condition: a `bool`, or `let pat = e` (which binds when it matches).
    pub(super) fn condition(&mut self, cond: BodyExpressionId, bindings: &Bindings) -> Result<bool, ConstFault> {
        if let BodyExpressionKind::Let { pattern: pat, expression: expr } = self.design.expression_node(cond).kind.clone() {
            let value = self.fold(expr, bindings)?;
            return self.matches(pat, value, expr, bindings);
        }
        let value = self.fold(cond, bindings)?;
        Self::boolean(cond, value)
    }

    /// `if cond { then } else { else_ }`: the arm the condition takes.
    /// A condition the probe does not know explores both arms (`open_branches.rs`), the names an `if let` binds unknown.
    fn exec_if(&mut self, expr: BodyExpressionId, cond: BodyExpressionId, then: &BlockNode, else_: Option<BodyExpressionId>, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let read = self.params_read();
        let holds = match self.condition(cond, bindings) {
            Ok(holds) => holds,
            Err(fault) if self.opens_branch(&fault) => {
                self.decided_by(&fault);
                self.decide_beside(read, &fault);
                let bound = match &self.design.expression_node(cond).kind {
                    BodyExpressionKind::Let { pattern, .. } => Some(*pattern),
                    _ => None,
                };
                let cause = fault.clone();
                let taken: OpenArm<'_, 'd, 't> = Box::new(move |this| {
                    if let Some(pattern) = bound {
                        this.bind_unknowns(pattern, &cause);
                    }
                    this.exec_block(expr, &then.statements, bindings)
                });
                let otherwise: OpenArm<'_, 'd, 't> = Box::new(move |this| this.else_arm(else_, bindings));
                return self.run_every_arm(fault, vec![taken, otherwise]);
            }
            Err(fault) => return Err(fault),
        };
        if holds {
            return self.exec_block(expr, &then.statements, bindings);
        }
        self.else_arm(else_, bindings)
    }

    /// The `else` of an `if` whose condition does not hold: its value, none when it has no `else`.
    fn else_arm(&mut self, else_: Option<BodyExpressionId>, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        match else_ {
            Some(otherwise) => self.exec(otherwise, bindings),
            None => Ok(None),
        }
    }

    /// `match scrutinee { arms }`: the first arm whose pattern matches and whose guard holds.
    /// An arm whose test reads what the probe does not know may be taken: every such arm, up to the first that surely is, is
    /// explored (`open_branches.rs`), its names unknown.
    fn exec_match(&mut self, expr: BodyExpressionId, scrutinee: BodyExpressionId, arms: &[BodyArm], bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let read = self.params_read();
        let subject = match self.fold(scrutinee, bindings) {
            Ok(subject) => subject,
            Err(fault) if self.opens_branch(&fault) => {
                self.decided_by(&fault);
                self.unknown_from(fault)
            }
            Err(fault) => return Err(fault),
        };
        let (mut possible, mut cause) = (Vec::new(), None);
        for arm in arms {
            match self.arm_may_hold(arm, subject, scrutinee, bindings)? {
                ArmPresence::Fails => continue,
                ArmPresence::Holds => {
                    possible.push(arm.body);
                    break;
                }
                ArmPresence::Unknown(fault) => {
                    cause.get_or_insert(fault);
                    possible.push(arm.body);
                }
            }
        }
        match (cause, possible.as_slice()) {
            (_, []) => Err(ConstFault::panicked(expr, "a `match` no arm of which matches its value")),
            (None, [body, ..]) => self.exec(*body, bindings),
            (Some(cause), _) => {
                self.decide_beside(read, &cause);
                let arms_open: Vec<OpenArm<'_, 'd, 't>> = possible.into_iter().map(|body| -> OpenArm<'_, 'd, 't> { Box::new(move |this| this.exec(body, bindings)) }).collect();
                self.run_every_arm(cause, arms_open)
            }
        }
    }

    /// Whether `arm` is taken for `subject`: its pattern matches (binding its names) and its guard holds. A test or a guard
    /// that reads what the probe does not know is a read that decides: the param it names is recorded and the arm may be
    /// taken; a pattern that cannot be tested binds its names unknown and its guard is still read, so a param only the guard
    /// reads is recorded too, and a guard that surely fails leaves the arm out.
    fn arm_may_hold(&mut self, arm: &BodyArm, subject: TypeConstant, scrutinee: BodyExpressionId, bindings: &Bindings) -> Result<ArmPresence, ConstFault> {
        let mut open = None;
        match self.matches(arm.pattern, subject, scrutinee, bindings) {
            Ok(false) => return Ok(ArmPresence::Fails),
            Ok(true) => {}
            Err(fault) if self.opens_branch(&fault) => {
                self.decided_by(&fault);
                self.bind_unknowns(arm.pattern, &fault);
                open = Some(fault);
            }
            Err(fault) => return Err(fault),
        }
        let held = match arm.guard {
            Some(guard) => self.fold(guard, bindings).and_then(|held| Self::boolean(guard, held)),
            None => Ok(true),
        };
        match (held, open) {
            (Ok(false), _) => Ok(ArmPresence::Fails),
            (Ok(true), None) => Ok(ArmPresence::Holds),
            (Ok(true), Some(fault)) => Ok(ArmPresence::Unknown(fault)),
            (Err(fault), open) if self.opens_branch(&fault) => {
                self.decided_by(&fault);
                Ok(ArmPresence::Unknown(open.unwrap_or(fault)))
            }
            (Err(fault), _) => Err(fault),
        }
    }

    // ---- loops -------------------------------------------------------------------------------

    /// One run of a loop body: it goes on (also after a `continue`) or it ends with the value of
    /// its `break`. What the loop made since it opened at `mark` and no local holds now is reclaimed after each run, so the
    /// loop holds no more than its locals do, however many times it runs (`arena_marks.rs`).
    pub(super) fn iterate(&mut self, expr: BodyExpressionId, body: &BlockNode, trips: &mut u64, mark: ArenaMark, bindings: &Bindings) -> Result<IterationOutcome, ConstFault> {
        *trips += 1;
        // the iteration is a step first: under the default step limit a loop that never ends is `E0106` (Appendix C.2.1)
        self.take_step(expr)?;
        if *trips > TRIPS {
            return Err(ConstFault::Panic { expression: expr, what: "a loop that runs more than 2^24 iterations (§1 rule 11)".to_string() });
        }
        match self.exec_block(expr, &body.statements, bindings) {
            Ok(_) | Err(ConstFault::Leaves { exit: FaultExit::Continue, .. }) => {
                self.release(mark, &mut []);
                Ok(IterationOutcome::Next)
            }
            Err(ConstFault::Leaves { exit: FaultExit::Break, .. }) => Ok(IterationOutcome::Done(match self.leaving.take() {
                Some(value) => Some(self.released(mark, value)),
                None => {
                    self.release(mark, &mut []);
                    None
                }
            })),
            Err(fault) => Err(fault),
        }
    }

    /// `while cond { body }` and `while let pat = e { body }`: of no value.
    fn exec_while(&mut self, expr: BodyExpressionId, cond: BodyExpressionId, body: &BlockNode, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let (mut trips, mark) = (0, self.arena_mark());
        loop {
            if !self.condition(cond, bindings)? {
                return Ok(None);
            }
            if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, mark, bindings)? {
                return Ok(value);
            }
        }
    }

    /// `loop { body }`: its value is what its `break` carries.
    fn exec_loop(&mut self, expr: BodyExpressionId, body: &BlockNode, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let (mut trips, mark) = (0, self.arena_mark());
        loop {
            if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, mark, bindings)? {
                return Ok(value);
            }
        }
    }

    /// `for k in low..high { body }` and `..=`: the variable is the counter of each iteration; of no
    /// value. A `for` over anything but a range of integers is refused by name.
    fn exec_for(&mut self, expr: BodyExpressionId, pat: PatternId, iter: BodyExpressionId, body: &BlockNode, bindings: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let iter = self.design.inside_parentheses(iter);
        let wide = self.range_element(iter).and_then(|element| element.integer_shape()).is_some_and(|(width, _)| width > 64);
        let (false, &BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive }) = (wide, &self.design.expression_node(iter).kind) else {
            // an array, a named range, an iterator chain or a range of integers past 64 bits: its elements in order (`composite.rs`)
            let sequence = self.fold(iter, bindings)?;
            let elements = self.elements_of(iter, iter, sequence)?;
            let (mut trips, mark) = (0, self.arena_mark());
            for element in elements {
                self.matches(pat, element, iter, bindings)?;
                if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, mark, bindings)? {
                    return Ok(value);
                }
            }
            return Ok(None);
        };
        let (TypeConstant::Integer(first), TypeConstant::Integer(last)) = (self.fold(lo, bindings)?, self.fold(hi, bindings)?) else {
            return Err(ConstFault::mistyped(iter, "a `for` range whose bounds are not integers"));
        };
        let end = if inclusive { last + 1 } else { last };
        let (mut trips, mark) = (0, self.arena_mark());
        for value in first..end {
            self.matches(pat, TypeConstant::Integer(value), iter, bindings)?;
            if let IterationOutcome::Done(value) = self.iterate(expr, body, &mut trips, mark, bindings)? {
                return Ok(value);
            }
        }
        Ok(None)
    }

    /// `place = value;` and `place op= value;` over a local: the local takes the value (§1.5.12). A
    /// compound operator reads the local and wraps as the type of the local does.
    fn exec_assign(&mut self, expr: BodyExpressionId, op: Option<crate::pom::BinaryOperator>, lhs: BodyExpressionId, rhs: BodyExpressionId, bindings: &Bindings) -> Result<(), ConstFault> {
        let target = self.design.inside_parentheses(lhs);
        if let Some(result) = self.assign_into(expr, target, op, rhs, bindings) {
            return result;
        }
        let BodyExpressionKind::Path(path) = &self.design.expression_node(target).kind else {
            return Err(ConstFault::mistyped(expr, "an assignment to something that is not a local, a field or an element"));
        };
        let Some(PomResolution::Declaration(local)) = self.design.path_node(*path).segments.last().map(|s| s.resolution) else {
            return Err(ConstFault::internal(expr, "an assignment to a name that is not a local reached lowering"));
        };
        let assigned = self.assigned_value(expr, op, target, rhs, bindings)?;
        self.locals.insert(local, assigned);
        Ok(())
    }

    // ---- patterns ----------------------------------------------------------------------------

    /// Whether `pat` takes any value without testing it: `_`, or a name that binds it whole.
    fn only_binds(&mut self, pat: PatternId) -> bool {
        match &self.design.pattern_node(pat).kind {
            BodyPatternKind::Wild => true,
            BodyPatternKind::Identifier { resolution, sub: None, .. } => self.named_constant(*resolution).is_none(),
            _ => false,
        }
    }

    /// Whether `value`, the value of `at`, matches `pat`; a match binds the names of the pattern
    /// into the locals.
    pub(super) fn matches(&mut self, pat: PatternId, value: TypeConstant, at: BodyExpressionId, bindings: &Bindings) -> Result<bool, ConstFault> {
        // a pattern that tests the value reads it; a binder and `_` carry it (`presence.rs`)
        if !self.only_binds(pat) {
            self.read_known(at, value)?;
        }
        if let Some(result) = self.matches_composite(pat, value, at, bindings) {
            return result;
        }
        let kind = self.design.pattern_node(pat).kind.clone();
        match &kind {
            BodyPatternKind::Wild | BodyPatternKind::Rest => Ok(true),
            BodyPatternKind::Identifier { resolution: res, sub, binding, .. } => match self.named_constant(*res) {
                Some((named, own)) => self.scalar_equal(own.as_ref(), value, named).ok_or_else(|| ConstFault::internal(at, "a pattern compared with no type that reads it")),
                None => {
                    if let Some(sub) = sub
                        && !self.matches(*sub, value, at, bindings)?
                    {
                        return Ok(false);
                    }
                    self.locals.insert(*binding, value);
                    Ok(true)
                }
            },
            BodyPatternKind::Literal(lit) => {
                let named = self.fold(*lit, bindings)?;
                // a `str` is compared by its text, which each value holds apart
                if matches!(self.typed(*lit), Some(CheckedType::Str)) {
                    let (_, subject) = self.held_text(at, value)?;
                    let (_, wanted) = self.held_text(*lit, named)?;
                    return Ok(subject == wanted);
                }
                self.scalar_equal(self.typed(*lit).as_ref(), value, named).ok_or_else(|| ConstFault::internal(at, "a pattern compared with no type that reads it"))
            }
            BodyPatternKind::Path(path) => match self.named_constant(self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution)) {
                Some((named, own)) => self.scalar_equal(own.as_ref(), value, named).ok_or_else(|| ConstFault::internal(at, "a pattern compared with no type that reads it")),
                None => Err(ConstFault::mistyped(at, "a path pattern that is not a constant or a unit variant")),
            },
            BodyPatternKind::Or(alternatives) => {
                for alternative in alternatives {
                    if self.matches(*alternative, value, at, bindings)? {
                        self.name_as_read(*alternative, alternatives);
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            BodyPatternKind::Range { low: lo, high: hi, inclusive } => {
                let own = lo.or(*hi).and_then(|bound| self.typed(bound));
                let low = lo.map(|bound| self.fold(bound, bindings)).transpose()?;
                let high = hi.map(|bound| self.fold(bound, bindings)).transpose()?;
                self.in_pattern_range(own.as_ref(), value, (low, high), *inclusive).ok_or_else(|| ConstFault::mistyped(at, "a range pattern over values that are not both integers or both floats"))
            }
            _ => Err(ConstFault::without_row(at, "this pattern in a const expression")),
        }
    }

    /// Holds each name `matched` bound, the first of `alternatives` that matches, under the declaration a read of the name
    /// resolves to: that of the alternative written last.
    fn name_as_read(&mut self, matched: PatternId, alternatives: &[PatternId]) {
        let Some(last) = alternatives.last().filter(|last| **last != matched) else { return };
        let mut read = self.design.names_read_from(*last);
        for (name, bound) in self.design.names_read_from(matched) {
            if let (Some(read), Some(value)) = (read.remove(&name), self.locals.get(&bound).copied()) {
                self.locals.insert(read, value);
            }
        }
    }

    /// The value of a `const` or a unit variant (its tag) a name resolves to, with the `const`'s type; `None` for any other.
    pub(in crate::elaboration) fn named_constant(&mut self, res: PomResolution) -> Option<(TypeConstant, Option<CheckedType>)> {
        let PomResolution::Declaration(decl) = res else { return None };
        match &self.design.declaration_data(decl).kind {
            DeclarationKind::Const(data) => {
                let own = data.value.and_then(|value| self.typed(value));
                Some((self.constant(decl).ok()?, own))
            }
            DeclarationKind::Variant(_) => super::EnumLayout::variant_tag(self.design, decl).map(|tag| (TypeConstant::Integer(tag), None)),
            _ => None,
        }
    }

    // ---- function values ---------------------------------------------------------------------

    /// The function `expr` is when it is one: a closure (capturing the locals as they are now), the
    /// name of a `fn`, or a local that holds a function.
    pub(super) fn fn_value_of(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<FnValue> {
        let expr = self.design.inside_parentheses(expr);
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Closure { params, body, .. } => Some(FnValue::Closure { site: expr, params: params.iter().map(|p| p.pattern).collect(), body: *body, captured: self.captured_by(expr), made: self.made_here(bindings) }),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => match self.design.declaration_data(decl).kind {
                    DeclarationKind::Fn(_) if self.types.instantiation(expr).is_some() => Some(FnValue::Instance { function: decl, site: expr, written: Arc::new(self.substitution.clone()) }),
                    DeclarationKind::Fn(_) => Some(FnValue::Named(decl)),
                    DeclarationKind::Binding(_) | DeclarationKind::FnParam(_) => self.locals.get(&decl).and_then(|value| self.held_function(*value)),
                    // a param bound to a function value holds its number (`callable_values.rs`)
                    DeclarationKind::Param(_) => bindings.get(decl).and_then(|number| self.function_of_callable(number)),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// What a closure written here reads besides its locals.
    pub(super) fn made_here(&self, bindings: &Bindings) -> Arc<MadeIn> {
        Arc::new(MadeIn { substitution: self.substitution.clone(), bindings: bindings.clone() })
    }

    /// What the closure `expr` captures where it is written: the locals it reads, by value (§1.5.14). A closure the check
    /// recorded no captures for copies every local, which holds the same values.
    fn captured_by(&self, expr: BodyExpressionId) -> BTreeMap<DeclarationId, TypeConstant> {
        match self.types.closure_captures(expr) {
            Some(names) => names.iter().filter_map(|name| self.locals.get(name).map(|value| (*name, *value))).collect(),
            None => self.locals.clone(),
        }
    }

    /// A call of the function value `function` with `arguments`: a `fn` as any call of it, a
    /// closure with its captured locals and its parameters bound. `return` in a closure returns from
    /// it.
    pub(super) fn apply_value(&mut self, expr: BodyExpressionId, function: FnValue, arguments: Vec<ControlArgument>, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match function {
            FnValue::Named(decl) => self.apply_function(expr, decl, arguments),
            FnValue::Instance { function, site, written } => {
                let outer = self.set_substitution((*written).clone());
                let result = self.enter_instance(site).and_then(|_| self.apply_function(expr, function, arguments));
                self.set_substitution(outer);
                result
            }
            FnValue::Closure { params, body, captured, made, .. } => {
                self.enter(expr)?;
                let mark = self.arena_mark();
                let outer = std::mem::replace(&mut self.locals, captured);
                // the generic arguments and params are those of where it was written, not of where it is called
                let caller = self.set_substitution(made.substitution.clone());
                let read = bindings.overlaid(&made.bindings);
                let bound = self.bind_parameters(expr, &params, arguments, &read);
                let result = match bound {
                    Ok(()) => crate::stack::Stack::deep(|| self.exec(body, &read)),
                    Err(fault) => Err(fault),
                };
                self.set_substitution(caller);
                self.depth -= 1;
                self.locals = outer;
                let value = self.returned(result)?;
                Ok(self.released(mark, value))
            }
        }
    }

    /// The parameters of a closure bound to its arguments, a function value as any other value.
    pub(super) fn bind_parameters(&mut self, expr: BodyExpressionId, params: &[PatternId], arguments: Vec<ControlArgument>, bindings: &Bindings) -> Result<(), ConstFault> {
        for (pat, argument) in params.iter().zip(arguments) {
            if !self.matches(*pat, argument.value, expr, bindings)? {
                return Err(ConstFault::panicked(expr, "a closure parameter pattern that does not match its argument"));
            }
        }
        Ok(())
    }

    /// Opens one more nested call: a panic past 1 024 (§1 rule 11).
    pub(super) fn enter(&mut self, expr: BodyExpressionId) -> Result<(), ConstFault> {
        if self.depth >= super::CALL_DEPTH {
            return Err(ConstFault::Panic { expression: expr, what: "a call nested deeper than 1 024 (§1 rule 11)".to_string() });
        }
        self.take_step(expr)?;
        self.depth += 1;
        Ok(())
    }

    /// The value a function or closure body gave: what it evaluated to, or what its `return`
    /// carried. A body that ends in a statement, or a bare `return;`, gives `()`: the check let it stand only where the result
    /// is `()` (§1.5.14, §3.2.16), and the call ran it for its panics.
    pub(super) fn returned(&mut self, result: Result<Option<TypeConstant>, ConstFault>) -> Result<TypeConstant, ConstFault> {
        let value = match result {
            Ok(value) => value,
            Err(ConstFault::Leaves { exit: FaultExit::Return, .. }) => self.leaving.take(),
            Err(fault) => return Err(fault),
        };
        Ok(value.unwrap_or_else(|| self.make(CompositeKind::Tuple, Vec::new())))
    }

    /// A call of a function of the reachable set, or of a function a local holds: its body
    /// evaluated over its arguments. Every other callee needs a run.
    pub(super) fn call(&mut self, expr: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if let Some(path) = self.design.include_str_argument(expr) {
            return self.include_str_value(expr, path, bindings);
        }
        match self.text_reader(expr) {
            Some(parser @ (LanguageItem::ParseTable | LanguageItem::ParseHex)) => return self.parse_array(expr, parser, args, bindings),
            Some(LanguageItem::LogicFunction) => return self.logic_value(expr, args, bindings),
            Some(LanguageItem::TableModel) => return self.table_model_value(expr, args, bindings),
            _ => {}
        }
        // a probe, a probe function's call included, has its value from the run (§14.1)
        if self.design.call_is_probe(expr) {
            return Err(ConstFault::Dynamic { expression: expr, what: "a probe".to_string() });
        }
        // `S::default()`, `T::default()`, `Default::default()` where a type is expected: the default of that type in this instance,
        // its written `impl` first, else built from its parts (`dispatch.rs`)
        if let Some(own) = self.default_read(expr) {
            return self.default_of_type(expr, &own, bindings);
        }
        // `W::f(..)`, `Self::f(..)`, `S::f(..)`: the function of the `impl` the instance chooses, or the trait's default for that
        // `impl`, run under what the dispatch binds, as a trait's constant is read (§3.7.1, §3.7.8)
        if let BodyExpressionKind::Call { callee, .. } = &self.design.expression_node(expr).kind
            && let Some(dispatched) = self.associated_item(*callee)?
        {
            let arguments = self.bound_arguments(expr, args, bindings)?;
            let outer = self.set_substitution(dispatched.substitution);
            let result = self.apply_function(expr, dispatched.item, arguments);
            self.set_substitution(outer);
            return result;
        }
        // `Tr::f(x, ..)` by path: the checker chose the `impl` function or the engine's row for the first argument, the receiver,
        // which runs as the method call `x.f(..)` does, as a body lowers it (§3.7.8)
        let is_method = matches!(self.types.callee(expr), Some(Callee::Method(_) | Callee::Bound { .. })) || self.types.method(expr).is_some();
        if is_method && let Some((receiver, rest)) = args.split_first() {
            return self.method(expr, *receiver, rest, bindings);
        }
        // `panic` on a path that runs at elaboration is the `E0104` of that path, with the text it names (§1 rule 11)
        if let Some(Callee::Core(LanguageItem::Panic)) = self.types.callee(expr)
            && let Some(message) = args.first()
        {
            let (_, text) = self.text_of_expression(*message, bindings)?;
            return Err(ConstFault::Panic { expression: expr, what: text.to_string() });
        }
        let function = self.called_function(expr, bindings)?;
        let arguments = self.bound_arguments(expr, args, bindings)?;
        let outer = self.enter_instance(expr)?;
        let result = self.apply_value(expr, function, arguments, bindings);
        self.leave_instance(outer);
        result
    }

    /// The function the call `expr` calls: a `fn` the checker named, else the function value its callee is (a local, a
    /// closure, a call whose result is a function). A core function and an instance have their value from the run.
    pub(super) fn called_function(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        match self.types.callee(expr) {
            // a core function of `std/core.msl` has its value from the run (§14)
            Some(Callee::Core(item)) if item.is_core_function() => return Err(ConstFault::Dynamic { expression: expr, what: "a call that is not a function".to_string() }),
            Some(Callee::Function(function)) => return Ok(FnValue::Named(function)),
            _ => {}
        }
        let callee = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { callee, .. } => Some(*callee),
            _ => None,
        };
        if let Some(function) = match callee {
            Some(callee) => self.function_value(callee, bindings)?,
            None => None,
        } {
            return Ok(function);
        }
        let what = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { class: crate::pom::CallClass::Instance { .. }, .. } => "the result of an instance",
            _ => "a call that is not a function",
        };
        Err(ConstFault::Dynamic { expression: expr, what: what.to_string() })
    }

    /// Enters the instance the call `expr` of a generic function is: its body is evaluated for the arguments the checker
    /// recorded, read under the instance being evaluated, so its const parameters are values in the body. The
    /// substitution it replaces, for `leave_instance`; `None` for a call of no generic function.
    pub(super) fn enter_instance(&mut self, expr: BodyExpressionId) -> Result<Option<crate::types::Substitution>, ConstFault> {
        let Some(instantiation) = self.types.instantiation(expr).cloned() else { return Ok(None) };
        // a type argument can nest as deep as the instantiation chain does (D7): the walk over it has its own stack
        crate::stack::Stack::wide(|| {
            let substitution = self.instantiation_substitution(expr, &instantiation)?;
            // an associated function of a generic `impl` with parameters of its own reads both (§3.8.5)
            let substitution = match self.types.callee(expr) {
                Some(Callee::Function(function)) => self.method_own_substitution(expr, function, Some(substitution.clone())).unwrap_or(substitution),
                _ => substitution,
            };
            Ok(Some(self.set_substitution(substitution)))
        })
    }

    /// Leaves the instance `enter_instance` entered, back to the substitution `outer` it replaced.
    pub(super) fn leave_instance(&mut self, outer: Option<crate::types::Substitution>) {
        if let Some(outer) = outer {
            // the substitution of the instance nests as deep as its walk did: it is dropped on a stack of its own too
            let inner = self.set_substitution(outer);
            crate::stack::Stack::wide(move || drop(inner));
        }
    }

    /// The arguments of the call `expr`, one per parameter of its callee in order, from the slots the checker's one binder
    /// recorded (§3.2), or from `written` in their order for a call it bound by position: a function value is
    /// itself, any other argument its value, `Some` of it where the checker read a plain value for an `Option` (§3.2.3), and
    /// a parameter left out is `Omittable::omitted()` of its type (§3.2.2).
    pub(super) fn bound_arguments(&mut self, expr: BodyExpressionId, written: &[BodyExpressionId], bindings: &Bindings) -> Result<Vec<ControlArgument>, ConstFault> {
        let slots: Vec<Option<BodyExpressionId>> = match self.types.binding(expr) {
            Some(slots) => slots.to_vec(),
            None => written.iter().copied().map(Some).collect(),
        };
        // the arguments run in the order written (§3.2.17), and are given in the order of the parameters
        let mut arguments = Vec::with_capacity(slots.len());
        for index in self.design.evaluation_order(expr, &slots) {
            let argument = match slots[index] {
                // a parameter left out is `Omittable::omitted()` of its type, which the checker named (§3.2.2)
                None => match self.types.omitted(expr, index).map(|omission| omission.item) {
                    Some(omitted) => ControlArgument { value: self.apply_function(expr, omitted, Vec::new())? },
                    None => return Err(ConstFault::Internal { expression: expr, what: "a parameter left out whose default the checker did not name".to_string() }),
                },
                // a function value is a value: an argument that holds one (`Y { g: |a| a * 2.0 }`) runs once, as any other
                Some(arg) => {
                    // an argument the body may not read: a probe does not need it until it is read (`presence.rs`)
                    let value = self.payload_of(|this| this.carried(arg, bindings))?;
                    let value = if self.types.implicit_some(arg) { self.optional(Some(value)) } else { value };
                    ControlArgument { value }
                }
            };
            arguments.push((index, argument));
        }
        arguments.sort_by_key(|(index, _)| *index);
        Ok(arguments.into_iter().map(|(_, argument)| argument).collect())
    }

    /// The body of the function `function` evaluated for `arguments`; a function reads no param of
    /// the caller.
    pub(super) fn apply_function(&mut self, expr: BodyExpressionId, function: DeclarationId, arguments: Vec<ControlArgument>) -> Result<TypeConstant, ConstFault> {
        let data = self.design.declaration_data(function);
        let DeclarationKind::Fn(f) = &data.kind else {
            return Err(ConstFault::mistyped(expr, "a call of a name that is not a function"));
        };
        let Some(body) = &f.body else {
            // the `encode` and the `decode` of a derived or a built-in layout move levels (§2 rule 8, `levels.rs`)
            if let Some(levels) = self.engine_repr_call(expr, function, &arguments) {
                return levels;
            }
            return Err(ConstFault::internal(expr, "a function without a body reached lowering"));
        };
        if self.types.instance_has_more_parts_than(self.limits.type_parts, function, &self.substitution) {
            let name = data.name.as_ref().map_or_else(String::new, |written| written.text.clone());
            return Err(ConstFault::Coded { expression: expr, code: ConstFault::PAST_A_LIMIT, message: self.limits.instance_type_message(&name), label: "an instance with a type past the limit" });
        }
        self.types.note_evaluated(function, &self.substitution);
        self.enter(expr)?;
        let mark = self.arena_mark();
        let frame = self.function_frame(function, arguments);
        let outer = std::mem::replace(&mut self.locals, frame);
        self.open_demands.push(function);
        let result = crate::stack::Stack::deep(|| self.exec_block(expr, &body.statements, &Bindings::new()));
        self.open_demands.pop();
        self.depth -= 1;
        self.locals = outer;
        let value = self.returned(result)?;
        Ok(self.released(mark, value))
    }

    /// `value`, the value a scope opened at `mark` gives, once what else the scope made is reclaimed (`arena_marks.rs`).
    fn released(&mut self, mark: ArenaMark, value: TypeConstant) -> TypeConstant {
        let mut kept = [value];
        self.release(mark, &mut kept);
        kept[0]
    }

    /// The locals a call of the function `function` starts with: each parameter bound to its argument.
    pub(super) fn function_frame(&self, function: DeclarationId, arguments: Vec<ControlArgument>) -> BTreeMap<DeclarationId, TypeConstant> {
        let data = self.design.declaration_data(function);
        let params = data.children.iter().copied().filter(|c| matches!(self.design.declaration_data(*c).kind, DeclarationKind::FnParam(_)));
        params.zip(arguments).map(|(param, argument)| (param, argument.value)).collect()
    }

    /// The value that holds the function value `function`: a composite of the kind `CompositeKind::Function` naming its entry
    /// in this evaluator's arena of functions.
    /// A named `fn` is held by one entry of the kept region however often it is read (`kept_region.rs`).
    pub(super) fn function_constant(&mut self, function: FnValue) -> TypeConstant {
        if let FnValue::Named(name) = function {
            if let Some(value) = self.named_functions.get(&name) {
                return *value;
            }
            let index = self.kept.push_function(function);
            let value = self.kept.push_composite(CompositeKind::Function(index), Vec::new());
            self.named_functions.insert(name, value);
            return value;
        }
        self.functions.push(function);
        self.make(CompositeKind::Function((self.functions.len() - 1) as u32), Vec::new())
    }

    /// The function value `value` holds, when it holds one.
    pub(super) fn held_function(&self, value: TypeConstant) -> Option<FnValue> {
        match self.composite_of(value)?.kind {
            CompositeKind::Function(index) if KeptRegion::holds(index) => self.kept.function(index).cloned(),
            CompositeKind::Function(index) => self.functions.get(index as usize).cloned(),
            _ => None,
        }
    }

    /// Whether `value` holds a function value, itself or in a part: such a value is the evaluator's own, no constant.
    pub(super) fn holds_function(&self, value: TypeConstant) -> bool {
        match self.composite_of(value) {
            Some(composite) => matches!(composite.kind, CompositeKind::Function(_)) || composite.parts.iter().any(|part| self.holds_function(*part)),
            None => false,
        }
    }

    /// What the parameters of the item of `instantiation`, made at `site`, are replaced by: each argument under the substitution of the
    /// instance being evaluated, a const expression folded to its value.
    pub(super) fn instantiation_substitution(&mut self, site: BodyExpressionId, instantiation: &crate::types::Instantiation) -> Result<crate::types::Substitution, ConstFault> {
        self.substitution_here(site, instantiation.item, &instantiation.arguments)
    }

    /// The substitution that gives the generic parameters of `item` the `arguments` the check recorded, each read under the
    /// instance being evaluated: a const argument the check wrote over the enclosing instance's parameters (`M = N` of an `impl`
    /// over `Int<M>` called inside `fn w<const N: usize>`) is the value it has here (§3.8.5). `E0180` for one the type of its parameter
    /// does not take, at the argument or else at the use `site`.
    pub(super) fn substitution_here(&mut self, site: BodyExpressionId, item: DeclarationId, arguments: &[GenericValue]) -> Result<crate::types::Substitution, ConstFault> {
        let given = arguments
            .iter()
            .map(|argument| match self.substitution.apply_value(argument) {
                GenericValue::Const(ConstTerm::Expression(expr)) => self.const_argument(expr).map(GenericValue::Const),
                GenericValue::Const(term @ (ConstTerm::Given(_) | ConstTerm::Placed(_))) => Ok(GenericValue::Const(self.number_of(&term).map_or(term, ConstTerm::Value))),
                other => Ok(other),
            })
            .collect::<Result<Vec<GenericValue>, ConstFault>>()?;
        let signature = crate::types::GenericSignature::of(self.design, item);
        // what the check left to the instantiation: an item read through a template has its type here (§8.4.8)
        if let Some((index, message)) = signature.refused_constant(&given) {
            let expression = match arguments.get(index) {
                Some(GenericValue::Const(ConstTerm::Expression(expression))) => *expression,
                _ => site,
            };
            return Err(ConstFault::Coded { expression, code: "E0180", message, label: "a const argument of another type" });
        }
        Ok(crate::types::Substitution::of(&signature, &given))
    }

    /// The value the const expression `expr` has in the instance being evaluated (§3.8.5), the one rule for a const argument
    /// and a width in every position: folded off its tokens, else evaluated (`{two() * N + 1}`). An expression over a
    /// parameter nothing binds here stays the expression it is.
    pub(super) fn const_argument(&mut self, expr: BodyExpressionId) -> Result<ConstTerm, ConstFault> {
        if let Some(count) = self.integer(expr).and_then(|count| i128::try_from(count).ok()) {
            return Ok(ConstTerm::Value(count));
        }
        // a param of the module is read as the frame binds it, a `bool` and a negative number too
        let bindings = self.frame_params().clone();
        match self.fold(expr, &bindings) {
            Ok(TypeConstant::Integer(value)) => Ok(ConstTerm::Value(value)),
            Ok(TypeConstant::Bool(flag)) => Ok(ConstTerm::Bool(flag)),
            Ok(_) => Err(ConstFault::mistyped(expr, "a const argument or a width is an integer or a `bool`, and this one is neither (§3.8.3)")),
            Err(ConstFault::UnboundParam { .. }) => Ok(ConstTerm::Expression(expr)),
            Err(fault) => Err(fault),
        }
    }
}
