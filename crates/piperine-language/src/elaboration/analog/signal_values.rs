//! The value of an explicit signal that keeps its unknown, for the derivatives that read the signal (§6 rule 19, §14.2.3).
//!
//! The potential of an explicit signal is the expression of its one contribution, and an unknown the solver holds for it changes no
//! meaning (Appendix C.1.2, note 7). A read of such a signal is a probe of its node. Before the pass over a body
//! (`partial.rs`), the value contributed to each signal a `ddx` of the body reads is held by a local, which the contribution reads in
//! turn, and the pass takes the tangent of that local where a derivative meets the probe. The statements that compute the value
//! run ahead of the statements that read the signal, which gives what the source order gives: a contribution has no order (§11 rule 1).
//!
//! Where no local of the code can hold the value - the code stands outside the `analog` blocks, the signal is one of a child, or the
//! statement that contributes it reads it itself - the part of the block that computes it is lowered once more, for this code alone
//! (`reach/signal_copies.rs`). A copy contributes nothing: what is read of it is its tangent.
//!
//! A signal whose contribution depends on its own potential within the solve is an unknown of its own, constant to any other
//! derivative, and so is one with several contributions. What the code reads of a signal of an instance itself (`v(inst.w)`) is the
//! result of that instance, constant too (`instance_results.rs`).
//!
//! A `let` of an instance the reader takes from potentials (`reach/published_lets.rs`) is a value of the reader's code, so it is followed as a
//! signal is: the part of the block of the instance that computes it is what is lowered again.
//!
//! The pass is told what each `ddt` and `delay` of the body reads too: a `delay` by zero moves as its operand, and a `ddt`, a site or a
//! term of a signal, of a value that moves with the probe is refused (§14.2.3).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Addend, BinaryOp, DelayedValue, Expression, ExpressionId as LoweredExpr, HistoryOperator, HistoryRole, HistorySiteId, IrBuilder, Local, Operator, Place, QuantityRole, SignalValues, Statement, StatementId as LoweredStmt, Terminal, UnaryOp, ValueType, Variable};

use super::AnalogLowering;
use super::branches::BranchTable;
use super::flow_order::{FactsWalk, StatementFacts};
use super::site_uses::SiteUses;
use super::state::UndifferentiatedCall;
use crate::elaboration::digital::carriers::Structure;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};
use crate::stack::Stack;

/// A contribution to a branch of a node, in the lowered code.
#[derive(Clone)]
struct NodeContribution {
    /// The branch.
    branch: u32,
    /// The statement.
    statement: LoweredStmt,
    /// The position, in the statement list of the body, of the statement that is or holds it.
    at: usize,
    /// The expression whose statements it is one of; `None` for a statement of the list itself.
    within: Option<LoweredExpr>,
    /// Its terms.
    addends: Vec<Addend>,
    /// Whether it gives the potential of the node against the reference.
    is_whole_potential: bool,
}

/// The locals that hold the sums of the terms of a contribution.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct HeldTerms {
    /// That of the direct terms.
    value: Option<u32>,
    /// That of the values its `ddt` terms differentiate.
    rate: Option<u32>,
}

/// What a walk over the code of a body finds for the derivatives in it.
#[derive(Default)]
struct SignalReads {
    /// The contributions to each node.
    contributions: BTreeMap<u32, Vec<NodeContribution>>,
    /// The expressions each local is given a value by, or that decide whether it is, each with the position of its statement.
    writes: BTreeMap<u32, Vec<(usize, LoweredExpr)>>,
    /// The values the `ddx` calls differentiate, each with the variable.
    differentiated: Vec<(LoweredExpr, Variable)>,
    /// The nodes the probes of the statement at each position read.
    probed: BTreeMap<usize, BTreeSet<u32>>,
    /// The nodes the sites whose results the statement at each position reads take their inputs from.
    sampled: BTreeMap<usize, BTreeSet<u32>>,
}

/// The walk that fills a [`SignalReads`].
struct SignalWalk<'a> {
    /// The builder that holds the code.
    builder: &'a IrBuilder,
    /// The sites of the body.
    sites: &'a Structure,
    /// The branches of the body.
    branches: &'a BranchTable,
    /// The locals that are flow sums: a derivative reads one as the flow of its branch, not as the terms added to it.
    flows: &'a [u32],
    /// What was found.
    reads: SignalReads,
    /// The conditions around the point the walk stands at.
    conditions: Vec<LoweredExpr>,
}

