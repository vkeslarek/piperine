//! The value of an explicit signal that keeps its unknown, for the derivatives that read the signal (§6 rule 19, §14.2.3).
//!
//! The potential of an explicit signal is the expression of its one contribution, and an unknown the solver holds for it changes no
//! meaning (Appendix C.1.2, note 7). A read of such a signal is a probe of its node. Before the pass over a body
//! (`partial.rs`), the value contributed to each signal a `ddx` of the body reads is held by a local, which the contribution reads in
//! turn, and the pass takes the tangent of that local where a derivative meets the probe. The statements that compute the value
//! run ahead of the statements that read the signal, which gives what the source order gives: a contribution has no order (§11 rule 1).
//!
//! A parent's read of a child's `analog` `let` computes the value in the reader's block, where the child contributes nothing: there the
//! signal is read as the local that holds its value ([`AnalogLowering::hold_signal_value`], `reach/analog_reads.rs`).
//!
//! A signal whose contribution depends on its own potential within the solve is an unknown of its own, constant to any other
//! derivative. A value that cannot be named where a derivative reads it is refused, never taken as 0.
//!
//! The pass is told what each `ddt` and `delay` of the body reads too: a `delay` by zero moves as its operand, and a `ddt`, a site or a
//! term of a signal, of a value that moves with the probe is refused (§14.2.3).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Addend, BinaryOp, DelayedValue, Expression, ExpressionId as LoweredExpr, IrBuilder, Local, Operator, Place, QuantityRole, SignalValues, Statement, StatementId as LoweredStmt, Terminal, UnaryOp, ValueType};

