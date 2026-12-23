//! Tangent statements beside the statements of a function (§14.2.3).
//!
//! The tangent of a statement is a statement beside it, under the same control flow: `let x = e` gains `let dx = de`,
//! `x = e` (of a local, a field or an element) gains `dx = de` before it, and a `while`, a `loop`, a `for`, a `break`,
//! a `continue` and an early `return` run as written, each carrying its tangent: a loop whose value holds an `f64`
//! breaks with the value and its tangent, a `return` returns what the function being written returns. The tangent is
//! that of the computation as it ran.
//!
//! The expression rules of the differentiator read an expression more than once (the product rule reads both
//! factors), so they apply to a *pure* expression only: one with no statement and no control. [`Differentiation::flatten`]
//! makes an expression pure by writing its statements and its control flow out to the statement list being written,
//! before it, and binding what they yield to a local whose tangent local is bound beside it. A call of a function whose
//! tangent function it calls is flattened too, so that call runs once and both halves of its pair are bound. A pattern
//! `let` and an `if let` are `let`s of the parts of a composite and choices over them, so they need no rule of their own.
//!
//! A function body and the `analog` block are written in place, each expression read by one parent (`forward`); `flatten` writes the
//! statements of the prefix of the block again after it (`FrameKind::Block`).

use std::collections::{BTreeMap, BTreeSet};

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BinaryOp, DispatchArm, EmitField, Expression, IrOrigin, Local, Place, Projection, Statement, ValueType};

use super::block::Written;
use super::dispatch::Dispatch;
use super::need::Need;
use super::point::HeldAtPoint;
use super::shape::{Part, Tangent, TangentShape};
use super::{Differentiation, NotDifferentiable};

/// What a frame writes tangent statements for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameKind {
    /// The body of a function: its records are written, a call of a tangent function is bound once.
    Function,
    /// The statement prefix of the `analog` block, once per leaf: the unit computes values only, so a contribution, a
    /// commit, a bound step and a record of the prefix are not written again.
    Block,
    /// The statements of the `analog` block themselves, walked once per variable: the tangent statements a `ddx` reads are
    /// written among them (`forward`).
    Body,
}

/// Where a `return` goes, in the code being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReturnExit {
    /// Out of a closure written where it is called: a `break` of the loop its body runs in, this many loops deep (§1.5.15).
    Break(usize),
    /// Out of the function being written, of a closure called as one (`closure_call`) or of an arm that yields its value with its
    /// tangent: with the pair of both.
    Pair,
    /// Out of code whose tangent is not asked, with its value.
    Plain,
}

/// The tangent statement beside a statement: what an earlier walk wrote for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TangentStatement {
    /// The tangent local it writes; `None` for a tangent that is 0 and held in no local.
    pub(crate) slot: Option<u32>,
    /// Whether the tangent it gives is 0.
    pub(crate) zero: bool,
}

/// A walk over the expressions reached from one through operands, which gives each once however many parents read it.
struct OperandWalk {
    /// The expressions met and not given yet.
    open: Vec<ExpressionId>,
    /// Every expression met.
    met: BTreeSet<ExpressionId>,
}

impl OperandWalk {
    /// The walk from `root`.
    fn from(root: ExpressionId) -> Self {
        OperandWalk { open: vec![root], met: BTreeSet::from([root]) }
    }

    /// The next expression of the walk, whose operands [`OperandWalk::follow`] adds.
    fn next(&mut self) -> Option<ExpressionId> {
        self.open.pop()
    }

    /// Adds `operands` to what the walk gives, but for those it has met.
    fn follow(&mut self, operands: Vec<ExpressionId>) {
        for operand in operands {
            if self.met.insert(operand) {
                self.open.push(operand);
            }
        }
    }
}

/// What the scan of a frame has found: the locals bound more than once, the locals held, and the closures to scan.
struct Scan {
    /// How many times each local is bound by a `let`.
    bindings: BTreeMap<u32, usize>,
    /// The value of the `let` of each local met last.
    values: BTreeMap<u32, ExpressionId>,
    /// The locals held from their first binding.
    held: BTreeSet<u32>,
    /// The params of the closures met and the locals their bodies bind, each with the number of `let`s written for it.
    per_call: BTreeMap<u32, usize>,
    /// The bodies of the closures met, scanned as code that runs once per call.
    closures: Vec<ExpressionId>,
}

impl Scan {
    /// Walks the expressions `open` and everything under them. With `repeated` the code runs once per call of a closure.
    fn walk(&mut self, builder: &IrBuilder, mut open: Vec<ExpressionId>, repeated: bool) {
        let mut seen = BTreeSet::new();
        while let Some(expression) = open.pop() {
            if !seen.insert(expression) {
                continue;
            }
            let Some(kind) = builder.expression_kind(expression) else { continue };
            if let Expression::Closure { params, body } = kind {
                for param in params {
                    self.per_call.entry(*param).or_default();
                }
                self.closures.push(*body);
                continue;
            }
            open.extend(kind.operands());
            for statement in kind.statements() {
                self.note_statement(builder, *statement, repeated, &mut open);
            }
        }
    }

    /// Counts the binding of `statement` and queues its operands: a local assigned is held at once, one bound again later
    /// is held from its first binding, and one bound in code that runs once per call is bound again by every call.
    fn note_statement(&mut self, builder: &IrBuilder, statement: StatementId, repeated: bool, open: &mut Vec<ExpressionId>) {
        match builder.statement_kind(statement) {
            Some(Statement::Let { local, initial_value }) => {
                self.values.insert(*local, *initial_value);
                *self.bindings.entry(*local).or_default() += if repeated { 2 } else { 1 };
                if repeated {
                    *self.per_call.entry(*local).or_default() += 1;
                }
            }
            Some(Statement::Assign { place, .. }) => {
                self.held.insert(place.local);
            }
            _ => {}
        }
        open.extend(builder.statement_kind(statement).map(Statement::operands).unwrap_or_default());
    }
}

