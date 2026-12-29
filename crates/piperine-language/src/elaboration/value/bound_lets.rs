//! [`NamedValues`]: a module-body `let` is bound once per root (spec A14 of `front-end-scaling`, design §12.2). §8.2: wherever the
//! name is read, the expression is evaluated there; within one evaluation of a root every read sees the same params, probes and
//! carriers, so one evaluation gives every read its value.
//!
//! A **root** is code evaluated as one: an `analog` block, a reaction, the value of a drive, an input of a site outside the
//! block, the body of a closure, the operating-point variables of a body. The code of a root nests blocks (a statement list, an arm, the
//! right operand of `&&`), and each keeps the `let`s its reads bound ([`LetBlock`]). The first read of a `let` lowers its value
//! into a local and every later read in that block, or in one inside it, reads the local. So a chain of `let`s, each read twice by
//! the next, costs one expression a link however its reads are laid out.
//!
//! * In an `analog` block a value that cannot fault and writes no record is bound as far out as what it reads allows, at the top
//!   of the block for one that reads params, probes and other such `let`s: every arm reads the same local. A call that keeps a
//!   state (`limit`, `delay`, `ac_stim`, a noise source, a `convolve`) is no exception: the `let` that binds it is written outside
//!   every arm, so it is one site however many arms read the name (§14.7.2a "equal calls are one site"), with the conditions its
//!   own value writes and no other.
//! * One that can fault or that writes a record is bound in the innermost block, where the read is: it is evaluated only where a
//!   read is (FS-P7 AC 10), and an arm that closes forgets it, so another arm lowers it again, with sites of its own. Outside an
//!   `analog` block every value is, so an event evaluates no more than its arms read.
//! * One whose own code makes a site is bound outside every loop of the run its read stands in ([`ValueLowering::lower_outside_the_loops`]):
//!   the site has one result per solve, which every pass reads (§14 rule 5).
//! * A value that is one leaf (a param, a probe, a literal) is written where it is read, and so is a function, whose name stands
//!   for its source.
//!
//! The POM is read, never written: the table is the elaborator's, for the root being lowered.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::constants::ConstEval;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::ValueLowering;
use crate::elaboration::value::patterns::PatternSubject;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind};

/// A body `let` as a root reads it: the frame its value is read in and its name.
type LetKey = (usize, DeclarationId);

/// The body `let`s the root being lowered holds, and the blocks that bind them.
#[derive(Default)]
pub(in crate::elaboration) struct NamedValues {
    /// The blocks being lowered, outermost first; empty outside every root.
    blocks: Vec<LetBlock>,
    /// The local that holds each `let` bound in an open block.
    held: BTreeMap<LetKey, HeldLet>,
    /// The position in `blocks` of the block that binds each local of `held`.
    holders: BTreeMap<u32, usize>,
    /// The `let`s a block that has closed bound: another read of one lowers its value again.
    closed: BTreeSet<LetKey>,
    /// How many blocks were open where the outermost loop of the run being lowered began; `None` outside every loop.
    outside_loops: Option<usize>,
}

/// One block of a root.
struct LetBlock {
    /// How many locals the table held where the block opened: a local from there on that no `let` holds was declared inside it.
    first_local: u32,
    /// The `let` statements of the block not placed yet, each after those its value reads.
    statements: Vec<LoweredStmt>,
    /// The `let`s the block binds.
    bound: Vec<LetKey>,
}

/// A body `let` bound in an open block.
#[derive(Clone, Copy)]
struct HeldLet {
    /// The local that holds it.
    local: u32,
    /// The expression bound, whose type and continuity every read has.
    value: LoweredExpr,
}

/// The blocks inside the outermost ones of a root, left for a while ([`NamedValues::leave_to_the_top`], [`NamedValues::leave_the_loops`]).
pub(in crate::elaboration) struct InnerBlocks {
    /// The blocks, outermost first.
    blocks: Vec<LetBlock>,
    /// The `let`s they bind.
    held: BTreeMap<LetKey, HeldLet>,
    /// The position of the block that binds each local of `held`.
    holders: BTreeMap<u32, usize>,
    /// How many blocks stand outside the loops of the run left with them.
    outside_loops: Option<usize>,
}