use super::AnalogLowering;
use super::branches::BranchTable;
use super::flow_order::{FactsWalk, StatementFacts};
use super::site_uses::SiteUses;
use crate::elaboration::digital::carriers::Structure;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, DeclarationKind};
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
    /// The values the `ddx` calls differentiate.
    differentiated: Vec<LoweredExpr>,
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
                Expression::Ddx { value, .. } => self.reads.differentiated.push(*value),
                Expression::Probe { plus, minus } => self.reads.probed.entry(at).or_default().extend(SignalReads::nodes_of([*plus, *minus])),
                Expression::Derivative(_) | Expression::Delay(_) => {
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

    /// The nodes of `signals` a derivative of the code reads, through locals, through each other and through what a `ddt` or a `delay`
    /// reads.
    fn differentiated_through(&self, (builder, sites): (&IrBuilder, &Structure), signals: &BTreeMap<u32, NodeContribution>) -> BTreeSet<u32> {
        let (mut nodes, mut locals) = (BTreeSet::new(), BTreeSet::new());
        let mut open = self.differentiated.clone();
        while let Some(value) = open.pop() {
            for kind in SiteUses::expressions_in(builder, value).into_iter().filter_map(|at| builder.expression_kind(at)) {
                match kind {
                    Expression::Local(local) if locals.insert(*local) => open.extend(self.writes.get(local).into_iter().flatten().map(|(_, value)| *value)),
                    Expression::Probe { plus, minus } => {
                        for node in Self::nodes_of([*plus, *minus]) {
                            if let Some(signal) = signals.get(&node).filter(|_| !nodes.contains(&node)) {
                                nodes.insert(node);
                                open.extend(signal.addends.iter().map(|addend| addend.value));
                            }
                        }
                    }
                    Expression::Derivative(_) | Expression::Delay(_) => open.extend(FactsWalk::inputs_read_by(sites, kind)),
                    _ => {}
                }
            }
        }
        nodes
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
    /// `statements`, the code of a body, where the value of every explicit signal a `ddx` of it reads the unknown of is held by a
    /// local bound ahead of the reads, and the locals, by node.
    pub(super) fn bind_signal_values(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>) -> (Vec<LoweredStmt>, SignalValues) {
        let mut values = self.values_of_sites(scope.analog.out_of_reach.clone());
        let flows: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        let reads = SignalReads::of((&self.state.builder, &self.state.digital.structure), (&scope.analog.branches, &flows), &statements);
        let signals = self.whole_potentials(&scope.analog.branches, &reads);
        let differentiated = reads.differentiated_through((&self.state.builder, &self.state.digital.structure), &signals);
        let sites = &self.state.digital.structure;
        let explicit: Vec<u32> = differentiated.into_iter().filter(|node| !reads.depends_on_itself((&self.state.builder, sites), &signals, *node)).collect();
        if explicit.is_empty() {
            return (statements, values);
        }
        let mut ahead: BTreeMap<usize, Vec<LoweredStmt>> = BTreeMap::new();
        let mut statements = statements;
        for node in explicit {
            let contribution = &signals[&node];
            let before = ahead.entry(contribution.at).or_default();
            let held = match contribution.within {
                None => {
                    let (held, contribute) = self.hold_contribution(scope, before, contribution);
                    statements[contribution.at] = contribute;
                    held
                }
                // the statement that holds the contribution reads the signal itself: no place in it is known to come after
                Some(_) if reads.probed.get(&contribution.at).is_some_and(|probed| probed.contains(&node)) => HeldTerms::default(),
                Some(block) => self.hold_nested_contribution(scope, before, contribution, block),
            };
            if held == HeldTerms::default() {
                values.out_of_reach.insert(node);
                continue;
            }
            // an operator of the body has a node a reader of its `analog` `let`s may have noted (`reach/analog_reads.rs`)
            values.out_of_reach.remove(&node);
            values.held.extend(held.value.map(|local| (node, local)));
            values.rates.extend(held.rate.map(|local| (node, local)));
        }
        let bound = statements.into_iter().enumerate().flat_map(|(at, statement)| ahead.remove(&at).unwrap_or_default().into_iter().chain([statement])).collect();
        (self.order_signal_reads(scope, bound, &[&values.held, &values.rates]), values)
    }

    /// The nodes of the signals the body declares whose potential one contribution of the module that declares them gives, each with that
    /// contribution. What another instance drives is the result of an instance, constant to a derivative (§14.2.3).
    fn whole_potentials(&self, branches: &BranchTable, reads: &SignalReads) -> BTreeMap<u32, NodeContribution> {
        let mut found = BTreeMap::new();
        for (node, contributions) in &reads.contributions {
            let [contribution] = &contributions[..] else { continue };
            let declares = branches.owner(contribution.branch).is_some_and(|frame| self.declares_signal(frame, *node));
            if contribution.is_whole_potential && declares && self.is_signal_flow_node(*node) {
                found.insert(*node, contribution.clone());
            }
        }
        found
    }

    /// Whether the node `node` is a `signal` of the module of the frame `frame`, or an element or a field of one.
    fn declares_signal(&self, frame: usize, node: u32) -> bool {
        let Some(frame) = self.state.structure.frames.get(frame) else { return false };
        let is_signal = |declaration| matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Signal(_));
        let single = frame.nodes.iter().any(|(declaration, terminal)| {
            let count = frame.node_shapes.get(declaration).map_or(1, |shape| shape.count());
            matches!(terminal, Terminal::Node(first) if (u64::from(*first)..u64::from(*first) + count).contains(&u64::from(node))) && is_signal(*declaration)
        });
        single || frame.node_elements.iter().any(|(declaration, elements)| elements.contains(&Terminal::Node(node)) && is_signal(*declaration))
    }

    /// The values of the body the pass over it is told beside those of its signals: what each `ddt` and `delay` reads, and the signals
    /// `out_of_reach`.
    fn values_of_sites(&self, out_of_reach: BTreeSet<u32>) -> SignalValues {
        let sites = &self.state.digital.structure;
        let states = sites.derivatives.iter().map(|site| site.state).collect();
        let delays = sites.delays.iter().map(|site| DelayedValue { input: site.input, time: site.time }).collect();
        SignalValues { out_of_reach, states, delays, ..SignalValues::default() }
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
    /// does not depend on that statement.
    fn order_signal_reads(&mut self, scope: &ElaboratorScope, statements: Vec<LoweredStmt>, held: &[&BTreeMap<u32, u32>]) -> Vec<LoweredStmt> {
        let flows: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        let SignalReads { probed, sampled, .. } = SignalReads::of((&self.state.builder, &self.state.digital.structure), (&scope.analog.branches, &flows), &statements);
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
                // a derivative that reads it there is refused by the pass
                settled.insert(local);
            }
        }
        ordered.into_iter().map(|statement| statement.statement).collect()
    }

    /// `statements`, the part of a child's block a reader computes, where every read of a signal of `followed`, each with the local that
    /// holds its value, reads that local: one written before the contribution too, which has no order.
    pub(in crate::elaboration) fn read_followed_signals(&mut self, scope: &ElaboratorScope, statements: Vec<LoweredStmt>, followed: &BTreeMap<u32, u32>) -> Vec<LoweredStmt> {
        if followed.is_empty() {
            return statements;
        }
        let statements = self.order_signal_reads(scope, statements, &[followed]);
        let mut bound: BTreeMap<u32, u32> = BTreeMap::new();
        for statement in &statements {
            let Some(kind) = self.state.builder.statement_kind(*statement).cloned() else { continue };
            let reads: Vec<LoweredExpr> = kind.operands().into_iter().flat_map(|operand| SiteUses::expressions_in(&self.state.builder, operand)).collect();
            for at in reads {
                self.read_bound_signal(at, &bound);
            }
            if let Statement::Let { local, .. } = kind {
                bound.extend(followed.iter().filter(|(_, held)| **held == local).map(|(node, held)| (*node, *held)));
            }
        }
        statements
    }

    /// Makes the probe `at` of a signal of `bound` a read of the local that holds the value of the signal.
    fn read_bound_signal(&mut self, at: LoweredExpr, bound: &BTreeMap<u32, u32>) {
        let Some(Expression::Probe { plus, minus }) = self.state.builder.expression_kind(at).cloned() else { return };
        let held = |end: Terminal| match end {
            Terminal::Node(node) => bound.get(&node).map(|local| Expression::Local(*local)),
            _ => None,
        };
        let (above, below) = (held(plus), held(minus));
        let read = match (above, below, minus) {
            (None, None, _) => return,
            (Some(above), None, Terminal::Ground) => above,
            (above, below, _) => {
                let origin = self.state.values.expression_origins[at.index()].clone();
                let [left, right] = [(above, plus), (below, minus)].map(|(held, end)| {
                    let kind = held.unwrap_or(Expression::Probe { plus: end, minus: Terminal::Ground });
                    self.emit(kind, ValueType::F64, origin.clone())
                });
                Expression::Binary { operator: BinaryOp::Sub, left, right }
            }
        };
        self.state.builder.replace_expression(at, read);
    }

    /// The signals `expressions`, code that is no part of the `analog` code of the body, read the unknown of: where that code stands the
    /// value contributed to one has no name.
    pub(super) fn signals_out_of_reach(&mut self, scope: &ElaboratorScope, expressions: &[LoweredExpr]) -> SignalValues {
        let mut out_of_reach = scope.analog.out_of_reach.clone();
        let mut read: BTreeSet<u32> = BTreeSet::new();
        for at in expressions {
            if let Some(Expression::Probe { plus, minus }) = self.state.builder.expression_kind(*at) {
                read.extend(SignalReads::nodes_of([*plus, *minus]));
            }
        }
        read.retain(|node| self.is_signal_flow_node(*node));
        if !read.is_empty() {
            for frame in 0..self.state.structure.frames.len() {
                if !self.state.structure.frames[frame].is_reached() {
                    let module = self.state.structure.frames[frame].module;
                    let signals = self.contributed_signals(module);
                    out_of_reach.extend(self.nodes_of_contributed(frame, &signals).intersection(&read));
                }
            }
        }
        self.values_of_sites(out_of_reach)
    }

    /// The contribution `target +> value` of a child whose `analog` `let`s a reader computes: the local that holds the value, read in the
    /// place of the potential from here on, and no contribution. `false` after a diagnostic.
    pub(super) fn hold_signal_value(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, target: BodyExpressionId, value: BodyExpressionId) -> bool {
        let Some((_, Terminal::Node(node), Terminal::Ground)) = self.contribution_target(scope, target) else {
            self.internal_error("a reader follows a contribution that is no potential of one node");
            return false;
        };
        let Some(value) = self.values().lower_expression(scope, value) else { return false };
        let local = self.digital().store_local(scope, out, "signal".to_string(), value);
        scope.analog.followed.insert(node, local);
        true
    }
}
