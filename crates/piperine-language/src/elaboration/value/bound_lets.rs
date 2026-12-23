//! [`NamedValues`]: a module-body `let` read more than once by the function being lowered is bound once in that
//! function (spec A14 of `front-end-scaling`, design §12.2). §8.2: wherever the name is read, the expression is
//! evaluated there; within one evaluation of a function every read sees the same params, probes and carriers, so one
//! evaluation gives every read its value. The expression is lowered once, at its first read, into a local of the
//! function, bound by a `let` at the top of the function immediately before the statement that holds the first read;
//! every later read reads the local. A `let` the function reads once is lowered in place, as before. An expression
//! that can fault, holds a site (`ddt`, `delay`, `limit`, a noise source, a stimulus), reads a continuous value (but for
//! a `let` of a chain, below, which is bound unless it reads a flow) or needs a statement of its own is lowered at each read, as before, so it is evaluated exactly where a read is
//! (FS-P7 AC 10). The POM is read, never written: the table is the elaborator's, for the function being lowered.
//!
//! A value lowered where the body holds no local of its own (a drive, a `ddt` state, a closure's body) is a **root**:
//! a chain of module-body `let`s, one whose value reads another and that the `let`s of the body read twice or more,
//! would be lowered once per path. Each such `let` has one local reserved in the body's table ([`LetSlot`]); the root
//! binds it in a block around its value, so it is lowered and evaluated once there (§8.2: one evaluation of the value
//! gives every read of the `let` the same value). A `let` that can fault stays in place, as above.
//!
//! A `let` of an `analog` block is read in a value that stands alone (a `ddx` value, a `ddt` state, a noise density) as
//! its source, so a chain of them would be lowered once per path too. Such a value binds each `let` of a chain it reads
//! twice or more in the same block, by a local it adds to the body's table. A block `let` is evaluated where it is written,
//! so one that can fault is bound as well.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::analog::explicit_elements::ExplicitElement;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::environment::BoundEnvironment;
use crate::elaboration::value::ValueLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationId, DeclarationKind, PomResolution};

/// The body `let`s of the function being lowered and the locals that hold the ones it binds.
#[derive(Default)]
pub(in crate::elaboration) struct NamedValues {
    /// Whether the function being lowered binds: its block is the one [`NamedValues::of_function`] counted.
    active: bool,
    /// How many times the function reads each body `let`, counted on the source before lowering: a read under a loop
    /// or in a closure counts twice, a `let` read by a `let` it lowers counts once for that `let`.
    reads: BTreeMap<DeclarationId, u32>,
    /// How deep the blocks being lowered nest; the function's own block is depth 1.
    depth: u32,
    /// The local that holds each bound `let`.
    bound: BTreeMap<DeclarationId, u32>,
    /// The `let`s lowered at each read for good: their expression could not be bound.
    in_place: BTreeSet<DeclarationId>,
    /// The `let` statements of the bindings made while the current top-level statement was lowered, placed before it.
    pending: Vec<LoweredStmt>,
    /// The root value being lowered, when the scope is lowering one.
    root: Option<ValueRoot>,
    /// How many locals the roots of the scope added to bind block `let`s.
    block_bound: usize,
}

/// The bindings of one root value.
#[derive(Default)]
struct ValueRoot {
    /// The reserved locals the root's block binds so far.
    bound: BTreeSet<u32>,
    /// Their `let` statements, each after the ones its value reads.
    statements: Vec<LoweredStmt>,
    /// The `let`s of a chain whose value the root cannot bind: lowered at each read.
    in_place: BTreeSet<DeclarationId>,
    /// For each `let` of a chain being lowered, innermost last, the reserved locals its value reads.
    reading: Vec<Vec<u32>>,
    /// How many reads of reserved locals the root has made.
    slot_reads: u32,
    /// The block `let`s of a chain the value reads twice or more: each is bound by the root's block.
    shared: BTreeSet<DeclarationId>,
    /// Whether the root binds each element of an array of signals the block holds, at its first read (`explicit_elements.rs`).
    shares_elements: bool,
    /// The block `let`s bound so far, each with what it was lowered from.
    held: BTreeMap<DeclarationId, Vec<BlockLet>>,
}