impl SignalWalk<'_> {
    /// The statement `id`, in the statement at `at`, one of the statements of `within`.
    fn statement(&mut self, at: usize, id: LoweredStmt, within: Option<LoweredExpr>) {
        let Some(kind) = self.builder.statement_kind(id) else { return };
        match kind {
            Statement::Let { local, initial_value } => self.write(at, *local, &[*initial_value]),
            Statement::Assign { place, value, .. } => {
                let given: Vec<LoweredExpr> = [*value].into_iter().chain(place.index_operands()).collect();
                self.write(at, place.local, &given);
            }
            Statement::Contribute { branch, quantity, addends } => {
                if let Some(ends) = self.branches.get(*branch) {
                    for (node, other) in [(ends.plus, ends.minus), (ends.minus, ends.plus)] {
                        let Terminal::Node(number) = node else { continue };
                        let is_whole_potential = *quantity == QuantityRole::Potential && node == ends.plus && other == Terminal::Ground;
                        let contribution = NodeContribution { branch: *branch, statement: id, at, within, addends: addends.clone(), is_whole_potential };
                        self.reads.contributions.entry(number).or_default().push(contribution);
                    }
                }
            }
            _ => {}
        }
        for operand in kind.operands() {
            self.expression(at, operand);
        }
    }

    /// Notes that `values`, and the conditions around the point, give `local` its value.
    fn write(&mut self, at: usize, local: u32, values: &[LoweredExpr]) {
        if self.flows.contains(&local) {
            return;
        }
        let given = values.iter().chain(&self.conditions).map(|value| (at, *value));
        self.reads.writes.entry(local).or_default().extend(given);
    }

    /// The expression `id`, in the statement at `at`.
    fn expression(&mut self, at: usize, id: LoweredExpr) {
        Stack::deep(|| {
            let Some(kind) = self.builder.expression_kind(id) else { return };
            match kind {
                Expression::Ddx { value, variable } => self.reads.differentiated.push((*value, *variable)),
                Expression::Probe { plus, minus } => self.reads.probed.entry(at).or_default().extend(SignalReads::nodes_of([*plus, *minus])),
                Expression::History(HistorySiteId { operator: HistoryOperator::Derivative | HistoryOperator::Delay, .. }) => {
                    let inputs = FactsWalk::inputs_read_by(self.sites, kind);
                    for input in inputs.into_iter().flat_map(|input| SiteUses::expressions_in(self.builder, input)) {
                        if let Some(Expression::Probe { plus, minus }) = self.builder.expression_kind(input) {
                            self.reads.sampled.entry(at).or_default().extend(SignalReads::nodes_of([*plus, *minus]));
                        }
                    }
                }
                _ => {}
            }
            let (decides, chosen) = match kind {
                Expression::If { condition, then, otherwise } => (Some(*condition), vec![*then, *otherwise]),
                Expression::Dispatch { value, arms } => (Some(*value), arms.iter().map(|arm| arm.body).collect()),
                _ => (None, kind.operands()),
            };
            if let Expression::Dispatch { value, arms } = kind {
                for local in arms.iter().flat_map(|arm| arm.environment.iter()) {
                    self.write(at, *local, &[*value]);
                }
            }
            if let Some(condition) = decides {
                self.expression(at, condition);
                self.conditions.push(condition);
            }
            for operand in chosen {
                self.expression(at, operand);
            }
            for statement in kind.statements() {
                self.statement(at, *statement, Some(id));
            }
            if decides.is_some() {
                self.conditions.pop();
            }
        });
    }
}

impl SignalReads {
    /// What the code `statements` of a body whose branches are `branches`, whose flow sums are the locals `flows` and whose sites are
    /// `sites` holds.
    fn of((builder, sites): (&IrBuilder, &Structure), (branches, flows): (&BranchTable, &[u32]), statements: &[LoweredStmt]) -> SignalReads {
        let mut walk = SignalWalk { builder, sites, branches, flows, reads: SignalReads::default(), conditions: Vec::new() };
        for (at, statement) in statements.iter().enumerate() {
            walk.statement(at, *statement, None);
        }
        walk.reads
    }

    /// The nodes among `ends`.
    fn nodes_of(ends: [Terminal; 2]) -> impl Iterator<Item = u32> {
        ends.into_iter().filter_map(|end| match end {
            Terminal::Node(node) => Some(node),
            _ => None,
        })
    }

