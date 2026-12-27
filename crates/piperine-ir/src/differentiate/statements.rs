//! Tangent statements beside the statements of a function (§14.2.3).
//!
//! The tangent of a statement is a statement beside it, under the same control flow: `let x = e` gains `let dx = de`,
//! `x = e` (of a local, a field or an element) gains `dx = de` before it, and a `while`, a `loop`, a `for`, a `break`,
//! a `continue` and an early `return` run as written, each carrying its tangent: a loop whose value holds an `f64`
//! breaks with the value and its tangent, a `return` returns what the function being written returns. The tangent is
//! that of the computation as it ran.
//!
//! The expression rules of the differentiator read an expression more than once (the product rule reads both factors), so `forward`
//! first writes the statements and the control flow of an expression out before it and binds what they yield to a local whose tangent
//! local is bound beside it. A call of a function whose tangent function it calls is bound too, so that call runs once and both halves of
//! its pair are read. A pattern `let` and an `if let` are `let`s of the parts of a composite and choices over them, so they need no rule
//! of their own. A function body and the `analog` block are written in place, each expression read by one parent.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{Expression, IrOrigin, Local, Projection, Statement, ValueType};

use super::block::Written;
use super::partials::RootTangents;
use super::need::TangentNeed;
use super::point::HeldAtPoint;
use super::given_functions::CarriedFunctions;
use super::shape::{Part, Tangent, TangentShape};
use super::widening::{LoopResult, PairLocal, Widening};
use super::{Differentiation, NotDifferentiable};

/// What a frame writes tangent statements for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameKind {
    /// The body of a function: its records are written, a call of a tangent function is bound once.
    Function,
    /// The statements of the `analog` block themselves, walked once per variable: the tangent statements a `ddx` reads are
    /// written among them (`forward`).
    Body,
}

/// Where a `return` goes, in the code being written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ReturnExit {
    /// Out of a closure written where it is called: a `break` of the loop its body runs in, this many loops deep (§1.5.15).
    Break(usize),
    /// Out of the function being written, of a closure called as one (`closure_call`) or of an arm that yields its value with its
    /// tangent: with the pair of both.
    Pair,
    /// Out of an arm that yields the parts of a pair, and more.
    Widened(Rc<Widening>),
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
pub(super) struct OperandWalk {
    /// The expressions met and not given yet.
    open: Vec<ExpressionId>,
    /// Every expression met.
    met: BTreeSet<ExpressionId>,
}

impl OperandWalk {
    /// The walk from `root`.
    pub(super) fn from(root: ExpressionId) -> Self {
        OperandWalk { open: vec![root], met: BTreeSet::from([root]) }
    }

    /// The next expression of the walk, whose operands [`OperandWalk::follow`] adds.
    pub(super) fn next(&mut self) -> Option<ExpressionId> {
        self.open.pop()
    }