/// A `let` of an `analog` block that a root binds.
#[derive(Clone)]
struct BlockLet {
    /// The environment the source was lowered in: another iteration of a loop gives the name another.
    environment: Option<Rc<BoundEnvironment>>,
    /// The source.
    source: BodyExpressionId,
    /// The local that holds it.
    local: u32,
    /// The value bound.
    value: LoweredExpr,
}

impl BlockLet {
    /// Whether this binding holds `source` as lowered in `environment`.
    fn holds(&self, source: BodyExpressionId, environment: Option<&Rc<BoundEnvironment>>) -> bool {
        let same = match (&self.environment, environment) {
            (Some(held), Some(read)) => Rc::ptr_eq(held, read),
            (held, read) => held.is_none() && read.is_none(),
        };
        same && self.source == source
    }
}

/// The source of a value of an `analog` block, read where code stands alone.
pub(in crate::elaboration) struct HeldSource {
    /// The name of the value: the `let`, or the key of an element of an array of signals.
    pub(in crate::elaboration) binding: DeclarationId,
    /// The expression.
    pub(in crate::elaboration) source: BodyExpressionId,
    /// The environment it is read in.
    pub(in crate::elaboration) environment: Option<Rc<BoundEnvironment>>,
}

/// What a value bound at the top of a root may do there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LetEvaluation {
    /// It is evaluated where no read of it is: it raises no fault (a module-body `let`).
    WithoutFault,
    /// It is evaluated where it is written whether or not it is read (a block `let`): it may fault.
    Written,
}

/// The `let` statement a root made for a reserved local, which every other root that needs the local places too.
pub(in crate::elaboration) struct SlotBinding {
    /// The statement.
    statement: LoweredStmt,
    /// The reserved locals its value reads, bound before it.
    reads: Vec<u32>,
}

impl ValueRoot {
    /// Places the statement that binds `local`, after those of the locals its value reads, unless the root holds it.
    /// Every local `bindings` names reads only locals it names.
    fn place(&mut self, local: u32, bindings: &BTreeMap<u32, SlotBinding>) {
        let mut waiting = vec![local];
        while let Some(&next) = waiting.last() {
            let Some(binding) = bindings.get(&next).filter(|_| !self.bound.contains(&next)) else {
                waiting.pop();
                continue;
            };
            let missing: Vec<u32> = binding.reads.iter().copied().filter(|read| !self.bound.contains(read)).collect();
            if missing.is_empty() {
                self.statements.push(binding.statement);
                self.bound.insert(next);
                waiting.pop();
            } else {
                waiting.extend(missing);
            }
        }
    }
}

/// The local reserved in the body's table for a module-body `let` of a chain.
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct LetSlot {
    /// The local.
    local: u32,
    /// The expression first bound to it, whose type and continuity every read has; `None` while nothing binds it.
    value: Option<LoweredExpr>,
}

impl NamedValues {
    /// The table of a function whose block reads each body `let` as often as `reads` says.
    pub(in crate::elaboration) fn of_function(reads: BTreeMap<DeclarationId, u32>) -> NamedValues {
        NamedValues { active: true, reads, ..NamedValues::default() }
    }

    /// Enters a block; gives whether it is the function's own block.
    pub(in crate::elaboration) fn enter(&mut self) -> bool {
        self.depth += 1;
        self.active && self.depth == 1
    }

    /// Leaves a block.
    pub(in crate::elaboration) fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// The `let` statements to place before the top-level statement just lowered.
    pub(in crate::elaboration) fn take_pending(&mut self) -> Vec<LoweredStmt> {
        std::mem::take(&mut self.pending)
    }

    /// How many locals the roots of the scope added to bind block `let`s.
    pub(in crate::elaboration) fn block_bound(&self) -> usize {
        self.block_bound
    }