    /// The nodes a derivative of the code reads, through locals, through the values of `signals` and through what a `ddt` or a `delay`
    /// reads. A derivative reads its own variable as the variable.
    fn differentiated_through(&self, code: (&IrBuilder, &Structure), signals: &BTreeMap<u32, NodeContribution>) -> BTreeSet<u32> {
        let mut roots: Vec<(Variable, Vec<LoweredExpr>)> = Vec::new();
        for (value, variable) in &self.differentiated {
            match roots.iter_mut().find(|(of, _)| of == variable) {
                Some((_, values)) => values.push(*value),
                None => roots.push((*variable, vec![*value])),
            }
        }
        roots.into_iter().flat_map(|(variable, values)| self.moved_with(code, signals, variable, values)).collect()
    }

    /// The nodes the values `open` read that are no part of `variable`.
    fn moved_with(&self, (builder, sites): (&IrBuilder, &Structure), signals: &BTreeMap<u32, NodeContribution>, variable: Variable, mut open: Vec<LoweredExpr>) -> BTreeSet<u32> {
        let (mut nodes, mut locals) = (BTreeSet::new(), BTreeSet::new());
        while let Some(value) = open.pop() {
            for kind in SiteUses::expressions_in(builder, value).into_iter().filter_map(|at| builder.expression_kind(at)) {
                match kind {
                    Expression::Local(local) if locals.insert(*local) => open.extend(self.writes.get(local).into_iter().flatten().map(|(_, value)| *value)),
                    Expression::Probe { plus, minus } if !Self::is_variable(variable, *plus, *minus) => {
                        for node in Self::nodes_of([*plus, *minus]).filter(|node| nodes.insert(*node)) {
                            open.extend(signals.get(&node).into_iter().flat_map(|signal| &signal.addends).map(|addend| addend.value));
                        }
                    }
                    Expression::History(HistorySiteId { operator: HistoryOperator::Derivative | HistoryOperator::Delay, .. }) => open.extend(FactsWalk::inputs_read_by(sites, kind)),
                    _ => {}
                }
            }
        }
        nodes
    }

    /// Whether the potential between `plus` and `minus` is `variable`, named either way round.
    fn is_variable(variable: Variable, plus: Terminal, minus: Terminal) -> bool {
        matches!(variable, Variable::Potential { plus: above, minus: below } if (plus, minus) == (above, below) || (plus, minus) == (below, above))
    }

    /// Whether the value contributed to the node `signal`, one of `signals`, depends on the potential of the node within the solve: through
    /// the locals written before the contribution, the sites whose results it reads and the other signals.
    fn depends_on_itself(&self, (builder, sites): (&IrBuilder, &Structure), signals: &BTreeMap<u32, NodeContribution>, signal: u32) -> bool {
        let Some(own) = signals.get(&signal) else { return false };
        let mut met: BTreeSet<(u32, usize)> = BTreeSet::new();
        let mut through = BTreeSet::from([signal]);
        let mut open: Vec<(LoweredExpr, usize)> = own.addends.iter().map(|addend| (addend.value, own.at)).collect();
        while let Some((value, before)) = open.pop() {
            for kind in SiteUses::expressions_in(builder, value).into_iter().filter_map(|at| builder.expression_kind(at)) {
                match kind {
                    Expression::Local(local) if met.insert((*local, before)) => {
                        let written = self.writes.get(local).into_iter().flatten().filter(|(at, _)| *at <= before);
                        open.extend(written.map(|(_, value)| (*value, before)));
                    }
                    Expression::Probe { plus, minus } => {
                        for node in Self::nodes_of([*plus, *minus]) {
                            if node == signal {
                                return true;
                            }
                            if let Some(other) = signals.get(&node).filter(|_| through.insert(node)) {
                                open.extend(other.addends.iter().map(|addend| (addend.value, other.at)));
                            }
                        }
                    }
                    _ => open.extend(FactsWalk::inputs_read_by(sites, kind).into_iter().map(|input| (input, before))),
                }
            }
        }
        false
    }
}

/// A statement of the body where the statements are put in the order the signals ask for.
struct OrderedStatement {
    /// The statement.
    statement: LoweredStmt,
    /// What it reads and writes.
    facts: StatementFacts,
    /// The locals that hold the values of the signals it probes.
    signals: BTreeSet<u32>,
}

impl OrderedStatement {
    /// Whether this statement, which stands before `later`, has to stay before it.
    fn stays_before(&self, later: &OrderedStatement) -> bool {
        let (first, second) = (&self.facts, &later.facts);
        let values = !first.writes.is_disjoint(&second.reads) || !first.writes.is_disjoint(&second.writes) || !first.reads.is_disjoint(&second.writes);
        let flows = !first.adds.is_disjoint(&second.flow_reads) || !first.flow_reads.is_disjoint(&second.adds);
        values || flows || (first.effects && second.effects) || !first.writes.is_disjoint(&later.signals)
    }