/// The locals of the function or of the `analog` block being written, and the statement list its tangent statements go to.
pub(crate) struct TangentFrame {
    /// What the frame writes statements for.
    pub(crate) kind: FrameKind,
    /// The locals of the function being written: the original's, then the tangent locals and the temporaries.
    pub(crate) locals: Vec<Local>,
    /// The tangent local of each local whose tangent is held in one.
    pub(crate) tangent_of: BTreeMap<u32, u32>,
    /// The function value each local is bound to, by the `let` that bound it, when the differentiator can name its leaves
    /// (`dispatch`): a call of the local runs the leaf it holds where it stands.
    pub(crate) function_values: BTreeMap<u32, ExpressionId>,
    /// The locals written more than once (assigned, declared mutable, or bound by more than one `let`): their tangent
    /// is held in a local from their first binding, zero or not.
    held: BTreeSet<u32>,
    /// The held locals bound again only by each call of their closure (its params and the locals its body binds once): every
    /// read of one follows the binding of the same call, so its tangent is that of the binding, 0 where the argument is
    /// constant, never one held from another call.
    per_call: BTreeSet<u32>,
    /// The statements written so far into the innermost statement list.
    pub(crate) written: Vec<StatementId>,
    /// Whether each enclosing loop, innermost last, breaks with a value that holds an `f64`.
    pub(crate) loops: Vec<bool>,
    /// The loops each closure body written where it is called runs in (`closure_exit`), by the loop expression: a `return` of the
    /// closure breaks out of it.
    pub(crate) exit_loops: BTreeSet<ExpressionId>,
    /// Where a `return` goes, innermost last: one entry per closure and per arm of a dispatch around the code being written.
    pub(crate) closure_exits: Vec<ReturnExit>,
    /// The calls of a closure whose `return` sits inside a loop of its body (`closure_exit`): the closure is called as one,
    /// returning its value with its tangent, so each `return` leaves it from any loop, as a function's does.
    pub(crate) closure_calls: BTreeSet<ExpressionId>,
    /// What the held locals hold at the point being written (`point.rs`).
    pub(crate) point: HeldAtPoint,
    /// Whether a read of a held local whose tangent is 0 at the point reads 0: set while a call of a function value decides
    /// whether its arguments move.
    pub(crate) reading_point: bool,
    /// Whether expressions are walked at their own ids and written as trees (`forward`): the frame of a function, whose body is a
    /// copy, and that of the block itself. The prefix frame reads expressions others hold, so it writes new ones over them.
    pub(crate) trees: bool,
    /// How many pieces of code around the point were made by the walk or copied for it: every statement of them gets a tangent.
    pub(crate) unread: usize,
    /// What the `ddx` of the block read.
    need: Need,
    /// The locals the code binds by a `let`.
    bound: BTreeSet<u32>,
    /// The value of a `let` of each of them, and of each temporary of this walk.
    pub(crate) values: BTreeMap<u32, ExpressionId>,
    /// The tangents written against the variable, by this walk and by those before it.
    pub(crate) written_tangents: Written,
    /// The tangent locals this walk made: the tangent of one is the next walk's.
    pub(crate) deferred: BTreeSet<u32>,
    /// The locals that hold the pair of a value and its tangent, made by this walk.
    pub(crate) pairs: BTreeSet<u32>,
    /// The expression being bound and the local that holds it: a rule that reads its value reads the local.
    pub(crate) root: Option<(ExpressionId, u32)>,
    /// The tangent locals whose `let` stands further on in the statements being written, each beside the `let` of a local written.
    pub(crate) pending: BTreeSet<u32>,
    /// The tangent statements that read one of `pending`, to be written once it is bound: the tangent local and its value.
    pub(crate) waiting: Vec<(u32, ExpressionId)>,
    /// Whether walking each expression asked so far writes a statement that changes a local (`forward`).
    pub(crate) changing: BTreeMap<ExpressionId, bool>,
    /// How many tangent statements were written.
    pub(crate) tangent_statements: usize,
}

impl TangentFrame {
    /// The frame of a function with the locals `locals` whose body is `body`.
    pub(crate) fn of_function(builder: &IrBuilder, locals: Vec<Local>, body: ExpressionId) -> Self {
        let mut frame = Self::scanned(builder, FrameKind::Function, locals, &[], Some(body));
        frame.trees = true;
        frame
    }

    /// The frame of the `analog` block itself, for one walk of `statements` and of `last` against a variable: `need` says what its
    /// `ddx` read, and `written` what the walks before it wrote against the variable.
    pub(crate) fn of_body(builder: &IrBuilder, locals: Vec<Local>, statements: &[StatementId], last: Option<ExpressionId>, need: Need, mut written: Written) -> Self {
        let mut frame = Self::scanned(builder, FrameKind::Body, locals, statements, last);
        frame.trees = true;
        frame.need = need;
        frame.tangent_of = std::mem::take(&mut written.tangent_of);
        frame.written_tangents = written;
        frame
    }

    /// The locals of `statements` and `last` bound or written more than once.
    pub(crate) fn held_in(builder: &IrBuilder, locals: &[Local], statements: &[StatementId], last: Option<ExpressionId>) -> BTreeSet<u32> {
        Self::scanned(builder, FrameKind::Body, locals.to_vec(), statements, last).held
    }

    /// The locals, the statements, what was written against the variable, and how many tangent statements were.
    pub(crate) fn into_block(self) -> (Vec<Local>, Vec<StatementId>, Written, usize) {
        (self.locals, self.written, Written { tangent_of: self.tangent_of, ..self.written_tangents }, self.tangent_statements)
    }

    /// The frame of the `analog` block with the locals `locals`, for the expression `expression` read after the
    /// statements `prefix`.
    pub(crate) fn of_block(builder: &IrBuilder, locals: Vec<Local>, prefix: &[StatementId], expression: ExpressionId) -> Self {
        Self::scanned(builder, FrameKind::Block, locals, prefix, Some(expression))
    }

    /// The frame of `kind` with the locals `locals`, its held locals found in `prefix` and in `body`.
    fn scanned(builder: &IrBuilder, kind: FrameKind, locals: Vec<Local>, prefix: &[StatementId], body: Option<ExpressionId>) -> Self {
        let mut scan = Scan { bindings: BTreeMap::new(), values: BTreeMap::new(), held: locals.iter().enumerate().filter(|(_, local)| local.mutable).map(|(index, _)| index as u32).collect(), per_call: BTreeMap::new(), closures: Vec::new() };
        let mut open: Vec<ExpressionId> = body.into_iter().collect();
        for statement in prefix {
            scan.note_statement(builder, *statement, false, &mut open);
        }
        scan.walk(builder, open, false);
        // a closure runs once per call, so its params and the locals it binds are bound again by every call
        while let Some(closure) = scan.closures.pop() {
            scan.walk(builder, vec![closure], true);
        }
        // a local assigned, declared mutable or bound by more than one `let` of the code is held for that, not per call
        let per_call = scan.per_call.iter().filter(|(local, lets)| **lets <= 1 && scan.bindings.get(*local).copied().unwrap_or(0) == 2 * **lets && !scan.held.contains(*local)).map(|(local, _)| *local).collect();
        let bound = scan.bindings.keys().copied().collect();
        let mut held = scan.held;
        // a closure's params and the locals its body binds are bound again by every call
        held.extend(scan.per_call.keys().copied());
        held.extend(scan.bindings.into_iter().filter(|(_, count)| *count > 1).map(|(local, _)| local));
        TangentFrame { kind, locals, tangent_of: BTreeMap::new(), function_values: BTreeMap::new(), held, per_call, written: Vec::new(), loops: Vec::new(), exit_loops: BTreeSet::new(), closure_exits: Vec::new(), closure_calls: BTreeSet::new(), point: HeldAtPoint::default(), reading_point: false, trees: false, unread: 0, need: Need::default(), bound, values: scan.values, written_tangents: Written::default(), deferred: BTreeSet::new(), pairs: BTreeSet::new(), root: None, pending: BTreeSet::new(), waiting: Vec::new(), changing: BTreeMap::new(), tangent_statements: 0 }
    }

    /// Whether `local` is held from its first binding: a read of it is bound before a statement written after it may change it.
    pub(crate) fn holds(&self, local: u32) -> bool {
        self.held.contains(&local)
    }

    /// The value `local` holds wherever it is read, when one `let` alone gives it one.
    pub(crate) fn bound_once(&self, local: u32) -> Option<ExpressionId> {
        if self.held.contains(&local) { None } else { self.values.get(&local).copied() }
    }

    /// Whether the tangent of `local` is held in a local from its first binding: a held local not bound again only per call.
    pub(crate) fn holds_tangent(&self, local: u32) -> bool {
        self.held.contains(&local) && !self.per_call.contains(&local)
    }

    /// Notes that the held `local` was written here, holding `function` and a tangent that is 0 when `zero` (`point.rs`); a
    /// local bound once needs no note, its `let` says what it holds.
    pub(crate) fn note_written(&mut self, local: u32, function: Option<ExpressionId>, zero: bool) {
        if self.holds(local) {
            self.point.note(local, function, zero);
        }
    }