    /// Whether the root being lowered binds the elements of arrays of signals that a block holds.
    pub(in crate::elaboration) fn shares_elements(&self) -> bool {
        self.root.as_ref().is_some_and(|root| root.shares_elements)
    }

    /// Every body `let` bound so far, with the local that holds it.
    pub(in crate::elaboration) fn bound_lets(&self) -> &BTreeMap<DeclarationId, u32> {
        &self.bound
    }

    /// The local that holds `binding`, when it was bound.
    fn bound(&self, binding: DeclarationId) -> Option<u32> {
        self.bound.get(&binding).copied()
    }

    /// Whether a first read of `binding` should bind it: the function binds, reads it twice or more, and has not given
    /// up on it.
    fn binds(&self, binding: DeclarationId) -> bool {
        self.active && self.depth >= 1 && self.reads.get(&binding).is_some_and(|count| *count >= 2) && !self.in_place.contains(&binding)
    }
}

/// The count of the reads of the body `let`s in a function's block, on the source.
struct ReadCount<'v, 'e, 'd, 't> {
    /// The lowering that asks: its design and its body `let`s.
    lowering: &'v ValueLowering<'e, 'd, 't>,
    /// The reads counted so far.
    reads: BTreeMap<DeclarationId, u32>,
    /// Whether a `let` read is counted alone, without the reads of its value.
    direct_reads_only: bool,
}