    /// Moves the statement at `last`, with the statements it depends on, ahead of the one at `first`; `false`, moving nothing, when it
    /// depends on that one.
    fn move_ahead(statements: &mut Vec<OrderedStatement>, first: usize, last: usize) -> bool {
        let mut moved = vec![last];
        for at in (first..last).rev() {
            if moved.iter().any(|later| statements[at].stays_before(&statements[*later])) {
                moved.push(at);
            }
        }
        if moved.contains(&first) {
            return false;
        }
        // from the last one down, each lands ahead of those moved before it
        for (already, at) in moved.into_iter().enumerate() {
            let statement = statements.remove(at + already);
            statements.insert(first, statement);
        }
        true
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// `statements`, the code the `ddx` calls `calls` stand in, where the value of every explicit signal a derivative reads the unknown of
    /// is held by a local bound ahead of the reads, and what the pass is told. `in_block` for the code of the `analog` blocks of the body,
    /// which holds their contributions. `None` after a diagnostic.
    pub(super) fn bind_signal_values(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>, calls: &[UndifferentiatedCall], in_block: bool) -> Option<(Vec<LoweredStmt>, SignalValues)> {
        let mut values = SignalValues::default();
        let mut statements = self.learn_sites(scope, statements, &mut values);
        let reads = self.signal_reads(scope, &statements);
        if !reads.probed.values().chain(reads.sampled.values()).flatten().any(|node| self.holds_a_value(*node)) {
            return Some((statements, values));
        }
        let signals = self.whole_potentials(&scope.analog.branches, &reads);
        let constant = reads.contributions.keys().copied().filter(|node| !signals.contains_key(node)).collect();
        let mut followed = FollowedSignals { calls, in_block, values, signals, places: self.contributed_nodes(), constant, apart: BTreeSet::new(), judged: BTreeSet::new(), copies: BTreeMap::new() };
        while let Some(next) = self.follow_signals(scope, &mut statements, &mut followed) {
            next?;
        }
        // each signal is judged with every other one it reads: one that comes back to itself keeps its unknown
        let reads = self.signal_reads(scope, &statements);
        let code = (&self.state.builder, &self.state.digital.structure);
        let held: BTreeSet<u32> = followed.values.held.keys().chain(followed.values.rates.keys()).copied().collect();
        for node in held.into_iter().filter(|node| reads.depends_on_itself(code, &followed.signals, *node)) {
            followed.values.held.remove(&node);
            followed.values.rates.remove(&node);
            let dropped = followed.copies.remove(&node).unwrap_or_default();
            statements.retain(|statement| !dropped.contains(statement));
        }
        Some((statements, followed.values))
    }

    /// `statements`, with `values` told of every site of the body it does not know yet, of the signals of instances they read as results and of
    /// the operands of `delay`s that run code, which locals of `statements` hold.
    fn learn_sites(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>, values: &mut SignalValues) -> Vec<LoweredStmt> {
        let sites = &self.state.digital.structure;
        values.states.extend(sites.history_sites.of(HistoryOperator::Derivative).iter().skip(values.states.len()).map(|site| site.input));
        let delays = sites.history_sites.of(HistoryOperator::Delay).iter().skip(values.delays.len());
        values.delays.extend(delays.filter_map(|site| Some(DelayedValue { input: site.input, time: site.argument(HistoryRole::Time)? })));
        let mut read = self.expressions_of_statements(&statements);
        read.extend(values.delays.iter().flat_map(|delayed| SiteUses::expressions_in(&self.state.builder, delayed.input)));
        values.results.extend(self.name_results(&read));
        if values.delays.is_empty() { statements } else { self.hold_delayed_code(scope, statements, values) }
    }

    /// What the walk over `statements` finds.
    fn signal_reads(&self, scope: &ElaboratorScope, statements: &[LoweredStmt]) -> SignalReads {
        let flows: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        SignalReads::of((&self.state.builder, &self.state.digital.structure), (&scope.analog.branches, &flows), statements)
    }

    /// One step towards a local for the value of every signal a derivative in `statements` reads, bound ahead of the reads: the values of the
    /// contributions `statements` hold, then a copy for one signal whose value they cannot name there. `None` when nothing is left,
    /// `Some(None)` after a diagnostic.
    fn follow_signals(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, followed: &mut FollowedSignals) -> Option<Option<()>> {
        let (ordered, late) = self.order_signal_reads(scope, std::mem::take(statements), &[&followed.values.held, &followed.values.rates]);
        *statements = ordered;
        if self.leave_to_copies(&late, followed).is_none() {
            return Some(None);
        }
        let reads = self.signal_reads(scope, statements);
        let mut signals = self.whole_potentials(&scope.analog.branches, &reads);
        signals.retain(|node, _| !followed.apart.contains(node));
        signals.extend(followed.signals.iter().filter(|(node, _)| followed.copies.contains_key(node)).map(|(node, copy)| (*node, copy.clone())));
        followed.signals = signals;
        let code = (&self.state.builder, &self.state.digital.structure);
        let met = reads.differentiated_through(code, &followed.signals);
        let new: Vec<u32> = met.iter().copied().filter(|node| followed.signals.contains_key(node) && !followed.copies.contains_key(node) && followed.judged.insert(*node)).collect();
        let explicit: Vec<u32> = new.iter().copied().filter(|node| !reads.depends_on_itself(code, &followed.signals, *node)).collect();
        if !new.is_empty() {
            self.hold_contributions(scope, statements, (&reads, &explicit), followed);
            return Some(Some(()));
        }
        let is_unnamed = |node: &u32| !followed.signals.contains_key(node) && !followed.constant.contains(node) && (followed.places.contains_key(node) || followed.apart.contains(node));
        let node = met.into_iter().find(is_unnamed)?;
        Some(self.add_copy(scope, statements, node, followed))
    }

    /// Adds to `statements` a copy of the code that computes the value of the signal `node`; the order of the reads moves it where it is read.
    /// `None` after a diagnostic.
    fn add_copy(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, node: u32, followed: &mut FollowedSignals) -> Option<()> {
        let Some((frame, signal)) = followed.places.get(&node).copied() else {
            self.internal_error("a derivative reads a signal whose contribution is not found in the source of its module");
            return None;
        };
        let Some(mut copy) = self.structure().copy_signal(scope, (frame, signal, node), (followed.calls, followed.in_block))? else {
            followed.constant.insert(node);
            return Some(());
        };
        if followed.in_block {
            copy.statements = self.hoist_sites(scope, copy.statements);
        }
        let added = self.learn_sites(scope, copy.statements, &mut followed.values);
        let value = Addend { operator: Operator::Direct, negated: false, value: copy.value };
        followed.signals.insert(node, NodeContribution { branch: 0, statement: copy.bound, at: usize::MAX, within: None, addends: vec![value], is_whole_potential: true });
        followed.values.held.insert(node, copy.local);
        statements.extend(&added);
        followed.copies.insert(node, added);
        // the copy may read signals of instances the code did not
        followed.places = self.contributed_nodes();
        Some(())
    }

    /// Makes a local hold the value contributed to each signal of `explicit`, at its contribution in `statements`. A signal the statement of
    /// its contribution reads itself has no place there that is known to come after: it is left to a copy.
    fn hold_contributions(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, (reads, explicit): (&SignalReads, &[u32]), followed: &mut FollowedSignals) {
        let mut ahead: BTreeMap<usize, Vec<LoweredStmt>> = BTreeMap::new();
        for node in explicit {
            let contribution = &followed.signals[node];
            let before = ahead.entry(contribution.at).or_default();
            let read_there = [&reads.probed, &reads.sampled].into_iter().filter_map(|nodes| nodes.get(&contribution.at)).any(|nodes| nodes.contains(node));
            let held = match contribution.within {
                None => {
                    let (held, contribute) = self.hold_contribution(scope, before, contribution);
                    statements[contribution.at] = contribute;
                    held
                }
                Some(_) if read_there => HeldTerms::default(),
                Some(block) => self.hold_nested_contribution(scope, before, contribution, block),
            };
            if held == HeldTerms::default() {
                followed.apart.insert(*node);
                continue;
            }
            followed.values.held.extend(held.value.map(|local| (*node, local)));
            followed.values.rates.extend(held.rate.map(|local| (*node, local)));
        }
        let bound = std::mem::take(statements).into_iter().enumerate();
        *statements = bound.flat_map(|(at, statement)| ahead.remove(&at).unwrap_or_default().into_iter().chain([statement])).collect();
    }

    /// Leaves to copies the signals held by the locals `late`, whose values the code computes after a statement that reads them: for a copy that
    /// comes late, the signals of the code it reads. One that reads none waits for a flow that statement contributes to: `E0353`.
    fn leave_to_copies(&mut self, late: &BTreeSet<u32>, followed: &mut FollowedSignals) -> Option<()> {
        let tables = followed.values.held.iter().chain(&followed.values.rates);
        let nodes: BTreeSet<u32> = tables.filter(|(_, local)| late.contains(local)).map(|(node, _)| *node).collect();
        for node in nodes {
            let left = self.held_by_the_code(node, followed);
            if left.is_empty() {
                let call = followed.calls.first()?;
                let message = "a `ddx` reads a signal whose value is made from the flow of a branch the statement of the `ddx` contributes to: the flow waits for the statement and the statement for the flow (§11 rule 1)".to_string();
                self.report(call.file, Diagnostic::new("E0353", message, call.span, "a cycle with no unknown in it"));
                return None;
            }
            for node in left {
                followed.values.held.remove(&node);
                followed.values.rates.remove(&node);
                followed.apart.insert(node);
            }
        }
        Some(())
    }

    /// The signals whose values the code itself holds that the value of `node` waits for: `node`, or where a copy computes it, those the copy reads,
    /// through other copies too. One left to a copy already is among them.
    fn held_by_the_code(&self, node: u32, followed: &FollowedSignals) -> BTreeSet<u32> {
        let (mut found, mut met, mut open) = (BTreeSet::new(), BTreeSet::from([node]), vec![node]);
        while let Some(node) = open.pop() {
            let Some(copy) = followed.copies.get(&node) else {
                let is_held = followed.values.held.contains_key(&node) || followed.values.rates.contains_key(&node);
                if is_held || (followed.apart.contains(&node) && !followed.constant.contains(&node)) {
                    found.insert(node);
                }
                continue;
            };
            for at in self.expressions_of_statements(copy) {
                if let Some(Expression::Probe { plus, minus }) = self.state.builder.expression_kind(at) {
                    open.extend(SignalReads::nodes_of([*plus, *minus]).filter(|node| met.insert(*node)));
                }
            }
        }
        found
    }

    /// `statements` where the operand of each `delay` they read that runs code of its own, as one that reads the result of a call does, is held by
    /// a local ahead of the first read: the pass walks no statement of the table of a site (`SignalValues::delays`).
    fn hold_delayed_code(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>, values: &mut SignalValues) -> Vec<LoweredStmt> {
        let mut held = BTreeSet::new();
        let mut found = Vec::with_capacity(statements.len());
        for statement in statements {
            for at in self.expressions_of_statements(&[statement]) {
                let Some(Expression::History(HistorySiteId { operator: HistoryOperator::Delay, index: site })) = self.state.builder.expression_kind(at).cloned() else { continue };
                let Some(delayed) = values.delays.get(site as usize).copied().filter(|delayed| self.runs_code(delayed.input)) else { continue };
                if held.insert(site) {
                    let again = self.read_again(delayed.input);
                    let local = self.digital().store_local(scope, &mut found, "delayed".to_string(), again);
                    let origin = self.state.values.expression_origins[delayed.input.index()].clone();
                    values.delays[site as usize].input = self.emit(Expression::Local(local), ValueType::F64, origin);
                }
            }
            found.push(statement);
        }
        found
    }

    /// Whether `value` calls a function or runs a statement.
    fn runs_code(&self, value: LoweredExpr) -> bool {
        let mut kinds = SiteUses::expressions_in(&self.state.builder, value).into_iter().filter_map(|at| self.state.builder.expression_kind(at));
        kinds.any(|kind| matches!(kind, Expression::Call { .. } | Expression::CallValue { .. }) || !kind.statements().is_empty())
    }

    /// The nodes of the signals the body declares whose potential one contribution of the module that declares them gives, each with that
    /// contribution. What another instance drives is the result of an instance, constant to a derivative (§14.2.3).
    fn whole_potentials(&self, branches: &BranchTable, reads: &SignalReads) -> BTreeMap<u32, NodeContribution> {
        let mut found = BTreeMap::new();
        for (node, contributions) in &reads.contributions {
            let [contribution] = &contributions[..] else { continue };
            let declares = branches.owner(contribution.branch).is_some_and(|frame| self.declares_signal(frame, *node));
            if contribution.is_whole_potential && (self.published_part(*node).is_some() || (declares && self.is_signal_flow_node(*node))) {
                found.insert(*node, contribution.clone());
            }
        }
        found
    }

    /// Whether the potential of the node `node` may be a value the code of a module contributes: a signal, or a part of a published `let`.
    fn holds_a_value(&self, node: u32) -> bool {
        self.is_signal_flow_node(node) || self.published_part(node).is_some()
    }

    /// Whether the node `node` is a `signal` of the module of the frame `frame`, or an element or a field of one.
    pub(super) fn declares_signal(&self, frame: usize, node: u32) -> bool {
        let Some(frame) = self.state.structure.frames.get(frame) else { return false };
        let is_signal = |declaration| matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Signal(_));
        let single = frame.nodes.iter().any(|(declaration, terminal)| {
            let count = frame.node_shapes.get(declaration).map_or(1, |shape| shape.count());
            matches!(terminal, Terminal::Node(first) if (u64::from(*first)..u64::from(*first) + count).contains(&u64::from(node))) && is_signal(*declaration)
        });
        single || frame.node_elements.iter().any(|(declaration, elements)| elements.contains(&Terminal::Node(node)) && is_signal(*declaration))
    }