    /// Whether the code binds `local` by a `let`.
    pub(crate) fn is_bound(&self, local: u32) -> bool {
        self.bound.contains(&local)
    }

    /// Whether a `ddx` reads the tangent of what `statement` writes.
    pub(crate) fn needs(&self, statement: StatementId) -> bool {
        self.unread > 0 || self.need.statements.contains(&statement)
    }

    /// Whether `expression` holds a `ddx` against the variable, or a statement one reads.
    pub(crate) fn works(&self, expression: ExpressionId) -> bool {
        self.unread > 0 || self.need.work.contains(&expression)
    }

    /// Whether an arm of the dispatch `expression` reads the tangent of what its leaf captured.
    pub(crate) fn reads_captures(&self, expression: ExpressionId) -> bool {
        self.unread > 0 || self.need.captures.contains(&expression)
    }

    /// Whether the tangent local of an assigned local is declared beside `statement`, its `let`.
    pub(crate) fn declares(&self, statement: StatementId) -> bool {
        self.need.declared.contains(&statement)
    }

    /// The type of `local`.
    pub(crate) fn local_type(&self, local: u32) -> ValueType {
        self.locals.get(local as usize).map_or(ValueType::Unit, |local| local.value_type.clone())
    }

    /// Where a `return` goes at the point being written.
    pub(crate) fn return_exit(&self) -> ReturnExit {
        let outside = if self.kind == FrameKind::Function { ReturnExit::Pair } else { ReturnExit::Plain };
        self.closure_exits.last().copied().unwrap_or(outside)
    }

    /// Notes that the tangent of `local` is what `slot` holds, 0 for `None`.
    pub(crate) fn note_tangent(&mut self, local: u32, slot: Option<u32>) {
        match slot {
            Some(slot) => self.tangent_of.insert(local, slot),
            None => self.tangent_of.remove(&local),
        };
        self.written_tangents.known.insert(local);
    }

    /// Notes that the tangent of `local` is what `slot`, a local made for it here, holds.
    pub(crate) fn hold_tangent(&mut self, local: u32, slot: u32) {
        self.note_tangent(local, Some(slot));
        self.deferred.insert(slot);
    }
}