impl ReadCount<'_, '_, '_, '_> {
    /// Counts the reads of `expr` and below it, each `weight` times.
    fn expression(&mut self, expr: BodyExpressionId, weight: u32) {
        crate::stack::Stack::deep(|| {
            let kind = &self.lowering.state.design.expression_node(expr).kind;
            if let BodyExpressionKind::Path(path) = kind
                && let Some(PomResolution::Declaration(decl)) = self.lowering.state.design.path_node(*path).segments.last().map(|s| s.resolution)
                && let Some(value) = self.lowering.plain_let_value(decl)
            {
                let count = self.reads.entry(decl).or_insert(0);
                let first = *count == 0;
                *count += weight;
                // the value is lowered once however often it is read: at its binding or at its one read
                if first && !self.direct_reads_only {
                    self.expression(value, 1);
                }
                return;
            }
            // a loop or a closure lowers its body more than once, or elsewhere: a read there counts as two
            let inner = match kind {
                BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::For { .. } | BodyExpressionKind::Closure { .. } => 2,
                _ => weight,
            };
            for child in crate::pom::BodyWalk::new(self.lowering.state.design).expression_children(kind) {
                self.expression(child, inner);
            }
        })
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The reads of each body `let` in the block `stmts` of a function, counted on the source.
    pub(in crate::elaboration) fn count_named_reads(&self, stmts: &[BodyStatementId]) -> BTreeMap<DeclarationId, u32> {
        let mut count = ReadCount { lowering: self, reads: BTreeMap::new(), direct_reads_only: false };
        let walk = crate::pom::BodyWalk::new(self.state.design);
        for stmt in stmts {
            // the definition of an explicit node is no read of it: its value is lowered where the node is read
            if matches!(self.state.design.statement_node(*stmt).kind, BodyStatementKind::Contribution { left, .. } if self.state.digital.structure.explicit_nodes.defines(left)) {
                continue;
            }
            for expr in walk.statement_children(*stmt) {
                count.expression(expr, 1);
            }
        }
        // an element of an array of signals is named by its indexes, whose reads the search counted (`explicit_elements.rs`)
        for node in self.state.digital.structure.explicit_nodes.of_the_body() {
            if let Some(element) = node.signal.element.as_ref().filter(|element| element.reads > 0) {
                *count.reads.entry(node.key).or_insert(0) += element.reads;
                count.expression(node.signal.value, 1);
            }
        }
        count.reads
    }

    /// Reserves, first in the body's table of locals, one local for each module-body `let` of `module` that a root may
    /// have to bind: its value reads a `let`, and the values of the body's `let`s read it twice or more. A chain without
    /// such a `let` is lowered in a number of expressions linear in its source.
    pub(in crate::elaboration) fn reserve_let_slots(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) {
        let mut reads: BTreeMap<DeclarationId, u32> = BTreeMap::new();
        let lets = self.state.design.declaration_data(module).children.iter().filter_map(|child| match &self.state.design.declaration_data(*child).kind {
            DeclarationKind::Let(declared) => Some(declared.value),
            _ => None,
        });
        // the value of an explicit node reads as that of a `let` does
        for value in lets.chain(self.state.digital.structure.explicit_nodes.body_values()) {
            for (binding, times) in self.direct_reads(value) {
                *reads.entry(binding).or_insert(0) += times;
            }
        }
        let mut chains: BTreeSet<DeclarationId> = reads.into_iter().filter(|(binding, times)| *times >= 2 && self.plain_let_value(*binding).is_some_and(|value| !self.direct_reads(value).is_empty())).map(|(binding, _)| binding).collect();
        let is_chain = |element: &ExplicitElement, value: BodyExpressionId| element.reads >= 2 && (element.reads_elements || !self.direct_reads(value).is_empty());
        chains.extend(self.state.digital.structure.explicit_nodes.of_the_body().filter(|node| node.signal.element.as_ref().is_some_and(|element| is_chain(element, node.signal.value))).map(|node| node.key));
        for binding in chains {
            let name = self.name_of_value(binding);
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name, value_type: ValueType::F64, mutable: false });
            self.state.digital.structure.let_slots.insert(binding, LetSlot { local, value: None });
        }
    }

    /// The reads of body `let`s written in `value` itself, without those of the values they stand for.
    fn direct_reads(&self, value: BodyExpressionId) -> BTreeMap<DeclarationId, u32> {
        let mut count = ReadCount { lowering: self, reads: BTreeMap::new(), direct_reads_only: true };
        count.expression(value, 1);
        count.reads
    }

    /// Gives each reserved local that was bound the type of its value, in the body's table and in the drives'.
    pub(in crate::elaboration) fn type_let_slots(&mut self, scope: &mut ElaboratorScope) {
        let structure = &mut self.elaboration.state.digital.structure;
        for slot in structure.let_slots.values() {
            if let Some(value) = slot.value {
                let value_type = self.elaboration.state.values.expression_types[value.index()].clone();
                // the drives' table holds the reserved locals at the same indexes
                structure.drive_locals.table[slot.local as usize].value_type = value_type.clone();
                scope.values.locals[slot.local as usize].value_type = value_type;
            }
        }
    }

    /// The root value `lower` lowers: itself, in a block that binds the `let`s of a chain it reads. Inside another root,
    /// that one's block binds them.
    pub(in crate::elaboration) fn lower_from_root(&mut self, scope: &mut ElaboratorScope, origin: IrOrigin, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        self.lower_sharing(scope, origin, ValueRoot::default(), lower)
    }

    /// The value `value` lowered in `scope`, which stands alone, as a root that binds the chains of block `let`s it reads.
    pub(in crate::elaboration) fn lower_standalone_value(&mut self, scope: &mut ElaboratorScope, origin: IrOrigin, value: BodyExpressionId) -> Option<LoweredExpr> {
        self.lower_standalone_reading(scope, origin, value, |values, scope| values.lower_expression(scope, value))
    }

    /// What `lower` gives of the expression `written` in `scope`, which stands alone, as a root that binds the chains of block `let`s
    /// `written` reads.
    pub(in crate::elaboration) fn lower_standalone_reading(&mut self, scope: &mut ElaboratorScope, origin: IrOrigin, written: BodyExpressionId, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let shared = self.shared_block_lets(scope, written);
        self.lower_sharing(scope, origin, ValueRoot { shared, shares_elements: true, ..ValueRoot::default() }, lower)
    }

    /// The block `let`s `value` reads twice or more, the reads of each `let` it reads counted once, whose source reads a
    /// `let`: a chain, which would be lowered once per path.
    fn shared_block_lets(&self, scope: &ElaboratorScope, value: BodyExpressionId) -> BTreeSet<DeclarationId> {
        let walk = crate::pom::BodyWalk::new(self.state.design);
        let mut reads: BTreeMap<DeclarationId, u32> = BTreeMap::new();
        let mut chains = BTreeSet::new();
        let mut waiting = vec![(None, value)];
        while let Some((reader, expression)) = waiting.pop() {
            let mut inside = vec![expression];
            walk.descendants_depth_first(expression, &mut inside);
            for node in inside {
                let BodyExpressionKind::Path(path) = &self.state.design.expression_node(node).kind else { continue };
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { continue };
                let Some(source) = scope.values.let_sources.get(&decl) else { continue };
                chains.extend(reader);
                let count = reads.entry(decl).or_insert(0);
                *count += 1;
                if *count == 1 {
                    waiting.push((Some(decl), *source));
                }
            }
        }
        chains.retain(|binding| reads.get(binding).is_some_and(|count| *count >= 2));
        chains
    }

    /// A read of the block `let` `binding` in a value that stands alone: its source lowered in its environment, or the local
    /// the root bound it to when it is one of a chain.
    pub(in crate::elaboration) fn read_let_source(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, origin: IrOrigin) -> Option<LoweredExpr> {
        let source = scope.values.let_sources[&binding];
        let environment = scope.values.let_environment.get(&binding).cloned();
        let shares = scope.values.named.root.as_ref().is_some_and(|root| root.shared.contains(&binding));
        self.read_held_source(scope, HeldSource { binding, source, environment }, shares, origin, |values, scope| {
            let entered = scope.enter_environment_of(binding);
            let lowered = crate::stack::Stack::deep(|| values.lower_expression(scope, source));
            scope.restore_environment(entered);
            lowered
        })
    }

    /// A read of the value of the block `held` in a value that stands alone: what `lower` gives, or, where the root `shares` it, the
    /// local the root bound it to at its first read.
    pub(in crate::elaboration) fn read_held_source(&mut self, scope: &mut ElaboratorScope, held: HeldSource, shares: bool, origin: IrOrigin, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let HeldSource { binding, source, environment } = held;
        let shares = shares && scope.values.named.root.as_ref().is_some_and(|root| !root.in_place.contains(&binding));
        if shares
            && let Some(held) = scope.values.named.root.as_ref().and_then(|root| root.held.get(&binding)?.iter().find(|held| held.holds(source, environment.as_ref())).cloned())
        {
            return Some(self.slot_read(scope, held.local, held.value, origin));
        }
        let outer = shares.then(|| std::mem::take(&mut scope.values.pending));
        let lowered = lower(self, scope);
        let Some(outer) = outer else { return lowered };
        let temporaries = std::mem::replace(&mut scope.values.pending, outer);
        let lowered = lowered?;
        let mut readable: BTreeSet<u32> = scope.values.named.bound.values().copied().collect();
        readable.extend(scope.values.named.root.iter().flat_map(|root| root.bound.iter().copied()));
        if !temporaries.is_empty() || !self.evaluates_at_the_top(lowered, &readable, LetEvaluation::Written) {
            scope.values.pending.extend(temporaries);
            if let Some(root) = scope.values.named.root.as_mut() {
                root.in_place.insert(binding);
            }
            return Some(lowered);
        }
        let name = self.name_of_value(binding);
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name, value_type: self.type_of(lowered), mutable: false });
        let statement = self.statement(Statement::Let { local, initial_value: lowered });
        if let Some(root) = scope.values.named.root.as_mut() {
            root.statements.push(statement);
            root.bound.insert(local);
            root.held.entry(binding).or_default().push(BlockLet { environment, source, local, value: lowered });
        }
        Some(self.slot_read(scope, local, lowered, origin))
    }

    /// [`Self::lower_from_root`] for the root `root`, which says what of a block it binds.
    fn lower_sharing(&mut self, scope: &mut ElaboratorScope, origin: IrOrigin, root: ValueRoot, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        if scope.values.named.root.is_some() {
            return lower(self, scope);
        }
        scope.values.named.root = Some(root);
        let lowered = lower(self, scope);
        let root = scope.values.named.root.take().unwrap_or_default();
        scope.values.named.block_bound += root.held.values().map(Vec::len).sum::<usize>();
        let lowered = lowered?;
        if root.statements.is_empty() {
            return Some(lowered);
        }
        let ty = self.type_of(lowered);
        Some(self.emit(Expression::Block { statements: root.statements, value: Some(lowered) }, ty, origin))
    }

    /// A read of the chain `let` `binding`, which holds `slot`, inside a root value: the local, bound by the root's block
    /// at its first read when its value raises no fault and needs no statement; else the value lowered here.
    fn let_of_root(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, slot: LetSlot, value: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(bound) = slot.value {
            let named = &mut scope.values.named;
            let block_holds = named.bound(binding) == Some(slot.local);
            if let Some(root) = named.root.as_mut() {
                if !block_holds {
                    root.place(slot.local, &self.state.digital.structure.slot_bindings);
                }
                if block_holds || root.bound.contains(&slot.local) {
                    return Some(self.slot_read(scope, slot.local, bound, origin));
                }
            }
        }
        if scope.values.named.root.as_ref().is_some_and(|root| root.in_place.contains(&binding)) {
            return self.lowered_body_let(scope, value);
        }
        self.bind_in_root(scope, binding, slot, value, origin)
    }

    /// The first read of the chain `let` `binding` any root makes: its value lowered, bound to `slot` by a statement the
    /// root holds, or left in place.
    fn bind_in_root(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, slot: LetSlot, value: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let outer = std::mem::take(&mut scope.values.pending);
        if let Some(root) = scope.values.named.root.as_mut() {
            root.reading.push(Vec::new());
        }
        let lowered = self.lowered_body_let(scope, value);
        let reads = scope.values.named.root.as_mut().and_then(|root| root.reading.pop()).unwrap_or_default();
        let temporaries = std::mem::replace(&mut scope.values.pending, outer);
        let lowered = lowered?;
        let bound = scope.values.named.root.as_ref().map(|root| root.bound.clone()).unwrap_or_default();
        let readable: BTreeSet<u32> = bound.iter().copied().chain(scope.values.named.bound.values().copied()).collect();
        if !temporaries.is_empty() || !self.evaluates_at_the_top(lowered, &readable, LetEvaluation::WithoutFault) {
            scope.values.pending.extend(temporaries);
            if let Some(root) = scope.values.named.root.as_mut() {
                root.in_place.insert(binding);
            }
            return Some(lowered);
        }
        let statement = self.statement(Statement::Let { local: slot.local, initial_value: lowered });
        if let Some(root) = scope.values.named.root.as_mut() {
            root.statements.push(statement);
            root.bound.insert(slot.local);
        }
        // another root places the same statement, when every local it reads is one a root can place
        if reads.iter().all(|read| self.state.digital.structure.slot_bindings.contains_key(read)) {
            self.state.digital.structure.slot_bindings.insert(slot.local, SlotBinding { statement, reads });
        }
        self.state.digital.structure.let_slots.insert(binding, LetSlot { value: Some(lowered), ..slot });
        Some(self.slot_read(scope, slot.local, lowered, origin))
    }

    /// A read of the reserved local `local`, bound to `value`: of its type, and continuous when it is.
    fn slot_read(&mut self, scope: &mut ElaboratorScope, local: u32, value: LoweredExpr, origin: IrOrigin) -> LoweredExpr {
        if let Some(root) = scope.values.named.root.as_mut() {
            root.slot_reads += 1;
            if let Some(reads) = root.reading.last_mut() {
                reads.push(local);
            }
        }
        let (ty, continuous) = (self.type_of(value), self.continuous(value));
        let read = self.emit(Expression::Local(local), ty, origin);
        self.state.values.expression_continuous[read.index()] = continuous;
        read
    }

    /// The value of `binding` when it is a module-body `let` that holds a value: not one written in generation, not the
    /// result of a placement.
    fn plain_let_value(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        // an explicit node reads as a `let` of its expression (`explicit_nodes.rs`)
        if let Some(value) = self.state.digital.structure.explicit_nodes.body_value(binding) {
            return Some(value);
        }
        let value = self.body_let_value(binding)?;
        let parent = self.state.design.declaration_data(binding).parent;
        if parent.is_some_and(|item| self.state.structure.generated.of(item).is_some()) {
            return None;
        }
        let peeled = self.peel_parentheses(value);
        let placement = matches!(self.state.design.expression_node(peeled).kind, BodyExpressionKind::Call { .. })
            && self.placed_module(peeled, self.state.constants.frame_params()).is_some_and(|module| matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(data) if data.return_type.is_some()));
        (!placement).then_some(value)
    }

    /// A read of the module-body `let` `binding`, whose expression is `value`: the local that holds it when the function
    /// bound it, else the expression lowered here, bound when this is the first of two reads or more.
    pub(in crate::elaboration) fn lower_named_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, value: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        if scope.values.frame == 0 && scope.values.named.root.is_some()
            && let Some(slot) = self.state.digital.structure.let_slots.get(&binding).copied()
        {
            return self.let_of_root(scope, binding, slot, value, origin);
        }
        // a standalone scope (a `ddt` state, a drive) and a closure read no local of the function: in place, unless the
        // `let` is one of a chain, which their root binds
        let in_function = !scope.digital.no_locals && scope.analog.nesting == 0 && scope.values.frame == 0;
        if in_function && let Some(local) = scope.values.named.bound(binding) {
            let ty = scope.values.locals[local as usize].value_type.clone();
            let continuous = scope.values.local_initializers.get(&local).is_some_and(|value| self.continuous(*value));
            let read = self.emit(Expression::Local(local), ty, origin);
            self.state.values.expression_continuous[read.index()] = continuous;
            return Some(read);
        }
        if !in_function && scope.values.shared_lets.is_some() {
            return self.shared_body_let(scope, binding, value);
        }
        if !in_function || !scope.values.named.binds(binding) {
            return self.lowered_body_let(scope, value);
        }
        let outer = std::mem::take(&mut scope.values.pending);
        let lowered = self.lowered_body_let(scope, value);
        let temporaries = std::mem::replace(&mut scope.values.pending, outer);
        let lowered = lowered?;
        let bound: BTreeSet<u32> = scope.values.named.bound.values().copied().collect();
        // a continuous value is bound only for a `let` of a chain, which would be lowered once per path; one that reads a flow
        // is not, since a flow read between two contributions is the sum so far
        let chain = self.state.digital.structure.let_slots.contains_key(&binding);
        let continuous = self.continuous(lowered);
        // the search for explicit nodes admits a flow only when it is an unknown of the solve, which no contribution changes
        let explicit = self.state.digital.structure.explicit_nodes.body_value(binding).is_some();
        let unbindable = continuous && !explicit && (!chain || self.reads_flow(lowered));
        if !temporaries.is_empty() || unbindable || !self.evaluates_at_the_top(lowered, &bound, LetEvaluation::WithoutFault) {
            scope.values.pending.extend(temporaries);
            scope.values.named.in_place.insert(binding);
            return Some(lowered);
        }
        let ty = self.type_of(lowered);
        let name = self.name_of_value(binding);
        // a `let` of a chain has its local reserved: the block and the roots bind the same one
        let local = match self.state.digital.structure.let_slots.get(&binding).copied() {
            Some(slot) => {
                self.state.digital.structure.let_slots.insert(binding, LetSlot { value: Some(lowered), ..slot });
                scope.values.locals[slot.local as usize].value_type = ty.clone();
                slot.local
            }
            None => {
                let local = scope.values.locals.len() as u32;
                scope.values.locals.push(Local { name, value_type: ty.clone(), mutable: false });
                local
            }
        };
        scope.values.local_initializers.insert(local, lowered);
        let statement = self.statement(Statement::Let { local, initial_value: lowered });
        let named = &mut scope.values.named;
        named.pending.push(statement);
        named.bound.insert(binding, local);
        let read = self.emit(Expression::Local(local), ty, origin);
        self.state.values.expression_continuous[read.index()] = continuous;
        Some(read)
    }

    /// A read of the body `let` `binding` while the operating-point variables of a body are lowered: the expression an
    /// earlier variable lowered for it, else the value lowered here and kept for the next, when it needed no statement and
    /// no local of its own (one that did is lowered again at each read, as before).
    fn shared_body_let(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, value: BodyExpressionId) -> Option<LoweredExpr> {
        if let Some(lowered) = scope.values.shared_lets.as_ref().and_then(|shared| shared.get(&binding).copied()) {
            return Some(lowered);
        }
        let (pending, locals) = (scope.values.pending.len(), scope.values.locals.len());
        let slot_reads = scope.values.named.root.as_ref().map(|root| root.slot_reads);
        let lowered = self.lowered_body_let(scope, value)?;
        // a value that reads a reserved local stands only in the root that binds it
        if scope.values.pending.len() == pending && scope.values.locals.len() == locals
            && scope.values.named.root.as_ref().map(|root| root.slot_reads) == slot_reads
            && let Some(shared) = scope.values.shared_lets.as_mut()
        {
            shared.insert(binding, lowered);
        }
        Some(lowered)
    }

    /// The value of a body `let` lowered where it is read. A `let` read by a `let` lowers one inside the other, as deep as
    /// the chain is long: each step runs on a stack that grows.
    fn lowered_body_let(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId) -> Option<LoweredExpr> {
        crate::stack::Stack::wide(|| self.structure().lower_body_let(scope, value))
    }

    /// Whether the lowered `expr` reads the flow of a branch. A bound local reads none: a `let` that does is not bound.
    fn reads_flow(&self, expr: LoweredExpr) -> bool {
        crate::stack::Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(expr) else { return true };
            matches!(kind, Expression::Flow { .. }) || kind.operands().into_iter().any(|operand| self.reads_flow(operand))
        })
    }

    /// Whether the lowered `expr` may be evaluated at the top of a root: it holds no statement, reads no local but the
    /// bound ones (`bound`) and, unless `evaluation` says it is evaluated there anyway, raises no fault. A form not named
    /// here is taken to fault or to hold a site.
    fn evaluates_at_the_top(&self, expr: LoweredExpr, bound: &BTreeSet<u32>, evaluation: LetEvaluation) -> bool {
        crate::stack::Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(expr) else { return false };
            let own = match kind {
                Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Param(_) | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => true,
                Expression::Probe { .. } | Expression::Environment(_) | Expression::Carrier(_) | Expression::Flow { .. } | Expression::Default(_) => true,
                Expression::Local(local) => bound.contains(local),
                Expression::Unary { .. } | Expression::If { .. } | Expression::Math { .. } | Expression::Same { .. } | Expression::Tuple(_) | Expression::Array(_) => true,
                Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::IsVariant { .. } | Expression::Unwrap { .. } | Expression::Length(_) => true,
                Expression::Binary { .. } | Expression::Method { .. } => true,
                Expression::Block { statements, .. } => statements.is_empty(),
                Expression::Cast { .. } => evaluation == LetEvaluation::Written || self.type_of(expr) == ValueType::F64,
                Expression::Call { .. } | Expression::Index { .. } | Expression::VariantField { .. } => evaluation == LetEvaluation::Written,
                Expression::Derivative(_) | Expression::Delay(_) | Expression::Noise(_) | Expression::Convolution(_) | Expression::LastAccepted(_) => evaluation == LetEvaluation::Written,
                _ => false,
            };
            let left = match kind {
                Expression::Binary { left, .. } => Some(self.type_of(*left)),
                _ => None,
            };
            let own = own && (evaluation == LetEvaluation::Written || !kind.can_fault_itself(&self.type_of(expr), left.as_ref()));
            own && kind.operands().into_iter().all(|operand| self.evaluates_at_the_top(operand, bound, evaluation))
        })
    }
}