impl NamedValues {
    /// Opens a root where the table holds `locals` locals: its outermost block.
    pub(in crate::elaboration) fn open_root(&mut self, locals: usize) {
        self.blocks.push(LetBlock { first_local: locals as u32, statements: Vec::new(), bound: Vec::new() });
    }

    /// Opens a root where the table holds `locals` locals and each `let` of `bound` is held by its local, whose value is the expression
    /// given, by code that runs before the root.
    pub(in crate::elaboration) fn open_root_over(&mut self, locals: usize, bound: impl Iterator<Item = (DeclarationId, u32, LoweredExpr)>) {
        self.open_root(locals);
        for (binding, local, value) in bound {
            self.held.insert((0, binding), HeldLet { local, value });
            self.holders.insert(local, 0);
        }
    }

    /// Whether a root is being lowered.
    pub(in crate::elaboration) fn is_open(&self) -> bool {
        !self.blocks.is_empty()
    }

    /// Places `declaration`, the `let` of `local`, at the top of the root: every block of it reads the local.
    pub(in crate::elaboration) fn declare_at_the_top(&mut self, local: u32, declaration: LoweredStmt) {
        if let Some(outermost) = self.blocks.first_mut() {
            outermost.statements.push(declaration);
            self.holders.insert(local, 0);
        }
    }

    /// Opens a block of the root being lowered. Code of no root (a param, the guard of an event) binds nothing: a body `let` it reads
    /// is lowered at the read.
    pub(in crate::elaboration) fn open(&mut self, locals: usize) {
        if !self.blocks.is_empty() {
            self.open_root(locals);
        }
    }

    /// Closes the innermost block, which forgets the `let`s it bound: its statements not placed yet.
    pub(in crate::elaboration) fn close(&mut self) -> Vec<LoweredStmt> {
        let Some(block) = self.blocks.pop() else { return Vec::new() };
        for key in block.bound {
            if let Some(held) = self.held.remove(&key) {
                self.holders.remove(&held.local);
            }
            self.closed.insert(key);
        }
        block.statements
    }

    /// The `let` statements of the innermost block made since the last call, to place before the statement just lowered.
    pub(in crate::elaboration) fn take_statements(&mut self) -> Vec<LoweredStmt> {
        self.blocks.last_mut().map(|block| std::mem::take(&mut block.statements)).unwrap_or_default()
    }

    /// Leaves the blocks inside the outermost one, for a value of the top of the root; what they were is given to
    /// [`Self::return_into`].
    pub(in crate::elaboration) fn leave_to_the_top(&mut self) -> InnerBlocks {
        self.leave_to(1)
    }

    /// Leaves the blocks inside the outermost loop of the run, for a value read in it and bound outside it; what they were is given to
    /// [`Self::return_into`].
    fn leave_the_loops(&mut self) -> InnerBlocks {
        self.leave_to(self.outside_loops.unwrap_or(self.blocks.len()))
    }

    /// Leaves the blocks inside the `kept` outermost ones, and the loops they stand in.
    fn leave_to(&mut self, kept: usize) -> InnerBlocks {
        let blocks = self.blocks.split_off(kept.min(self.blocks.len()));
        let bound = blocks.iter().flat_map(|block| block.bound.iter().copied());
        let held: BTreeMap<LetKey, HeldLet> = bound.filter_map(|key| self.held.remove(&key).map(|held| (key, held))).collect();
        let holders = held.values().filter_map(|held| self.holders.remove(&held.local).map(|holder| (held.local, holder))).collect();
        InnerBlocks { blocks, held, holders, outside_loops: self.outside_loops.take() }
    }