impl Differentiation<'_> {
    /// The frame of the function being written; outside a function, the refusal of a local.
    pub(crate) fn frame_mut(&mut self, origin: &IrOrigin) -> Result<&mut TangentFrame, NotDifferentiable> {
        self.frame.as_mut().ok_or_else(|| NotDifferentiable { form: "a local outside a function", origin: origin.clone(), pass: None })
    }

    /// The tangent of `value` where it stands, a held local read with the tangent its last binding gave it when that is 0
    /// (`point.rs`): what a call of a function value reads to decide whether its arguments move.
    pub(crate) fn tangent_at_point(&mut self, value: ExpressionId) -> Result<Tangent, NotDifferentiable> {
        let origin = self.origin_of(value);
        self.frame_mut(&origin)?.reading_point = true;
        let tangent = self.tangent(value);
        self.frame_mut(&origin)?.reading_point = false;
        tangent
    }

    /// Appends `statement` to the statement list being written.
    pub(crate) fn write(&mut self, statement: Statement, origin: &IrOrigin) -> Result<StatementId, NotDifferentiable> {
        let id = self.builder.statement(statement);
        self.frame_mut(origin)?.written.push(id);
        Ok(id)
    }

    /// A new local of the function being written, of `value_type`, named `name`.
    pub(crate) fn fresh_local(&mut self, name: String, value_type: ValueType, mutable: bool, origin: &IrOrigin) -> Result<u32, NotDifferentiable> {
        let frame = self.frame_mut(origin)?;
        frame.locals.push(Local { name, value_type, mutable });
        Ok(frame.locals.len() as u32 - 1)
    }

    /// The tangent local of `local`: the one already made for a local held from its first binding, else a new one.
    pub(crate) fn tangent_slot(&mut self, local: u32, origin: &IrOrigin) -> Result<u32, NotDifferentiable> {
        let frame = self.frame_mut(origin)?;
        if frame.holds_tangent(local)
            && let Some(slot) = frame.tangent_of.get(&local)
        {
            return Ok(*slot);
        }
        let (name, value_type) = frame.locals.get(local as usize).map_or(("d".to_string(), ValueType::F64), |l| (format!("d{}", l.name), l.value_type.clone()));
        let mutable = frame.holds_tangent(local);
        let slot = self.fresh_local(name, value_type, mutable, origin)?;
        self.frame_mut(origin)?.hold_tangent(local, slot);
        Ok(slot)
    }

    /// The value of `body`, the body of the function being written, with its tangent: the statements of `entry`, then
    /// those `body` writes out, then the pair of the value and its tangent.
    pub(crate) fn function_body(&mut self, body: ExpressionId, entry: Vec<StatementId>, body_type: &ValueType) -> Result<ExpressionId, NotDifferentiable> {
        let origin = self.origin_of(body);
        self.frame_mut(&origin)?.written = entry;
        let flat = self.flat_all(body)?;
        let value = self.pair_of(body, flat)?;
        let statements = std::mem::take(&mut self.frame_mut(&origin)?.written);
        if statements.is_empty() {
            return Ok(value);
        }
        Ok(self.add_expression(Expression::Block { statements, value: Some(value) }, body_type.clone(), &origin))
    }

    /// Whether a call of a function with a tangent function is bound once with its tangent (the frame of a function): the
    /// block frame reads both halves of a call where it stands.
    fn binds_calls(&self) -> bool {
        self.frame.as_ref().is_some_and(|frame| frame.kind == FrameKind::Function)
    }

    /// The tangent of `expression` read after the statements `prefix` of the `analog` block: its tangent statements,
    /// the locals they bind, and the tangent as the value of the block they make. `expression` is made pure first.
    pub(crate) fn block_value(&mut self, prefix: &[StatementId], expression: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        let origin = self.origin_of(expression);
        for statement in prefix {
            self.statement(*statement)?;
        }
        let value = self.flatten(expression)?;
        let tangent = self.tangent(value)?;
        let tangent = self.written_tangent(tangent, value, &origin);
        let statements = std::mem::take(&mut self.frame_mut(&origin)?.written);
        if statements.is_empty() {
            return Ok(tangent);
        }
        let tangent_type = self.type_of(tangent);
        Ok(self.add_expression(Expression::Block { statements, value: Some(tangent) }, tangent_type, &origin))
    }

    /// Whether `expression` is pure: it holds no statement, no loop, no `break`, `continue` or `return`, and inside a
    /// frame no call that calls a tangent function (a closure's body is not read: it runs where the closure is called).
    pub(crate) fn is_pure(&self, expression: ExpressionId) -> bool {
        self.walk_is_pure(&mut OperandWalk::from(expression))
    }

    /// [`Differentiation::is_pure`] of the expression `walk` starts from; `walk` then holds what the answer read.
    fn walk_is_pure(&self, walk: &mut OperandWalk) -> bool {
        while let Some(at) = walk.next() {
            let Some(kind) = self.builder.expression_kind(at) else { continue };
            match kind {
                Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) => return false,
                // a closure is a value: its body runs where it is called
                Expression::Closure { .. } => {}
                Expression::Block { statements, .. } if !statements.is_empty() => return false,
                Expression::Call { function, .. } if self.binds_calls() && self.calls_a_tangent_function(*function) => return false,
                // a call of a function value whose leaves the frame can name, whose result carries a tangent, is written out
                // where it stands (`dispatch`); a call of a value it cannot is read as it is (`Differentiation::value_call`)
                Expression::CallValue { callee, .. } if self.frame.is_some() && self.carries(&self.type_of(at)) && self.dispatch_of(*callee).is_some() => return false,
                _ => walk.follow(kind.operands()),
            }
        }
        true
    }

    /// The function value `value` holds, as an expression that names its leaves whatever is written after it: `value` itself
    /// when it reads no held local of a function type, what a held local holds here when it is a read of one (`point.rs`),
    /// and `None` when the leaves are not named or a held function value it reads may change before the call.
    pub(crate) fn frozen_function(&self, value: ExpressionId) -> Option<ExpressionId> {
        self.dispatch_of(value)?;
        let frame = self.frame.as_ref()?;
        if let Some(Expression::Local(local)) = self.builder.expression_kind(value)
            && frame.holds(*local)
        {
            return frame.point.function_value(*local);
        }
        // a closure's body runs where it is called, over its params and the copies of what it captured
        let held_function = |local: u32| frame.holds(local) && matches!(frame.locals.get(local as usize).map(|l| &l.value_type), Some(ValueType::Fn(..)));
        let mut walk = OperandWalk::from(value);
        while let Some(at) = walk.next() {
            match self.builder.expression_kind(at) {
                Some(Expression::Local(local)) if held_function(*local) => return None,
                Some(Expression::Closure { .. }) | None => {}
                Some(kind) => walk.follow(kind.operands()),
            }
        }
        Some(value)
    }

    /// Whether `expression` reads a local held from its first binding, which a statement written after it may change.
    pub(crate) fn reads_held_local(&self, expression: ExpressionId) -> bool {
        let Some(frame) = &self.frame else { return false };
        let mut walk = OperandWalk::from(expression);
        while let Some(at) = walk.next() {
            match self.builder.expression_kind(at) {
                Some(Expression::Local(local)) if frame.holds(*local) => return true,
                Some(kind) => walk.follow(kind.operands()),
                None => {}
            }
        }
        false
    }

    /// `expression` as a pure expression of the same value: its statements and its control flow are written out to the
    /// statement list being written, with their tangent statements, and what they yield is bound to a local.
    pub(crate) fn flatten(&mut self, expression: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        if self.is_pure(expression) {
            return Ok(expression);
        }
        let kind = self.builder.expression_kind(expression).cloned().unwrap_or(Expression::Unit);
        let (value_type, origin) = (self.type_of(expression), self.origin_of(expression));
        match kind {
            Expression::Block { statements, value } => {
                for statement in statements {
                    self.statement(statement)?;
                }
                match value {
                    Some(value) => self.flatten(value),
                    None => Ok(self.unit(&origin)),
                }
            }
            Expression::Loop { body } => {
                let repeated = self.repeat_loop(expression, &body, &value_type, &origin)?;
                self.bind_result(repeated, &value_type, &origin)
            }
            Expression::While { condition, body } => {
                let condition = self.inline(condition)?;
                let body = self.loop_body(&body, false, &origin)?;
                let looped = self.add_expression(Expression::While { condition, body }, ValueType::Unit, &origin);
                self.write(Statement::Expression(looped), &origin)?;
                Ok(self.unit(&origin))
            }
            Expression::ForRange { local, low, high, inclusive, reverse, body } => {
                let (low, high) = (self.flatten(low)?, self.flatten(high)?);
                let body = self.loop_body(&body, false, &origin)?;
                let looped = self.add_expression(Expression::ForRange { local, low, high, inclusive, reverse, body }, ValueType::Unit, &origin);
                self.write(Statement::Expression(looped), &origin)?;
                Ok(self.unit(&origin))
            }
            Expression::Break(_) | Expression::Continue | Expression::Return(_) => self.exit(expression, &kind, &value_type, &origin),
            Expression::If { condition, then, otherwise } => {
                let condition = self.flatten(condition)?;
                let carries = self.carries(&value_type);
                let (then, otherwise) = (self.inline_arm(then, carries)?, self.inline_arm(otherwise, carries)?);
                let chosen_type = self.yield_type(&value_type);
                let chosen = self.add_expression(Expression::If { condition, then, otherwise }, chosen_type, &origin);
                self.bind_result(chosen, &value_type, &origin)
            }
            // a choice over leaves is written out as an `if` is: each arm in a statement list of its own
            Expression::Dispatch { value, arms } => {
                let value = self.flatten(value)?;
                let carries = self.carries(&value_type);
                // the tangent of what the value holds, which each arm reads its captures' tangents from
                let held = if carries { self.tangent(value)? } else { Tangent::Zero };
                let mut inlined = Vec::with_capacity(arms.len());
                for (variant, arm) in arms.into_iter().enumerate() {
                    let lets = self.capture_tangents(held, variant as u32, &arm.environment, &origin)?;
                    let body = self.inline_arm(arm.body, carries)?;
                    inlined.push(DispatchArm { environment: arm.environment, body: self.under(lets, body, &origin) });
                }
                let chosen_type = self.yield_type(&value_type);
                let chosen = self.add_expression(Expression::Dispatch { value, arms: inlined }, chosen_type, &origin);
                self.bind_result(chosen, &value_type, &origin)
            }
            Expression::Binary { operator: operator @ (BinaryOp::And | BinaryOp::Or), left, right } => {
                let left = self.flatten(left)?;
                let right = self.inline(right)?;
                let joined = self.add_expression(Expression::Binary { operator, left, right }, value_type.clone(), &origin);
                self.bind(joined, &origin)
            }
            Expression::CallValue { callee, .. } if self.frame.as_ref().is_some_and(|frame| frame.closure_calls.contains(&expression)) => self.closure_call(callee, &value_type, &origin),
            Expression::CallValue { callee, arguments } => self.called_value(callee, &arguments, &value_type, &origin),
            Expression::Call { function, .. } if self.calls_a_tangent_function(function) => self.called(&kind, &value_type, &origin),
            other => self.flatten_operands(&other, &value_type, &origin),
        }
    }

    /// A form whose operands are all evaluated, in order, with its impure operands made pure. An operand read before an
    /// impure one is bound first when it reads a local the impure one's statements may change.
    fn flatten_operands(&mut self, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let flat = self.flatten_list(&kind.operands(), origin)?;
        let rebuilt = kind.with_operands(&flat).ok_or_else(|| NotDifferentiable { form: "a form whose operands cannot be replaced", origin: origin.clone(), pass: None })?;
        Ok(self.add_expression(rebuilt, value_type.clone(), origin))
    }

    /// `operands`, evaluated in order, each made pure. An operand read before an impure one is bound first when it reads a
    /// local the impure one's statements may change.
    fn flatten_list(&mut self, operands: &[ExpressionId], origin: &IrOrigin) -> Result<Vec<ExpressionId>, NotDifferentiable> {
        let mut flat: Vec<ExpressionId> = Vec::with_capacity(operands.len());
        for operand in operands {
            if !self.is_pure(*operand) {
                for earlier in flat.iter_mut() {
                    if self.reads_held_local(*earlier) {
                        *earlier = self.bind(*earlier, origin)?;
                    }
                }
            }
            flat.push(self.flatten(*operand)?);
        }
        Ok(flat)
    }

    /// The call `callee(arguments)` of a function value, written where it stands (`dispatch`): a call of a named function is
    /// that call, a call of a closure binds its params to the arguments, with their tangents, and runs its body in the frame,
    /// so what the closure captured keeps its tangent, and a callee chosen at run time is the same choice over the calls of
    /// its leaves, the arguments bound once before it, none of which may move (§14.2.3, the one refusal). A call of a value whose
    /// leaves the frame cannot name is made pure and read as it is (`Differentiation::value_call`).
    fn called_value(&mut self, callee: ExpressionId, arguments: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        match self.dispatch_of(callee) {
            Some(Dispatch::Function(function)) => {
                let call = self.add_expression(Expression::Call { function, arguments: arguments.to_vec() }, value_type.clone(), origin);
                self.flatten(call)
            }
            Some(Dispatch::Closure { params, body }) if params.len() == arguments.len() => {
                let values = self.flatten_list(arguments, origin)?;
                for (param, value) in params.iter().zip(values) {
                    self.bind_local(*param, value, origin)?;
                }
                let body = self.closure_exit(body, value_type, origin)?;
                self.flatten(body)
            }
            Some(dispatch) if !dispatch.is_leaf() => {
                // a value chosen at run time is a `fn` pointer of the source: an argument that moves has no `f'` to be given
                // to (§14.2.3, the one refusal), and the call carries the tangent of what its leaves captured
                let mut values = self.flatten_list(arguments, origin)?;
                for value in &values {
                    if self.tangent_at_point(*value)? != Tangent::Zero {
                        return Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None });
                    }
                }
                // every leaf reads the arguments: each is computed once
                for value in values.iter_mut() {
                    if !matches!(self.builder.expression_kind(*value), Some(Expression::Local(_) | Expression::Real(_) | Expression::Integer(_) | Expression::Bool(_))) {
                        *value = self.bind(*value, origin)?;
                    }
                }
                let call = self.call_through(&dispatch, &values, value_type, origin)?;
                self.flatten(call)
            }
            Some(_) => Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None }),
            // a value whose leaves the frame cannot name (a local a loop assigned, read through the block that replays it) is
            // made pure and called as it is: its tangent is the callee's tangent with the arguments held (`value_call`)
            None => {
                let operands: Vec<ExpressionId> = std::iter::once(callee).chain(arguments.iter().copied()).collect();
                let flat = self.flatten_list(&operands, origin)?;
                let Some((callee, arguments)) = flat.split_first() else {
                    return Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None });
                };
                if self.dispatch_of(*callee).is_some() {
                    return self.called_value(*callee, arguments, value_type, origin);
                }
                Ok(self.add_expression(Expression::CallValue { callee: *callee, arguments: arguments.to_vec() }, value_type.clone(), origin))
            }
        }
    }

    /// The tangent of the closure `|params| body`: the closure of the same params whose body is the tangent of `body` with
    /// the params held, its tangent statements written inside it, so what the closure captured keeps its tangent; `Zero`
    /// when the body does not move with the leaf.
    pub(crate) fn closure_tangent(&mut self, params: &[u32], body: ExpressionId, value_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        // the params are held: a tangent an earlier call bound to one is not this closure's
        let frame = self.frame_mut(origin)?;
        let bound: Vec<(u32, u32)> = params.iter().filter_map(|param| frame.tangent_of.remove(param).map(|slot| (*param, slot))).collect();
        let written = std::mem::take(&mut frame.written);
        // the body runs where the closure is called, not here
        let saved = frame.point.enter_arm();
        let result = self.closure_body_tangent(body, origin);
        let frame = self.frame_mut(origin)?;
        frame.point.leave_arm(saved);
        let statements = std::mem::replace(&mut frame.written, written);
        frame.tangent_of.extend(bound);
        let Some(tangent) = result? else { return Ok(Tangent::Zero) };
        let body = if statements.is_empty() {
            tangent
        } else {
            let tangent_type = self.type_of(tangent);
            self.add_expression(Expression::Block { statements, value: Some(tangent) }, tangent_type, origin)
        };
        Ok(Tangent::Of(self.add_expression(Expression::Closure { params: params.to_vec(), body }, value_type.clone(), origin)))
    }

    /// The body of a closure written where it is called: `body` itself, or, when a `return` leaves it (§1.5.15), `loop { break body }`,
    /// the loop its `return`s break out of (`exit`). A `return` inside a loop of the body leaves more loops than a `break` does: the
    /// body is then the call of a closure of no params over it, `(|| body)()`, which reads the params where they are bound and
    /// whose `return`s leave it from any loop (`closure_call`).
    pub(crate) fn closure_exit(&mut self, body: ExpressionId, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        if !self.returns_from(body) {
            return Ok(body);
        }
        if self.returns_from_a_loop(body) {
            let closure = self.add_expression(Expression::Closure { params: Vec::new(), body }, ValueType::Fn(Vec::new(), Box::new(value_type.clone())), origin);
            let call = self.add_expression(Expression::CallValue { callee: closure, arguments: Vec::new() }, value_type.clone(), origin);
            self.frame_mut(origin)?.closure_calls.insert(call);
            return Ok(call);
        }
        let leave = self.add_expression(Expression::Break(Some(body)), ValueType::Unit, origin);
        let statement = self.builder.statement(Statement::Expression(leave));
        let looped = self.add_expression(Expression::Loop { body: vec![statement] }, value_type.clone(), origin);
        self.frame_mut(origin)?.exit_loops.insert(looped);
        Ok(looped)
    }

    /// Whether a `return` of the closure whose body is `body` is written inside a loop of it, outside the closures inside it.
    fn returns_from_a_loop(&self, body: ExpressionId) -> bool {
        let mut open = vec![(body, false)];
        while let Some((at, in_loop)) = open.pop() {
            let Some(kind) = self.builder.expression_kind(at) else { continue };
            let in_loop = in_loop || matches!(kind, Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. });
            match kind {
                Expression::Return(_) if in_loop => return true,
                Expression::Closure { .. } => {}
                _ => {
                    open.extend(kind.operands().into_iter().map(|operand| (operand, in_loop)));
                    for statement in kind.statements() {
                        if let Some(statement) = self.builder.statement_kind(*statement) {
                            open.extend(statement.operands().into_iter().map(|operand| (operand, in_loop)));
                        }
                    }
                }
            }
        }
        false
    }

    /// The call `(|| body)()` of a closure whose `return` sits inside a loop of its body (`closure_exit`), made pure: the closure
    /// is called as one, and its body, written inside it with its tangent statements, returns its value with its tangent, the
    /// pair a tangent function returns, from its end and from every `return` at any loop depth (`exit`); the call's pair is
    /// bound to the value and its tangent. A value that carries no tangent is the call itself.
    fn closure_call(&mut self, callee: ExpressionId, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let Some(Expression::Closure { body, .. }) = self.builder.expression_kind(callee).cloned() else {
            return Err(NotDifferentiable { form: Self::RETURN_FROM_A_LOOP_OF_A_CLOSURE, origin: origin.clone(), pass: None });
        };
        // a value with no tangent is read as the call of the closure itself, which no tangent statement enters
        if !self.carries(value_type) {
            return Ok(self.add_expression(Expression::CallValue { callee, arguments: Vec::new() }, value_type.clone(), origin));
        }
        // the body runs inside the closure: no loop around the call is one its `break`s reach, and its `return`s are its own
        let frame = self.frame_mut(origin)?;
        let written = std::mem::take(&mut frame.written);
        let loops = std::mem::take(&mut frame.loops);
        frame.closure_exits.push(ReturnExit::Pair);
        let point = frame.point.enter_arm();
        let result = self.inline_value(body, true, origin);
        let frame = self.frame_mut(origin)?;
        frame.point.leave_arm(point);
        frame.closure_exits.pop();
        frame.loops = loops;
        let statements = std::mem::replace(&mut frame.written, written);
        let (pair, pair_type) = result?;
        let body = if statements.is_empty() { pair } else { self.add_expression(Expression::Block { statements, value: Some(pair) }, pair_type.clone(), origin) };
        let closure = self.add_expression(Expression::Closure { params: Vec::new(), body }, ValueType::Fn(Vec::new(), Box::new(pair_type.clone())), origin);
        let call = self.add_expression(Expression::CallValue { callee: closure, arguments: Vec::new() }, pair_type, origin);
        self.bind_result(call, value_type, origin)
    }

    /// Whether a `return` of the closure whose body is `body` is written in it, outside the closures inside it.
    pub(crate) fn returns_from(&self, body: ExpressionId) -> bool {
        let mut open = vec![body];
        while let Some(at) = open.pop() {
            let Some(kind) = self.builder.expression_kind(at) else { continue };
            match kind {
                Expression::Return(_) => return true,
                Expression::Closure { .. } => {}
                _ => {
                    open.extend(kind.operands());
                    for statement in kind.statements() {
                        if let Some(statement) = self.builder.statement_kind(*statement) {
                            open.extend(statement.operands());
                        }
                    }
                }
            }
        }
        false
    }

    /// The tangent of the body of a closure, its statements written to the list being written; `None` when it is 0.
    fn closure_body_tangent(&mut self, body: ExpressionId, origin: &IrOrigin) -> Result<Option<ExpressionId>, NotDifferentiable> {
        let body_type = self.type_of(body);
        let body = self.again(body);
        let body = self.closure_exit(body, &body_type, origin)?;
        if self.writes_trees() {
            return self.closure_body_in_place(body, origin);
        }
        let value = self.flatten(body)?;
        Ok(match self.tangent(value)? {
            Tangent::Zero => None,
            tangent => Some(self.written_tangent(tangent, value, origin)),
        })
    }

    /// The tangent of `body`, the copy of the body of a closure, whose loops are its own; `None` when it is 0.
    fn closure_body_in_place(&mut self, body: ExpressionId, origin: &IrOrigin) -> Result<Option<ExpressionId>, NotDifferentiable> {
        let loops = std::mem::take(&mut self.frame_mut(origin)?.loops);
        let flat = self.flat_all(body)?;
        let tangent = if flat.moves { self.tangent(body)? } else { Tangent::Zero };
        self.frame_mut(origin)?.loops = loops;
        Ok(match tangent {
            Tangent::Zero => None,
            Tangent::Of(tangent) => Some(tangent),
        })
    }

    /// A call of a function with a tangent function, its arguments made pure and bound with its tangent: the pair of the
    /// call of the tangent function, bound once, or the call itself when its arguments have the tangent 0.
    fn called(&mut self, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let call = self.flatten_operands(kind, value_type, origin)?;
        let Some(Expression::Call { function, arguments }) = self.builder.expression_kind(call).cloned() else { return self.bind(call, origin) };
        match self.tangent_call(function, &arguments, origin)? {
            Some(pair) => self.bind_result(pair, value_type, origin),
            None => self.bind(call, origin),
        }
    }

    /// The type a loop or a choice yields when its value carries a tangent: the value and its tangent, a pair.
    fn yield_type(&self, value_type: &ValueType) -> ValueType {
        if self.carries(value_type) { ValueType::Tuple(vec![value_type.clone(), value_type.clone()]) } else { value_type.clone() }
    }

    /// The unit value `()`.
    fn unit(&mut self, origin: &IrOrigin) -> ExpressionId {
        self.add_expression(Expression::Unit, ValueType::Unit, origin)
    }

    /// The pure `expression` bound to a new local, with its tangent bound beside it; a read of that local. The locals a
    /// pass makes are temporaries, named with a `$` no written identifier holds: a derivative may leave one unread.
    fn bind(&mut self, expression: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let value_type = self.type_of(expression);
        let local = self.fresh_local("value$".into(), value_type.clone(), false, origin)?;
        self.write(Statement::Let { local, initial_value: expression }, origin)?;
        if let Tangent::Of(tangent) = self.tangent(expression)? {
            let slot = self.fresh_local("dvalue$".into(), value_type.clone(), false, origin)?;
            self.write(Statement::Let { local: slot, initial_value: tangent }, origin)?;
            self.frame_mut(origin)?.tangent_of.insert(local, slot);
        }
        Ok(self.add_expression(Expression::Local(local), value_type, origin))
    }

    /// What a loop or a choice yields, bound: its value, and its tangent when its value carries one (`yield_type`); a
    /// unit value is run as a statement.
    fn bind_result(&mut self, yielded: ExpressionId, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        if *value_type == ValueType::Unit {
            self.write(Statement::Expression(yielded), origin)?;
            return Ok(self.unit(origin));
        }
        if !self.carries(value_type) {
            let local = self.fresh_local("value$".into(), value_type.clone(), false, origin)?;
            self.write(Statement::Let { local, initial_value: yielded }, origin)?;
            return Ok(self.add_expression(Expression::Local(local), value_type.clone(), origin));
        }
        let pair_type = self.yield_type(value_type);
        let pair = self.fresh_local("pair$".into(), pair_type.clone(), false, origin)?;
        self.write(Statement::Let { local: pair, initial_value: yielded }, origin)?;
        let (value, slot) = (self.fresh_local("value$".into(), value_type.clone(), false, origin)?, self.fresh_local("dvalue$".into(), value_type.clone(), false, origin)?);
        for (local, index) in [(value, 0), (slot, 1)] {
            let read = self.add_expression(Expression::Local(pair), pair_type.clone(), origin);
            let part = self.part_of(read, Part::Field(index), value_type, origin);
            self.write(Statement::Let { local, initial_value: part }, origin)?;
        }
        self.frame_mut(origin)?.tangent_of.insert(value, slot);
        Ok(self.add_expression(Expression::Local(value), value_type.clone(), origin))
    }

    /// `expression` made pure inside a statement list of its own, which runs where it stands: a block of those
    /// statements and the pure value, or the value alone when it writes none.
    fn inline(&mut self, expression: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        self.inline_with(expression, false)
    }

    /// An arm of a choice made pure where it stands; with `carries`, it yields its value and its tangent.
    fn inline_arm(&mut self, expression: ExpressionId, carries: bool) -> Result<ExpressionId, NotDifferentiable> {
        self.inline_with(expression, carries)
    }

    /// `expression` made pure in a statement list of its own, yielding its value, or with `carries` the pair of its value
    /// and its tangent.
    fn inline_with(&mut self, expression: ExpressionId, carries: bool) -> Result<ExpressionId, NotDifferentiable> {
        let origin = self.origin_of(expression);
        let saved = std::mem::take(&mut self.frame_mut(&origin)?.written);
        // the statements may or may not run: an arm of a choice, the right operand of `&&` or `||`, a loop's condition
        let point = self.frame_mut(&origin)?.point.enter_arm();
        let result = self.inline_value(expression, carries, &origin);
        self.frame_mut(&origin)?.point.leave_arm(point);
        let written = std::mem::replace(&mut self.frame_mut(&origin)?.written, saved);
        let (value, value_type) = result?;
        if written.is_empty() {
            return Ok(value);
        }
        Ok(self.add_expression(Expression::Block { statements: written, value: Some(value) }, value_type, &origin))
    }

    /// The pure value of `expression`, or with `carries` the pair of it and its tangent, with its type.
    fn inline_value(&mut self, expression: ExpressionId, carries: bool, origin: &IrOrigin) -> Result<(ExpressionId, ValueType), NotDifferentiable> {
        let value = self.flatten(expression)?;
        let value_type = self.type_of(expression);
        if !carries {
            return Ok((value, value_type));
        }
        let tangent = self.tangent(value)?;
        let tangent = self.written_tangent(tangent, value, origin);
        let pair_type = self.yield_type(&value_type);
        Ok((self.add_expression(Expression::Tuple(vec![value, tangent]), pair_type.clone(), origin), pair_type))
    }

    /// A `break`, a `continue` or a `return` written as a statement: a `break` out of a loop whose value carries a tangent
    /// breaks with its value and its tangent, a `return` returns the value with its tangent, the pair a tangent function
    /// returns. The
    /// expression stands for its own value, which no one reads: control has left first.
    fn exit(&mut self, expression: ExpressionId, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        // a `return` of a closure written where it is called breaks out of the loop its body runs in (`closure_exit`)
        let frame = self.frame_mut(origin)?;
        let leaves_closure = match (kind, frame.closure_exits.last()) {
            (Expression::Return(_), Some(ReturnExit::Break(depth))) if *depth == frame.loops.len() => true,
            // a closure whose `return` sits in a loop is called as one (`closure_exit`), never written where it is called
            (Expression::Return(_), Some(ReturnExit::Break(_))) => return Err(NotDifferentiable { form: Self::RETURN_FROM_A_LOOP_OF_A_CLOSURE, origin: origin.clone(), pass: None }),
            _ => false,
        };
        let kind = match kind {
            Expression::Return(value) if leaves_closure => &Expression::Break(*value),
            other => other,
        };
        let exit = match kind {
            Expression::Break(Some(value)) => {
                let value = self.flatten(*value)?;
                let carries = self.frame_mut(origin)?.loops.last().copied().unwrap_or(false);
                let value = if carries { self.inline_value(value, true, origin)?.0 } else { value };
                self.add_expression(Expression::Break(Some(value)), value_type.clone(), origin)
            }
            Expression::Return(Some(value)) => {
                let value = self.flatten(*value)?;
                let tangent = self.tangent(value)?;
                let tangent = self.written_tangent(tangent, value, origin);
                let pair_type = ValueType::Tuple(vec![self.type_of(value), self.type_of(value)]);
                let pair = self.add_expression(Expression::Tuple(vec![value, tangent]), pair_type, origin);
                self.add_expression(Expression::Return(Some(pair)), value_type.clone(), origin)
            }
            Expression::Break(None) if leaves_closure => self.add_expression(Expression::Break(None), value_type.clone(), origin),
            _ => expression,
        };
        self.write(Statement::Expression(exit), origin)?;
        Ok(exit)
    }

    /// The loop `expression`, `loop { body }`, with its tangent statements: when it is the loop a closure body runs in where it is
    /// called (`closure_exit`), a `return` of the closure breaks out of it.
    fn repeat_loop(&mut self, expression: ExpressionId, body: &[StatementId], value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let frame = self.frame_mut(origin)?;
        let exits = frame.exit_loops.contains(&expression);
        if exits {
            let depth = frame.loops.len() + 1;
            frame.closure_exits.push(ReturnExit::Break(depth));
        }
        let repeated = self.repeat(body, value_type, origin);
        if exits {
            self.frame_mut(origin)?.closure_exits.pop();
        }
        repeated
    }

    /// `loop { body }` with its tangent statements; its value and its tangent when its value carries one.
    fn repeat(&mut self, body: &[StatementId], value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let carries = self.carries(value_type);
        let body = self.loop_body(body, carries, origin)?;
        let loop_type = self.yield_type(value_type);
        Ok(self.add_expression(Expression::Loop { body }, loop_type, origin))
    }

    /// The body of a loop with its tangent statements; with `carries`, its `break`s carry their tangents.
    fn loop_body(&mut self, body: &[StatementId], carries: bool, origin: &IrOrigin) -> Result<Vec<StatementId>, NotDifferentiable> {
        // an iteration begins after the one before it, and the loop may end after any: what a held local the loop writes
        // holds is not known
        let changed = self.locals_written_in(body);
        self.frame_mut(origin)?.point.forget(&changed);
        self.frame_mut(origin)?.loops.push(carries);
        let written = self.statement_list(body, origin);
        let frame = self.frame_mut(origin)?;
        frame.loops.pop();
        frame.point.forget(&changed);
        written
    }

    /// The locals the statements `body` bind or assign, the bodies of the closures written in them included.
    pub(crate) fn locals_written_in(&self, body: &[StatementId]) -> BTreeSet<u32> {
        let mut written = BTreeSet::new();
        let mut open: Vec<ExpressionId> = Vec::new();
        let mut statements = body.to_vec();
        let mut seen = BTreeSet::new();
        loop {
            while let Some(statement) = statements.pop() {
                match self.builder.statement_kind(statement) {
                    Some(Statement::Let { local, .. }) => written.insert(*local),
                    Some(Statement::Assign { place, .. }) => written.insert(place.local),
                    _ => false,
                };
                open.extend(self.builder.statement_kind(statement).map(Statement::operands).unwrap_or_default());
            }
            let Some(expression) = open.pop() else { return written };
            if !seen.insert(expression) {
                continue;
            }
            let Some(kind) = self.builder.expression_kind(expression) else { continue };
            open.extend(kind.operands());
            statements.extend(kind.statements().iter().copied());
        }
    }

    /// `statements` with their tangent statements, as a statement list of its own.
    fn statement_list(&mut self, statements: &[StatementId], origin: &IrOrigin) -> Result<Vec<StatementId>, NotDifferentiable> {
        let saved = std::mem::take(&mut self.frame_mut(origin)?.written);
        let mut result = Ok(());
        for statement in statements {
            result = self.statement(*statement);
            if result.is_err() {
                break;
            }
        }
        let written = std::mem::replace(&mut self.frame_mut(origin)?.written, saved);
        result.map(|()| written)
    }

    /// Writes `statement` and its tangent statement to the statement list being written.
    fn statement(&mut self, statement: StatementId) -> Result<(), NotDifferentiable> {
        let Some(data) = self.builder.statement_kind(statement).cloned() else { return Ok(()) };
        let origin = data.operands().first().map_or(IrOrigin { file: String::new(), line: 0, column: 0 }, |e| self.origin_of(*e));
        match data {
            Statement::Let { local, initial_value } => self.bind_local(local, initial_value, &origin),
            Statement::Assign { place, operator, value } => self.assign(&place, operator, value, &origin),
            Statement::Expression(expression) if self.is_pure(expression) => self.write(Statement::Expression(expression), &origin).map(|_| ()),
            // what an impure expression statement yields is dropped; its statements are written
            Statement::Expression(expression) => self.flatten(expression).map(|_| ()),
            // the tangent unit of the `analog` block computes values: what the block does to the outside is not written again
            Statement::Contribute { .. } | Statement::Commit { .. } | Statement::BoundStep { .. } | Statement::Trace { .. } | Statement::Emit { .. } if self.frame_mut(&origin)?.kind == FrameKind::Block => Ok(()),
            Statement::Trace { site, fields } => {
                let fields = self.pure_fields(fields)?;
                self.write(Statement::Trace { site, fields }, &origin).map(|_| ())
            }
            Statement::Emit { stream, fields } => {
                let fields = self.pure_fields(fields)?;
                self.write(Statement::Emit { stream, fields }, &origin).map(|_| ())
            }
            _ => Err(NotDifferentiable { form: "a statement that is no `let`", origin, pass: None }),
        }
    }

    /// The fields of a record, each value made pure.
    fn pure_fields(&mut self, fields: Vec<EmitField>) -> Result<Vec<EmitField>, NotDifferentiable> {
        fields
            .into_iter()
            .map(|field| match field {
                EmitField::Value { field, value } => self.flatten(value).map(|value| EmitField::Value { field, value }),
                text => Ok(text),
            })
            .collect()
    }

    /// `let local = value;` and, for a value that carries a tangent, `let dlocal = dvalue;` beside it.
    fn bind_local(&mut self, local: u32, initial_value: ExpressionId, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let value = self.flatten(initial_value)?;
        self.write(Statement::Let { local, initial_value: value }, origin)?;
        let function = self.frozen_function(value);
        if let Some(function) = function
            && !self.frame_mut(origin)?.holds(local)
        {
            self.frame_mut(origin)?.function_values.insert(local, function);
        }
        let local_type = self.frame_mut(origin)?.locals.get(local as usize).map_or(ValueType::Unit, |l| l.value_type.clone());
        if !self.carries(&local_type) {
            self.frame_mut(origin)?.note_written(local, function, true);
            return Ok(());
        }
        let tangent = self.tangent(value)?;
        self.frame_mut(origin)?.note_written(local, function, tangent == Tangent::Zero);
        let held = self.frame_mut(origin)?.holds_tangent(local);
        match (tangent, held) {
            (Tangent::Zero, false) => {
                self.frame_mut(origin)?.tangent_of.remove(&local);
            }
            (tangent, _) => {
                let read = self.add_expression(Expression::Local(local), local_type, origin);
                let tangent = self.written_tangent(tangent, read, origin);
                let slot = self.tangent_slot(local, origin)?;
                self.write(Statement::Let { local: slot, initial_value: tangent }, origin)?;
            }
        }
        Ok(())
    }

    /// `place = value;` or `place op= value;`, preceded by the assignment of the tangent of what the place becomes to
    /// the same place of the local's tangent local.
    fn assign(&mut self, place: &Place, operator: Option<BinaryOp>, value: ExpressionId, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let value = self.flatten(value)?;
        let mut path = Vec::with_capacity(place.path.len());
        for step in &place.path {
            path.push(match step {
                Projection::Index(index) => Projection::Index(self.flatten(*index)?),
                field => *field,
            });
        }
        let local_type = self.frame_mut(origin)?.locals.get(place.local as usize).map_or(ValueType::Unit, |l| l.value_type.clone());
        if self.carries(&local_type) {
            let (read, part_type) = self.place_read(place.local, &local_type, &path, origin);
            let becomes = match operator {
                Some(operator) => self.add_expression(Expression::Binary { operator, left: read, right: value }, part_type.clone(), origin),
                None => value,
            };
            // the tangent of a part with no `f64` is the part itself: a tangent's other parts are the value's
            let (tangent, zero) = if self.carries(&part_type) {
                let tangent = self.tangent(becomes)?;
                let zero = tangent == Tangent::Zero;
                (self.written_tangent(tangent, becomes, origin), zero)
            } else {
                (becomes, true)
            };
            // the whole local holds what it was given; a part written leaves its tangent 0 only where it was and the part's is
            let whole = path.is_empty();
            let function = if whole { self.frozen_function(becomes) } else { None };
            let frame = self.frame_mut(origin)?;
            let zero = zero && (whole || frame.point.zero_tangent(place.local));
            frame.note_written(place.local, function, zero);
            let slot = self.held_slot(place.local, &local_type, origin)?;
            self.write(Statement::Assign { place: Place { local: slot, path: path.clone() }, operator: None, value: tangent }, origin)?;
        } else {
            let function = if path.is_empty() && operator.is_none() { self.frozen_function(value) } else { None };
            self.frame_mut(origin)?.note_written(place.local, function, true);
        }
        self.write(Statement::Assign { place: Place { local: place.local, path }, operator, value }, origin)?;
        Ok(())
    }

    /// The tangent local of an assigned local: the one its binding made, or for one with no binding yet a new one bound to
    /// its zero tangent.
    pub(crate) fn held_slot(&mut self, local: u32, local_type: &ValueType, origin: &IrOrigin) -> Result<u32, NotDifferentiable> {
        if let Some(slot) = self.frame_mut(origin)?.tangent_of.get(&local) {
            return Ok(*slot);
        }
        let read = self.add_expression(Expression::Local(local), local_type.clone(), origin);
        let zero = self.written_tangent(Tangent::Zero, read, origin);
        let slot = self.tangent_slot(local, origin)?;
        self.write(Statement::Let { local: slot, initial_value: zero }, origin)?;
        Ok(slot)
    }

    /// The read of the place `path` of `local`, and its type.
    pub(crate) fn place_read(&mut self, local: u32, local_type: &ValueType, path: &[Projection], origin: &IrOrigin) -> (ExpressionId, ValueType) {
        let mut read = self.add_expression(Expression::Local(local), local_type.clone(), origin);
        let mut read_type = local_type.clone();
        for step in path {
            let part = match step {
                Projection::Field(index) => Part::Field(*index),
                Projection::Index(_) => Part::Element(0),
            };
            let part_type = TangentShape::part_type(self.builder, &read_type, part).unwrap_or(ValueType::Unit);
            read = match step {
                Projection::Field(index) => self.add_expression(Expression::Field { expression: read, index: *index }, part_type.clone(), origin),
                Projection::Index(index) => self.add_expression(Expression::Index { expression: read, index: *index }, part_type.clone(), origin),
            };
            read_type = part_type;
        }
        (read, read_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::BodyId;
    use crate::model::Terminal;
    use crate::real::IrReal;
    use crate::Variable;

    /// The value `y` after `links` assignments `if c { y = y * 2.0; }`, each read as the choice `if c { y * 2.0 } else { y }`
    /// over one node of the `y` before it: the paths to the first `y` are `2^links`.
    struct SharedChoices;

    impl SharedChoices {
        /// The last of the choices, written into `builder`.
        fn write(builder: &mut IrBuilder, links: usize) -> ExpressionId {
            let origin = IrOrigin { file: "statements.rs".into(), line: 1, column: 1 };
            let condition = builder.expression(Expression::Bool(true), ValueType::Bool, origin.clone());
            let mut held = builder.expression(Expression::Probe { plus: Terminal::Node(0), minus: Terminal::Ground }, ValueType::F64, origin.clone());
            for _ in 0..links {
                let two = builder.expression(Expression::Real(IrReal::new(2.0)), ValueType::F64, origin.clone());
                let doubled = builder.expression(Expression::Binary { operator: BinaryOp::Mul, left: held, right: two }, ValueType::F64, origin.clone());
                held = builder.expression(Expression::If { condition, then: doubled, otherwise: held }, ValueType::F64, origin.clone());
            }
            held
        }
    }

    #[test]
    fn purity_visits_each_node_once() {
        let mut builder = IrBuilder::new();
        let last = SharedChoices::write(&mut builder, 40);
        let variable = Variable::Potential { plus: Terminal::Node(0), minus: Terminal::Ground };
        let differentiation = Differentiation::new(&mut builder, BodyId(0), variable);
        let mut walk = OperandWalk::from(last);
        assert!(differentiation.walk_is_pure(&mut walk));
        // a literal, a product and a choice a link, then the condition and the probe
        assert_eq!(walk.met.len(), 3 * 40 + 2);
        assert!(differentiation.is_pure(last));
        assert!(!differentiation.reads_held_local(last));
    }
}