    /// Adds `operands` to what the walk gives, but for those it has met.
    pub(super) fn follow(&mut self, operands: Vec<ExpressionId>) {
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
    /// Every value a statement gives each local.
    writes: BTreeMap<u32, Vec<ExpressionId>>,
    /// The locals a statement gives a part.
    written_in_part: BTreeSet<u32>,
    /// The locals no statement gives their first value: the params of the closures and what the arms of a dispatch bind.
    given: BTreeSet<u32>,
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
                    self.given.insert(*param);
                }
                self.closures.push(*body);
                continue;
            }
            if let Expression::Dispatch { arms, .. } = kind {
                self.given.extend(arms.iter().flat_map(|arm| &arm.environment));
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
                self.writes.entry(*local).or_default().push(*initial_value);
                *self.bindings.entry(*local).or_default() += if repeated { 2 } else { 1 };
                if repeated {
                    *self.per_call.entry(*local).or_default() += 1;
                }
            }
            Some(Statement::Assign { place, value, .. }) => {
                self.held.insert(place.local);
                if place.path.is_empty() {
                    self.writes.entry(place.local).or_default().push(*value);
                } else {
                    self.written_in_part.insert(place.local);
                }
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
    /// Every value a statement of the code gives each local (`given_functions`).
    pub(crate) writes: BTreeMap<u32, Vec<ExpressionId>>,
    /// What each read of a held local of a function type gives, where it is known (`held_functions`).
    pub(crate) function_reads: BTreeMap<ExpressionId, ExpressionId>,
    /// The locals a statement gives a part, whose writes do not say all they hold.
    pub(crate) written_in_part: BTreeSet<u32>,
    /// The functions each local no statement gives its first value may hold, a param or what an arm of a dispatch binds; `None` where
    /// they are not known.
    pub(crate) given: BTreeMap<u32, Option<CarriedFunctions>>,
    /// The locals written more than once (assigned, declared mutable, or bound by more than one `let`): their tangent
    /// is held in a local from their first binding, zero or not.
    held: BTreeSet<u32>,
    /// The held locals bound again only by each call of their closure (its params and the locals its body binds once): every
    /// read of one follows the binding of the same call, so its tangent is that of the binding, 0 where the argument is
    /// constant, never one held from another call.
    per_call: BTreeSet<u32>,
    /// The statements written so far into the innermost statement list.
    pub(crate) written: Vec<StatementId>,
    /// What each enclosing loop, innermost last, breaks with.
    pub(crate) loops: Vec<LoopResult>,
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
    /// How many pieces of code around the point were made by the walk or copied for it: every statement of them gets a tangent.
    pub(crate) unread: usize,
    /// What the `ddx` of the block read.
    need: TangentNeed,
    /// The locals the code binds by a `let`.
    bound: BTreeSet<u32>,
    /// The value of a `let` of each of them, and of each temporary of this walk.
    pub(crate) values: BTreeMap<u32, ExpressionId>,
    /// The tangents written against the variable, by this walk and by those before it.
    pub(crate) written_tangents: Written,
    /// The tangent locals this walk made: the tangent of one is the next walk's.
    pub(crate) deferred: BTreeSet<u32>,
    /// The locals that hold a value and its tangents, made by this walk or by one before it, whose parts are asked one by one
    /// (`widening`).
    pub(crate) pairs: BTreeMap<u32, PairLocal>,
    /// The parts of `pairs` this walk made: the tangent of one is the next walk's.
    pub(crate) deferred_parts: BTreeSet<(u32, u32)>,
    /// The pairs this walk gave more parts: the type of every read of one follows.
    pub(crate) widened: BTreeSet<u32>,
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
    /// The tangent statements this walk wrote.
    pub(crate) tangent_slots: BTreeSet<StatementId>,
    /// What a walk of a written partial keeps of its roots (`partials`); empty for `ddx`.
    pub(crate) roots: RootTangents,
}

impl TangentFrame {
    /// The frame of a function with the locals `locals` whose body is `body`.
    pub(crate) fn of_function(builder: &IrBuilder, locals: Vec<Local>, body: ExpressionId) -> Self {
        let frame = Self::scanned(builder, FrameKind::Function, locals, &[], Some(body));
        frame
    }

    /// The frame of the `analog` block itself, for one walk of `statements` and of `last` against a variable: `need` says what its
    /// `ddx` read, and `written` what the walks before it wrote against the variable.
    pub(crate) fn of_body(builder: &IrBuilder, locals: Vec<Local>, statements: &[StatementId], last: Option<ExpressionId>, need: TangentNeed, mut written: Written, pairs: BTreeMap<u32, PairLocal>) -> Self {
        let mut frame = Self::scanned(builder, FrameKind::Body, locals, statements, last);
        frame.need = need;
        frame.pairs = pairs;
        // a pair bound again by every call of a closure is a local like any other
        let TangentFrame { pairs, held, .. } = &mut frame;
        pairs.retain(|local, _| !held.contains(local));
        frame.tangent_of = std::mem::take(&mut written.tangent_of);
        frame.written_tangents = written;
        frame
    }

    /// The locals of `statements` and `last` bound or written more than once.
    pub(crate) fn held_in(builder: &IrBuilder, locals: &[Local], statements: &[StatementId], last: Option<ExpressionId>) -> BTreeSet<u32> {
        Self::scanned(builder, FrameKind::Body, locals.to_vec(), statements, last).held
    }

    /// The type of every read of a pair the walk gave more parts, made that of its local.
    pub(crate) fn retype_reads(&self, builder: &mut IrBuilder, last: Option<ExpressionId>) {
        if self.widened.is_empty() {
            return;
        }
        let mut met = BTreeSet::new();
        let mut open: Vec<ExpressionId> = last.into_iter().collect();
        open.extend(self.written.iter().filter_map(|statement| builder.statement_kind(*statement)).flat_map(Statement::operands));
        while let Some(at) = open.pop() {
            if !met.insert(at) {
                continue;
            }
            let Some(kind) = builder.expression_kind(at) else { continue };
            let read = match kind {
                Expression::Local(local) if self.widened.contains(local) => Some(*local),
                _ => None,
            };
            open.extend(kind.operands());
            open.extend(kind.statements().iter().filter_map(|statement| builder.statement_kind(*statement)).flat_map(Statement::operands));
            if let Some(local) = read {
                builder.retype_expression(at, self.local_type(local));
            }
        }
    }