    /// Goes back into the blocks `inner`. A `let` a block outside them has bound since is read from there in them too.
    pub(in crate::elaboration) fn return_into(&mut self, inner: InnerBlocks) {
        let InnerBlocks { mut blocks, held, holders, outside_loops } = inner;
        self.outside_loops = outside_loops;
        for block in &mut blocks {
            block.bound.retain(|key| !self.held.contains_key(key));
        }
        self.blocks.append(&mut blocks);
        for (key, value) in held {
            self.held.entry(key).or_insert(value);
        }
        self.holders.extend(holders);
    }

    /// Enters a loop of the run: gives whether it is the outermost one of the root being lowered.
    fn enter_loop(&mut self) -> bool {
        let outermost = self.outside_loops.is_none() && !self.blocks.is_empty();
        if outermost {
            self.outside_loops = Some(self.blocks.len());
        }
        outermost
    }

    /// The `let`s of the body's own module the outermost block binds, each with its local.
    pub(in crate::elaboration) fn outermost_lets(&self) -> BTreeMap<DeclarationId, u32> {
        let own = self.blocks.first().map(|block| block.bound.as_slice()).unwrap_or_default().iter().filter(|(frame, _)| *frame == 0);
        own.filter_map(|key| self.held.get(key).map(|held| (key.1, held.local))).collect()
    }

    /// The position of the block a value that reads the locals `read` may be bound in: the innermost one that binds or declares one
    /// of them.
    fn outermost_for(&self, read: &[u32]) -> usize {
        let declared_in = |local: &u32| match self.holders.get(local) {
            Some(holder) => *holder,
            None => self.blocks.iter().rposition(|block| block.first_local <= *local).unwrap_or(0),
        };
        read.iter().map(declared_in).max().unwrap_or(0)
    }

    /// Whether `local` was declared in a block inside the outermost one.
    pub(in crate::elaboration) fn is_below_the_top(&self, local: u32) -> bool {
        self.blocks.get(1).is_some_and(|block| block.first_local <= local)
    }

    /// Binds `key` in the block at `position`.
    fn bind(&mut self, position: usize, key: LetKey, held: HeldLet, statement: LoweredStmt) {
        let Some(block) = self.blocks.get_mut(position) else { return };
        block.statements.push(statement);
        block.bound.push(key);
        self.held.insert(key, held);
        self.holders.insert(held.local, position);
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The value `lower` lowers as a root of its own: in a block that binds the body `let`s it reads and the temporaries its
    /// inlined calls declare.
    pub(in crate::elaboration) fn lower_from_root(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let outer = std::mem::take(&mut scope.values.named);
        scope.values.named.open_root(scope.values.locals.len());
        let ahead = std::mem::replace(&mut scope.values.ahead_of_the_block, true);
        let lowered = self.lower_opened_block(scope, lower);
        scope.values.ahead_of_the_block = ahead;
        scope.values.named = outer;
        lowered
    }

    /// The value `lower` lowers where it may not be evaluated each time the code around it is (an arm that is no block, the right
    /// operand of `&&`): in a block of its own, so what it binds is evaluated only with it.
    pub(in crate::elaboration) fn lower_in_block(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        scope.values.named.open(scope.values.locals.len());
        self.lower_opened_block(scope, lower)
    }

    /// The value `lower` lowers in the block just opened, which it closes.
    fn lower_opened_block(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let outer = std::mem::take(&mut scope.values.pending);
        let lowered = lower(self, scope);
        let mut statements = scope.values.named.close();
        statements.append(&mut scope.values.pending);
        scope.values.pending = outer;
        Some(self.after_statements(statements, lowered?))
    }

    /// `value` once `statements` have run: itself when there are none.
    pub(in crate::elaboration) fn after_statements(&mut self, statements: Vec<LoweredStmt>, value: LoweredExpr) -> LoweredExpr {
        if statements.is_empty() {
            return value;
        }
        let origin = self.state.values.expression_origins[value.index()].clone();
        let value_type = self.type_of(value);
        let block = self.emit(Expression::Block { statements: statements.clone(), value: Some(value) }, value_type, origin);
        self.note_block(block, &statements, Some(value));
        block
    }

    /// A read of the module-body `let` name `binding`: of the value it names, or of the part its pattern takes out of a whole, which is
    /// bound once for every name of the pattern (§8.2.13). `None` after a diagnostic, and for a name of no body `let`.
    pub(in crate::elaboration) fn lower_body_binding(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(value) = self.body_let_value(binding) {
            return self.lower_named_value(scope, binding, value, origin);
        }
        let taken = ConstEval::taken_from(self.state.design, binding)?;
        let whole = self.lower_named_value(scope, taken.item, taken.whole, origin)?;
        self.part_taken(scope, binding, whole)
    }

    /// What the module-body `let` name `binding` is of `value`, the lowered [`ConstEval::body_let_source`] of it.
    pub(in crate::elaboration) fn part_taken(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, value: LoweredExpr) -> Option<LoweredExpr> {
        let Some(taken) = ConstEval::taken_from(self.state.design, binding) else { return Some(value) };
        let parts = self.test_pattern(scope, &PatternSubject::Value(value), taken.pattern)?;
        parts.bindings.into_iter().find_map(|(bound, part)| (bound == binding).then_some(part))
    }

    /// A read of the module-body `let` `binding`, whose expression is `value`: the local that holds it, bound here when no open
    /// block holds it yet.
    pub(in crate::elaboration) fn lower_named_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, value: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let key = (scope.values.frame, binding);
        if let Some(held) = scope.values.named.held.get(&key).copied() {
            return Some(self.held_read(held, origin));
        }
        if scope.values.named.blocks.is_empty() || self.names_an_instance(binding, value) {
            return self.lowered_body_let(scope, value);
        }
        if self.is_repeated_site(scope, value) {
            return self.lower_outside_the_loops(scope, key, value, origin);
        }
        self.bind_named_value(scope, key, value, origin)
    }