    /// Binds in `before` the terms of `contribution` and their sums: the locals that hold the sums, and the contribution that reads the
    /// terms.
    fn hold_contribution(&mut self, scope: &mut ElaboratorScope, before: &mut Vec<LoweredStmt>, contribution: &NodeContribution) -> (HeldTerms, LoweredStmt) {
        let (sums, contribute) = self.hold_terms(scope, before, contribution);
        let [value, rate] = sums.map(|sum| {
            sum.map(|sum| match self.state.builder.expression_kind(sum) {
                Some(Expression::Local(term)) => *term,
                _ => self.digital().store_local(scope, before, "signal".to_string(), sum),
            })
        });
        (HeldTerms { value, rate }, contribute)
    }

    /// Binds in `before` the terms of `contribution`: the sum of the direct ones and that of the values the `ddt` ones differentiate, and
    /// the contribution that reads the terms.
    fn hold_terms(&mut self, scope: &mut ElaboratorScope, before: &mut Vec<LoweredStmt>, contribution: &NodeContribution) -> ([Option<LoweredExpr>; 2], LoweredStmt) {
        let mut addends = contribution.addends.clone();
        let sums = [Operator::Direct, Operator::Ddt].map(|operator| self.hold_terms_of(scope, before, &mut addends, operator));
        (sums, self.statement(Statement::Contribute { branch: contribution.branch, quantity: QuantityRole::Potential, addends }))
    }