    /// The frame of `kind` with the locals `locals`, its held locals found in `prefix` and in `body`.
    fn scanned(builder: &IrBuilder, kind: FrameKind, locals: Vec<Local>, prefix: &[StatementId], body: Option<ExpressionId>) -> Self {
        let mut scan = Scan { bindings: BTreeMap::new(), values: BTreeMap::new(), held: locals.iter().enumerate().filter(|(_, local)| local.mutable).map(|(index, _)| index as u32).collect(), per_call: BTreeMap::new(), closures: Vec::new(), writes: BTreeMap::new(), written_in_part: BTreeSet::new(), given: BTreeSet::new() };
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
        TangentFrame { kind, locals, tangent_of: BTreeMap::new(), function_values: BTreeMap::new(), function_reads: BTreeMap::new(), writes: scan.writes, written_in_part: scan.written_in_part, given: scan.given.into_iter().map(|local| (local, None)).collect(), held, per_call, written: Vec::new(), loops: Vec::new(), exit_loops: BTreeSet::new(), closure_exits: Vec::new(), closure_calls: BTreeSet::new(), point: HeldAtPoint::default(), reading_point: false, unread: 0, need: TangentNeed::default(), bound, values: scan.values, written_tangents: Written::default(), deferred: BTreeSet::new(), pairs: BTreeMap::new(), deferred_parts: BTreeSet::new(), widened: BTreeSet::new(), root: None, pending: BTreeSet::new(), waiting: Vec::new(), changing: BTreeMap::new(), tangent_statements: 0, tangent_slots: BTreeSet::new(), roots: RootTangents::default() }
    }

    /// Adds what the code `body` says of the locals from `first` on, which the walk just added for it.
    pub(crate) fn scan_added(&mut self, builder: &IrBuilder, first: u32, body: ExpressionId) {
        let added = Self::scanned(builder, self.kind, Vec::new(), &[], Some(body));
        self.held.extend(added.held);
        self.held.extend((first..).zip(self.locals.iter().skip(first as usize)).filter(|(_, local)| local.mutable).map(|(local, _)| local));
        self.per_call.extend(added.per_call);
        self.bound.extend(added.bound);
        self.values.extend(added.values);
        self.writes.extend(added.writes);
        self.written_in_part.extend(added.written_in_part);
        self.given.extend(added.given);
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

    /// The parts of the pair `statement` binds whose tangent a `ddx` reads, for a pair an earlier walk bound.
    pub(crate) fn asked_parts(&self, statement: StatementId) -> Option<Vec<u32>> {
        self.need.parts.get(&statement).cloned()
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
        self.closure_exits.last().cloned().unwrap_or(outside)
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

    /// The tangent of the closure `|params| body`: the closure of the same params whose body is the tangent of `body` with
    /// the params held, its tangent statements written inside it, so what the closure captured keeps its tangent; `Zero`
    /// when the body does not move with the leaf.
    pub(crate) fn closure_tangent(&mut self, params: &[u32], body: ExpressionId, value_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        // the params are held: a tangent an earlier call bound to one is not this closure's
        let frame = self.frame_mut(origin)?;
        let bound: Vec<(u32, u32)> = params.iter().filter_map(|param| frame.tangent_of.remove(param).map(|slot| (*param, slot))).collect();
        // a param the code also binds, where an earlier walk wrote a call of the closure out, may have no tangent written yet
        let held: Vec<u32> = params.iter().copied().filter(|param| frame.written_tangents.known.insert(*param)).collect();
        let written = std::mem::take(&mut frame.written);
        // the body runs where the closure is called, not here
        let saved = frame.point.enter_arm();
        let result = self.closure_body_tangent(body, origin);
        let frame = self.frame_mut(origin)?;
        frame.point.leave_arm(saved);
        let statements = std::mem::replace(&mut frame.written, written);
        frame.tangent_of.extend(bound);
        for param in held {
            frame.written_tangents.known.remove(&param);
        }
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
        // the loops of the body are its own
        let loops = std::mem::take(&mut self.frame_mut(origin)?.loops);
        let flat = self.flat_all(body)?;
        let tangent = if flat.moves { self.tangent(body)? } else { Tangent::Zero };
        self.frame_mut(origin)?.loops = loops;
        Ok(match tangent {
            Tangent::Zero => None,
            Tangent::Of(tangent) => Some(tangent),
        })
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