    /// The code each pass of a loop of the run evaluates, as `lower` lowers it: a body `let` that makes a site and is first read in it is
    /// bound outside the loop.
    pub(in crate::elaboration) fn lower_in_loop<T>(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> T) -> T {
        let outermost = scope.values.named.enter_loop();
        let lowered = lower(self, scope);
        if outermost {
            scope.values.named.outside_loops = None;
        }
        lowered
    }

    /// The value `lower` lowers in a block of its own that each pass of a loop of the run evaluates.
    pub(super) fn lower_pass_in_block(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        self.lower_in_loop(scope, |values, scope| values.lower_in_block(scope, lower))
    }

    /// Whether a loop of the run repeats the code being lowered and `value`, the value of a body `let`, makes a site of an `analog` block
    /// itself: one another `let` it reads makes is bound with that `let`.
    fn is_repeated_site(&self, scope: &ElaboratorScope, value: BodyExpressionId) -> bool {
        let Some(outside) = scope.values.named.outside_loops.filter(|_| scope.analog.in_analog_block) else { return false };
        (scope.values.named.blocks.len() > outside || scope.values.loops.len() > scope.values.inline_exits.len()) && self.value_makes_a_site(value)
    }

    /// A read of the body `let` `key`, whose value `value` makes a site and is first read in a loop of the run. The `let` is a named value
    /// (§14.7.2a), so it is bound outside the loop, as it would be were it read ahead of it. One that may not be evaluated where the loop
    /// makes no pass (it can fault, it writes a record) stays in the loop, whose site is refused. `None` after a diagnostic.
    fn lower_outside_the_loops(&mut self, scope: &mut ElaboratorScope, key: LetKey, value: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let inner = scope.values.named.leave_the_loops();
        let left = (std::mem::take(&mut scope.values.inline_exits), std::mem::take(&mut scope.values.loops));
        let before: BTreeSet<LetKey> = scope.values.named.held.keys().copied().collect();
        let read = self.bind_named_value(scope, key, value, origin);
        let bound: Vec<LoweredExpr> = scope.values.named.held.iter().filter(|(key, _)| !before.contains(key)).map(|(_, held)| held.value).collect();
        (scope.values.inline_exits, scope.values.loops) = left;
        scope.values.named.return_into(inner);
        let read = read?;
        // a `limit` moved here is active in an iteration whose loop reads it in no pass (§14.7.4): the converged value is the same
        if bound.iter().all(|value| self.runs_unread(*value)) {
            return Some(read);
        }
        let Some(call) = bound.iter().find_map(|value| self.analog().first_unrolled_site_in(*value)) else { return Some(read) };
        self.analog().refuse_read_in_a_loop(call);
        None
    }