    /// Binds in `before` the terms of `addends` with the operator `operator`, which then read their locals: their sum, `None` for no term.
    fn hold_terms_of(&mut self, scope: &mut ElaboratorScope, before: &mut Vec<LoweredStmt>, addends: &mut [Addend], operator: Operator) -> Option<LoweredExpr> {
        let mut sum = None;
        for addend in addends.iter_mut().filter(|addend| addend.operator == operator) {
            let origin = self.state.values.expression_origins[addend.value.index()].clone();
            let local = self.digital().store_local(scope, before, "signal".to_string(), addend.value);
            let read = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
            // a report finds where a `ddt` was written by the value of its addend
            if let Some(written) = self.state.digital.structure.whole_derivatives.iter_mut().rev().find(|written| operator == Operator::Ddt && written.value == addend.value) {
                written.value = read;
            }
            addend.value = read;
            let term = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
            let next = match (sum, addend.negated) {
                (None, false) => term,
                (None, true) => self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: term }, ValueType::F64, origin),
                (Some(left), negated) => {
                    let operator = if negated { BinaryOp::Sub } else { BinaryOp::Add };
                    self.emit(Expression::Binary { operator, left, right: term }, ValueType::F64, origin)
                }
            };
            sum = Some(next);
        }
        sum
    }

    /// The locals that hold the sums of the terms of `contribution`, one of the statements of `block`: 0 from `before` on, given their
    /// values where the contribution runs. None when `block` is no block of statements.
    fn hold_nested_contribution(&mut self, scope: &mut ElaboratorScope, before: &mut Vec<LoweredStmt>, contribution: &NodeContribution, block: LoweredExpr) -> HeldTerms {
        let Some(Expression::Block { mut statements, value }) = self.state.builder.expression_kind(block).cloned() else { return HeldTerms::default() };
        let Some(at) = statements.iter().position(|statement| *statement == contribution.statement) else { return HeldTerms::default() };
        let mut terms = Vec::new();
        let (sums, contribute) = self.hold_terms(scope, &mut terms, contribution);
        let origin = self.state.values.expression_origins[block.index()].clone();
        let [held, rate] = sums.map(|sum| sum.map(|sum| self.hold_from(scope, before, &mut terms, (sum, origin.clone()))));
        terms.push(contribute);
        statements.splice(at..=at, terms);
        self.state.builder.replace_expression(block, Expression::Block { statements, value });
        HeldTerms { value: held, rate }
    }

    /// A local that is 0 from `before` on and is given the value `sum` at the end of `terms`.
    fn hold_from(&mut self, scope: &mut ElaboratorScope, before: &mut Vec<LoweredStmt>, terms: &mut Vec<LoweredStmt>, (sum, origin): (LoweredExpr, piperine_ir::IrOrigin)) -> u32 {
        let held = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: "signal".to_string(), value_type: ValueType::F64, mutable: true });
        let zero = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin);
        before.push(self.statement(Statement::Let { local: held, initial_value: zero }));
        terms.push(self.statement(Statement::Assign { place: Place { local: held, path: Vec::new() }, operator: None, value: sum }));
        held
    }

    /// `statements` with the value of each signal of the tables `held` computed ahead of the first statement that reads the signal, where the value
    /// does not depend on that statement, and the locals of `held` where it does.
    fn order_signal_reads(&mut self, scope: &ElaboratorScope, statements: Vec<LoweredStmt>, held: &[&BTreeMap<u32, u32>]) -> (Vec<LoweredStmt>, BTreeSet<u32>) {
        if held.iter().all(|table| table.is_empty()) {
            return (statements, BTreeSet::new());
        }
        let flows: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        let SignalReads { probed, sampled, .. } = self.signal_reads(scope, &statements);
        let locals: BTreeSet<u32> = held.iter().flat_map(|table| table.values().copied()).collect();
        let mut ordered: Vec<OrderedStatement> = statements.into_iter().enumerate().map(|(at, statement)| {
            let signals = [&probed, &sampled].into_iter().filter_map(|nodes| nodes.get(&at)).flatten().flat_map(|node| held.iter().filter_map(|table| table.get(node).copied())).collect();
            OrderedStatement { statement, facts: FactsWalk::of(&self.state, &flows, statement), signals }
        }).collect();
        let mut settled = BTreeSet::new();
        // a move puts the reads of the value moved ahead of other values: each pass of the loop settles one more
        for _ in 0..locals.len() * locals.len() {
            let early = locals.iter().filter(|local| !settled.contains(*local)).find_map(|local| {
                let last = ordered.iter().rposition(|statement| statement.facts.writes.contains(local))?;
                let first = ordered.iter().position(|statement| statement.signals.contains(local))?;
                (first < last).then_some((*local, first, last))
            });
            let Some((local, first, last)) = early else { break };
            if !OrderedStatement::move_ahead(&mut ordered, first, last) {
                // what it is made from comes after: the caller computes the value again
                settled.insert(local);
            }
        }
        (ordered.into_iter().map(|statement| statement.statement).collect(), settled)
    }

    /// The contribution `target +> value` in a copy of the part of a block that computes the value of one signal: the local of the copy
    /// takes the value, and nothing is contributed. A contribution to anything else is none of the copy's. `false` after a diagnostic.
    pub(super) fn assign_signal_copy(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, target: BodyExpressionId, value: BodyExpressionId) -> bool {
        let Some((role, plus, minus)) = self.contribution_target(scope, target) else { return false };
        // the code of a `let` a parent reads computes the `let` alone, whatever a block inside it contributes
        let Some(copy) = &mut scope.analog.copy else { return true };
        let node = Terminal::Node(copy.node);
        if role != QuantityRole::Potential || (plus != node && minus != node) {
            return true;
        }
        copy.contributions += 1;
        copy.is_whole_potential &= plus == node && minus == Terminal::Ground;
        let local = copy.local;
        let Some(value) = self.values().lower_expression(scope, value) else { return false };
        out.push(self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value }));
        true
    }
}

/// The signals a pass over some code is told the values of, as they are found.
struct FollowedSignals<'c> {
    /// The `ddx` calls of the code.
    calls: &'c [UndifferentiatedCall],
    /// Whether the code is that of the body's `analog` blocks.
    in_block: bool,
    /// What the pass is told.
    values: SignalValues,
    /// The one contribution that gives each signal its value: of the code, or of a copy.
    signals: BTreeMap<u32, NodeContribution>,
    /// The nodes of the signals the code names, or may name through a copy.
    places: BTreeMap<u32, (usize, DeclarationId)>,
    /// The signals that are unknowns of their own.
    constant: BTreeSet<u32>,
    /// The signals of the code whose contribution stands where no local bound ahead of a read can hold its value.
    apart: BTreeSet<u32>,
    /// The signals of the code met so far: each is held once, or depends on itself.
    judged: BTreeSet<u32>,
    /// The statements of each copy.
    copies: BTreeMap<u32, Vec<LoweredStmt>>,
}