    /// A read of the body `let` `key`, whose value `value` is lowered here and bound in the block it belongs in.
    fn bind_named_value(&mut self, scope: &mut ElaboratorScope, key: LetKey, value: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let binding = key.1;
        // the inputs of a site made in an arm are read where that arm is reached: a read in another arm makes a site of its own, once: a
        // `let` that reads itself through `last_accepted` reads that site (§14.15.3)
        if scope.analog.in_analog_block && scope.values.named.closed.remove(&key) {
            let mut inside = vec![value];
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(value, &mut inside);
            self.state.structure.frames[scope.values.frame].forget_sites_of(&inside);
        }
        let outer = std::mem::take(&mut scope.values.pending);
        // the value is bound at the head of its block, ahead of the statements there
        let ahead = std::mem::replace(&mut scope.values.ahead_of_the_block, true);
        let lowered = self.lowered_body_let(scope, value);
        scope.values.ahead_of_the_block = ahead;
        let temporaries = std::mem::replace(&mut scope.values.pending, outer);
        let lowered = lowered?;
        if temporaries.is_empty() && self.is_leaf(lowered) || Self::holds_function(&self.type_of(lowered)) {
            scope.values.pending.extend(temporaries);
            return Some(lowered);
        }
        let lowered = self.after_statements(temporaries, lowered);
        let position = self.binding_block(scope, lowered, self.state.digital.structure.explicit_nodes.keyed(binding).is_some());
        let held = self.hold_body_let(scope, key, position, lowered);
        Some(self.held_read(held, origin))
    }

    /// The position of the block that binds the lowered value `lowered`, that of an explicit node where it `defines_a_node`.
    fn binding_block(&mut self, scope: &ElaboratorScope, lowered: LoweredExpr, defines_a_node: bool) -> usize {
        let innermost = scope.values.named.blocks.len() - 1;
        // the contribution that defines an explicit node runs whichever arms do: so does its value (`explicit_nodes.rs`)
        if !scope.analog.in_analog_block || !defines_a_node && !self.runs_unread(lowered) {
            return innermost;
        }
        scope.values.named.outermost_for(&self.free_locals(lowered)).min(innermost)
    }

    /// The `let` `key` bound to `lowered` by a new local in the block at `position`.
    fn hold_body_let(&mut self, scope: &mut ElaboratorScope, key: LetKey, position: usize, lowered: LoweredExpr) -> HeldLet {
        let name = Some(self.name_of_value(key.1)).filter(|name| !name.is_empty()).unwrap_or_else(|| "parts$".to_string());
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name, value_type: self.type_of(lowered), mutable: false });
        scope.values.local_initializers.insert(local, lowered);
        let statement = self.statement(Statement::Let { local, initial_value: lowered });
        let held = HeldLet { local, value: lowered };
        scope.values.named.bind(position, key, held, statement);
        held
    }

    /// A read of the local of `held`: of the type of its value, and continuous when it is.
    fn held_read(&mut self, held: HeldLet, origin: IrOrigin) -> LoweredExpr {
        let (value_type, continuous) = (self.type_of(held.value), self.continuous(held.value));
        let read = self.emit(Expression::Local(held.local), value_type, origin);
        self.state.values.expression_continuous[read.index()] = continuous;
        read
    }

    /// Whether the module-body `let` `binding` names what the elaboration builds, not a value: one written in generation, or the
    /// result of a placement, whose reads each stand for the placement.
    fn names_an_instance(&self, binding: DeclarationId, value: BodyExpressionId) -> bool {
        // the key of an explicit node names a value, and that of an element of an array no declaration (`explicit_elements.rs`)
        if self.state.digital.structure.explicit_nodes.keyed(binding).is_some() {
            return false;
        }
        let parent = self.state.design.declaration_data(binding).parent;
        if parent.is_some_and(|item| self.state.structure.generated.of(item).is_some()) {
            return true;
        }
        let peeled = self.state.design.inside_parentheses(value);
        matches!(self.state.design.expression_node(peeled).kind, BodyExpressionKind::Call { .. })
            && self.placed_module(peeled, self.state.constants.frame_params()).is_some_and(|module| matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.return_type.is_some()))
    }

    /// The value of a body `let` lowered where it is read. A `let` read by a `let` lowers one inside the other, as deep as
    /// the chain is long: each step runs on a stack that grows.
    fn lowered_body_let(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId) -> Option<LoweredExpr> {
        crate::stack::Stack::wide(|| self.structure().lower_body_let(scope, value))
    }

    /// Whether the lowered `expression` is one leaf, which costs no more to write again than a read of a local, and makes no site.
    fn is_leaf(&self, expression: LoweredExpr) -> bool {
        self.state.builder.expression_kind(expression).is_some_and(|kind| kind.operands().is_empty() && kind.statements().is_empty())
    }

    /// Whether a value of `value_type` is a function or holds one: a call of it reads what it was written as.
    fn holds_function(value_type: &ValueType) -> bool {
        match value_type {
            ValueType::Fn(..) => true,
            ValueType::Array(element, _) => Self::holds_function(element),
            ValueType::Tuple(parts) => parts.iter().any(Self::holds_function),
            _ => false,
        }
    }

    /// Whether the lowered `expression` does nothing but give its value, so it may be evaluated where no read of it is: it
    /// raises no fault and writes no record.
    fn runs_unread(&mut self, expression: LoweredExpr) -> bool {
        // whether a value can fault is read in the functions it calls, and one the builder does not hold yet is taken to fault
        self.functions().flush_functions();
        let state = &mut self.elaboration.state;
        if state.builder.whole_value_can_fault(&mut state.values.whole_fault_free, expression) {
            return false;
        }
        self.lowered_under(expression).into_iter().all(|at| {
            let written = self.state.builder.expression_kind(at).map(|kind| kind.statements().to_vec()).unwrap_or_default();
            !written.into_iter().any(|statement| matches!(self.state.builder.statement_kind(statement), Some(Statement::Emit { .. } | Statement::Trace { .. } | Statement::Commit { .. })))
        })
    }

    /// The lowered `expression` and every expression under it, its statements' included.
    fn lowered_under(&self, expression: LoweredExpr) -> Vec<LoweredExpr> {
        let (mut found, mut next) = (vec![expression], 0);
        while let Some(at) = found.get(next).copied() {
            next += 1;
            let Some(kind) = self.state.builder.expression_kind(at) else { continue };
            found.extend(kind.operands());
            found.extend(kind.statements().iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(Statement::operands));
        }
        found
    }

    /// The locals the lowered `expression` reads that no `let`, loop or closure inside it binds.
    pub(in crate::elaboration) fn free_locals(&self, expression: LoweredExpr) -> Vec<u32> {
        let (mut read, mut bound) = (Vec::new(), BTreeSet::new());
        let mut pending = vec![expression];
        while let Some(at) = pending.pop() {
            let Some(kind) = self.state.builder.expression_kind(at) else { continue };
            match kind {
                Expression::Local(local) => read.push(*local),
                Expression::ForRange { local, .. } => {
                    bound.insert(*local);
                }
                Expression::Closure { params, .. } => bound.extend(params.iter().copied()),
                _ => {}
            }
            pending.extend(kind.operands());
            for statement in kind.statements().iter().filter_map(|statement| self.state.builder.statement_kind(*statement)) {
                if let Statement::Let { local, .. } = statement {
                    bound.insert(*local);
                }
                pending.extend(statement.operands());
            }
        }
        read.retain(|local| !bound.contains(local));
        read
    }
}
