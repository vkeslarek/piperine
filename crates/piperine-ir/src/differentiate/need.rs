//! What the tangent pass needs (§14.2.3, "The unit"): the statements whose local a `ddx` reads the tangent of.
//!
//! [`Demands`] walks the code of a block backward, from what is read to what bound it, and keeps for each local the *order*
//! of tangent read after the point it stands at: a `ddx` reads one order more of its value than is read of the `ddx`. A local
//! bound once is read only after its `let`, so its demand is one number for the whole block. A *held* local (assigned, or
//! bound again) is demanded per point: an assignment of the whole local ends the demand on what it held before, so a `ddx` of
//! `y` read into the next `y` asks one order more per copy of the loop body and no more than that. A loop is walked until what is
//! demanded where it begins no longer grows; a demand that passes the number of `ddx` in the code comes from a `ddx` that reads
//! its own result through what the loop carries, which no order holds (§14.2.3, the loop rule).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{Expression, IrOrigin, Local, Statement, ValueType};

use super::shape::TangentShape;
use super::widening::PairLocal;
use super::{SignalValues, Variable};

/// The order of tangent asked of a value.
#[derive(Debug, Clone)]
enum Asked {
    /// Of the whole value.
    Whole(u32),
    /// Of each part of a pair, one by one (`widening`).
    Parts(Rc<[u32]>),
}

impl Asked {
    /// The highest order asked.
    fn highest(&self) -> u32 {
        match self {
            Asked::Whole(order) => *order,
            Asked::Parts(orders) => orders.iter().copied().max().unwrap_or(0),
        }
    }

    /// The order asked of the part `part`.
    fn of_part(&self, part: usize) -> u32 {
        match self {
            Asked::Whole(order) => *order,
            Asked::Parts(orders) => orders.get(part).copied().unwrap_or(0),
        }
    }
}

impl Default for Asked {
    /// Nothing.
    fn default() -> Self {
        Asked::Whole(0)
    }
}

/// The order of tangent demanded of each held local at one point of the code; a local not listed is not demanded.
type HeldDemand = BTreeMap<u32, u32>;

/// What one walk found: the work of a round against one variable, and what the `ddx` of the code ask in all.
#[derive(Debug, Default)]
pub(crate) struct TangentNeed {
    /// The `let`s and assignments whose local's tangent is read after them.
    pub(crate) statements: BTreeSet<StatementId>,
    /// The `let`s of an assigned local whose first value no `ddx` reads and a later one does: its tangent local is declared
    /// where it is.
    pub(crate) declared: BTreeSet<StatementId>,
    /// The `let`s of the pairs of an earlier round, each with the parts whose tangent is read (`widening`).
    pub(crate) parts: BTreeMap<StatementId, Vec<u32>>,
    /// The expressions that hold a `ddx` counted here, or one of `statements`.
    pub(crate) work: BTreeSet<ExpressionId>,
    /// The dispatches whose value's tangent an arm reads through what its leaf captured.
    pub(crate) captures: BTreeSet<ExpressionId>,
    /// The variable and the place of the first `ddx` of the code.
    pub(crate) first: Option<(Variable, IrOrigin)>,
    /// The variables the `ddx` of the code name, in the order the walk met them.
    pub(crate) variables: Vec<Variable>,
    /// The highest order of tangent a `ddx` reads.
    pub(crate) highest: u32,
    /// A `ddx` that stands in a closure.
    pub(crate) in_a_closure: Option<IrOrigin>,
    /// A `ddx` whose order grows with the iterations of a loop.
    pub(crate) unbounded: Option<IrOrigin>,
}

/// The loop around the point the walk stands at.
struct LoopDemand {
    /// What is demanded after the loop: where a `break` goes.
    after: HeldDemand,
    /// What is demanded where an iteration begins, as far as it is known: where a `continue` goes.
    head: HeldDemand,
    /// The order asked of the loop's value.
    asked: Asked,
}

/// The backward walk.
pub(crate) struct Demands<'b> {
    /// The builder that holds the code.
    builder: &'b IrBuilder,
    /// The locals of the code.
    locals: &'b [Local],
    /// The locals bound or written more than once.
    held: &'b BTreeSet<u32>,
    /// The locals that hold a value and its tangents, whose parts are asked one by one.
    pairs: &'b BTreeMap<u32, PairLocal>,
    /// The explicit signals the code reads the unknown of.
    signals: &'b SignalValues,
    /// The order asked of each part of a pair.
    parts: BTreeMap<(u32, u32), u32>,
    /// The variable whose `ddx` are counted; every `ddx` when `None`.
    counted: Option<Variable>,
    /// How many `ddx` the code holds: no order of a code that ends passes it.
    limit: u32,
    /// The order demanded of each local bound once.
    once: BTreeMap<u32, u32>,
    /// The order demanded of each held local where the walk stands.
    flow: HeldDemand,
    /// The held locals demanded anywhere after the point the walk stands at.
    ever: BTreeSet<u32>,
    /// The loops around the point, innermost last.
    loops: Vec<LoopDemand>,
    /// What is demanded after each closure and each arm of a dispatch around the point, and the order demanded of the value a
    /// `return` gives it, innermost last.
    returns: Vec<(HeldDemand, Asked)>,
    /// The order demanded of each closure the point stands in, innermost last. A call of a closure is written out with a tangent
    /// statement beside every statement of its body, one no value reads included, so each of them is demanded to this order.
    closures: Vec<u32>,
    /// Whether a demand not kept per point grew since it was last cleared.
    grew: bool,
    /// What was found.
    need: TangentNeed,
}

impl<'b> Demands<'b> {
    /// What the `ddx` against `counted` (every `ddx` for `None`) read in `statements` and in `last`, the value read after them.
    pub(crate) fn of(builder: &'b IrBuilder, (locals, signals): (&'b [Local], &'b SignalValues), (held, pairs): (&'b BTreeSet<u32>, &'b BTreeMap<u32, PairLocal>), statements: &[StatementId], last: Option<ExpressionId>, counted: Option<Variable>) -> TangentNeed {
        let limit = Self::derivatives_in(builder, statements, last);
        let mut walk = Demands { builder, locals, held, pairs, signals, parts: BTreeMap::new(), counted, limit, once: BTreeMap::new(), flow: BTreeMap::new(), ever: BTreeSet::new(), loops: Vec::new(), returns: Vec::new(), closures: Vec::new(), grew: false, need: TangentNeed::default() };
        if limit > 0 {
            if let Some(last) = last {
                walk.expression(last, 0);
            }
            walk.statements(statements);
        }
        walk.need
    }

    /// How many `ddx` the code holds.
    fn derivatives_in(builder: &IrBuilder, statements: &[StatementId], last: Option<ExpressionId>) -> u32 {
        let mut count = 0;
        let mut statements = statements.to_vec();
        let mut open: Vec<ExpressionId> = last.into_iter().collect();
        let mut met = BTreeSet::new();
        loop {
            for statement in std::mem::take(&mut statements) {
                open.extend(builder.statement_kind(statement).map(Statement::operands).unwrap_or_default());
            }
            let Some(expression) = open.pop() else { return count };
            if !met.insert(expression) {
                continue;
            }
            let Some(kind) = builder.expression_kind(expression) else { continue };
            if matches!(kind, Expression::Ddx { .. }) {
                count += 1;
            }
            open.extend(kind.operands());
            statements.extend(kind.statements().iter().copied());
        }
    }

    /// Joins `other` into `demand`, each local with the higher order; whether one rose.
    fn join(demand: &mut HeldDemand, other: &HeldDemand) -> bool {
        let mut rose = false;
        for (local, order) in other {
            let held = demand.entry(*local).or_insert(0);
            if *order > *held {
                *held = *order;
                rose = true;
            }
        }
        rose
    }

    /// Demands the tangent of `order` of `local`, read here.
    fn demand(&mut self, local: u32, order: u32) {
        if order == 0 {
            return;
        }
        let held = self.held.contains(&local);
        if held && self.ever.insert(local) {
            self.grew = true;
        }
        let known = if held { self.flow.entry(local).or_insert(0) } else { self.once.entry(local).or_insert(0) };
        if order > *known {
            *known = order;
            self.grew |= !held;
        }
    }

    /// Demands the tangent of `order` of the part `part` of the pair `local`, read here.
    fn demand_part(&mut self, local: u32, part: u32, order: u32) {
        if order > self.parts.get(&(local, part)).copied().unwrap_or(0) {
            self.parts.insert((local, part), order);
            self.grew = true;
        }
    }

    /// Whether `local` holds a pair whose parts are asked one by one: a pair bound again by every call of a closure is a local
    /// like any other.
    fn is_pair(&self, local: u32) -> bool {
        self.pairs.contains_key(&local) && !self.held.contains(&local)
    }

    /// The `let` `statement` of the pair `local`, asked part by part where its value can answer so; whether it holds work, and
    /// `None` for a pair asked whole.
    fn pair(&mut self, statement: StatementId, local: u32, value: ExpressionId) -> Option<bool> {
        let count = match self.locals.get(local as usize).map(|local| &local.value_type) {
            Some(ValueType::Tuple(parts)) => parts.len() as u32,
            _ => return None,
        };
        let whole = self.demanded(local);
        let orders: Rc<[u32]> = (0..count).map(|part| self.parts.get(&(local, part)).copied().unwrap_or(0).max(whole)).collect();
        let asked: Vec<u32> = (0..count).filter(|part| orders[*part as usize] > 0).collect();
        let called = self.pairs.get(&local).and_then(|pair| pair.called);
        let answers = whole == 0 && match called {
            Some(_) => asked.iter().all(|part| *part == 0) && matches!(self.builder.expression_kind(value), Some(Expression::Call { .. })),
            None => PairLocal::can_widen(self.builder, value),
        };
        if !answers {
            self.demand(local, Asked::Parts(orders).highest());
            return None;
        }
        if asked.is_empty() {
            return Some(self.expression(value, 0));
        }
        self.need.parts.insert(statement, asked);
        let given = called.and_then(|function| self.builder.function_data(function)).map(|data| data.params.len());
        match (given, self.builder.expression_kind(value)) {
            (Some(given), Some(Expression::Call { arguments, .. })) => {
                for (at, argument) in arguments.iter().enumerate().rev() {
                    self.expression(*argument, if at < given { orders[0] } else { 0 });
                }
            }
            _ => {
                self.asked(value, Asked::Parts(orders));
            }
        }
        Some(true)
    }

    /// The order demanded of `local` where the walk stands.
    fn demanded(&self, local: u32) -> u32 {
        let demand = if self.held.contains(&local) { &self.flow } else { &self.once };
        demand.get(&local).copied().unwrap_or(0)
    }

    /// The statements `statements`, last first; whether one holds work.
    fn statements(&mut self, statements: &[StatementId]) -> bool {
        let mut works = false;
        for statement in statements.iter().rev() {
            works |= self.statement(*statement);
        }
        works
    }

    /// The statement `statement`; whether it holds work.
    fn statement(&mut self, statement: StatementId) -> bool {
        let Some(data) = self.builder.statement_kind(statement) else { return false };
        if let Statement::Let { local, initial_value } = data
            && self.is_pair(*local)
            && let Some(works) = self.pair(statement, *local, *initial_value)
        {
            return works;
        }
        let (order, operands) = match data {
            Statement::Let { local, initial_value } => {
                let order = self.demanded(*local);
                self.flow.remove(local);
                if order == 0 && self.ever.contains(local) && self.locals.get(*local as usize).is_some_and(|local| local.mutable) {
                    self.need.declared.insert(statement);
                }
                (order, vec![*initial_value])
            }
            Statement::Assign { place, operator, .. } => {
                let order = self.demanded(place.local);
                // a part written, or a value made from what the local held, leaves the demand on what it held
                if place.path.is_empty() && operator.is_none() {
                    self.flow.remove(&place.local);
                }
                (order, data.operands())
            }
            _ => (0, data.operands()),
        };
        let held_before = order;
        let order = match data {
            Statement::Let { .. } | Statement::Assign { .. } => order.max(self.closures.last().copied().unwrap_or(0)),
            _ => order,
        };
        let needed = order > 0;
        if needed {
            self.need.statements.insert(statement);
        }
        let mut works = needed;
        for operand in operands.iter().rev() {
            works |= self.expression(*operand, order);
            // `place op= value` reads what the place held after its indexes run and before its value does, whatever the value
            // then assigns to the local
            if let Statement::Assign { place, operator: Some(_), value } = data
                && operand == value
            {
                self.demand(place.local, held_before);
            }
        }
        works
    }

    /// The expression `expression`, whose tangent is demanded to `order`; whether it holds work.
    fn expression(&mut self, expression: ExpressionId, order: u32) -> bool {
        self.asked(expression, Asked::Whole(order))
    }

    /// The expression `expression`, of whose tangent `asked` is demanded; whether it holds work.
    fn asked(&mut self, expression: ExpressionId, asked: Asked) -> bool {
        let Some(data) = self.builder.expression_data(expression) else { return false };
        let asked = if asked.highest() > 0 && self.carries(&data.value_type) { asked } else { Asked::default() };
        let order = asked.highest();
        let works = match &data.kind {
            Expression::Field { expression: base, index } if let Some(Expression::Local(local)) = self.builder.expression_kind(*base) && self.is_pair(*local) => {
                self.demand_part(*local, *index, order);
                false
            }
            Expression::Tuple(parts) => {
                let mut works = false;
                for (at, part) in parts.iter().enumerate().rev() {
                    works |= self.expression(*part, asked.of_part(at));
                }
                works
            }
            Expression::Local(local) => {
                self.demand(*local, order);
                false
            }
            // the potential of an explicit signal moves as the value contributed to it
            Expression::Probe { plus, minus } if !self.counted.is_some_and(|variable| self.signals.reverses(variable, *plus, *minus).is_some()) => {
                for local in self.signals.locals_of([*plus, *minus]) {
                    self.demand(local, order);
                }
                false
            }
            Expression::Ddx { value, variable } => self.derivative(*value, *variable, order, &data.origin),
            Expression::Derivative(_) | Expression::Delay(_) if order > 0 && let Some(read) = self.signals.moves_with(&data.kind) => {
                self.expression(read, order);
                false
            }
            Expression::Block { statements, value } => {
                let value = value.is_some_and(|value| self.asked(value, asked));
                self.statements(statements) | value
            }
            Expression::If { condition, then, otherwise } => {
                let arms = self.arms(&[*then, *otherwise], &asked);
                self.expression(*condition, 0) | arms
            }
            Expression::Dispatch { value, arms } => {
                let bodies: Vec<ExpressionId> = arms.iter().map(|arm| arm.body).collect();
                self.returns.push((self.flow.clone(), asked.clone()));
                let works = self.arms(&bodies, &asked);
                self.returns.pop();
                // an arm reads what its leaf captured, a field of the value, by a local it binds
                let captured = arms.iter().flat_map(|arm| arm.environment.iter()).map(|local| self.demanded(*local)).max().unwrap_or(0);
                if captured > 0 {
                    self.need.captures.insert(expression);
                }
                self.expression(*value, order.max(captured)) | works
            }
            // the right side may not run
            Expression::Binary { operator: crate::model::BinaryOp::And | crate::model::BinaryOp::Or, left, right } => {
                let after = self.flow.clone();
                let works = self.expression(*right, 0);
                Self::join(&mut self.flow, &after);
                self.expression(*left, 0) | works
            }
            Expression::Loop { body } => self.looped(None, body, false, asked),
            Expression::While { condition, body } => self.looped(Some(*condition), body, true, Asked::default()),
            Expression::ForRange { low, high, body, .. } => {
                let works = self.looped(None, body, true, Asked::default());
                self.expression(*high, 0) | self.expression(*low, 0) | works
            }
            Expression::Break(value) => {
                let (after, asked) = self.loops.last().map(|around| (around.after.clone(), around.asked.clone())).unwrap_or_default();
                self.flow = after;
                let leaves_with_both = asked.highest() > 0;
                // an exit with a value whose tangent is read leaves with both
                value.is_some_and(|value| self.asked(value, asked)) || leaves_with_both
            }
            Expression::Continue => {
                self.flow = self.loops.last().map(|around| around.head.clone()).unwrap_or_default();
                false
            }
            Expression::Return(value) => {
                let (after, asked) = self.returns.last().cloned().unwrap_or_default();
                self.flow = after;
                let leaves_with_both = asked.highest() > 0;
                value.is_some_and(|value| self.asked(value, asked)) || leaves_with_both
            }
            Expression::Closure { body, .. } => self.closure(*body, order),
            // the limiter and the seed are no part of the value a `ddx` reads (§18 rule 3)
            Expression::Limit { unlimited, limiter, seed, .. } => {
                let seed = seed.is_some_and(|seed| self.expression(seed, 0));
                self.expression(*limiter, 0) | seed | self.expression(*unlimited, order)
            }
            kind => {
                let mut works = false;
                for operand in kind.operands().iter().rev() {
                    works |= self.expression(*operand, order);
                }
                works
            }
        };
        if works {
            self.need.work.insert(expression);
        }
        works
    }

    /// The `ddx` of `value` against `variable`, itself demanded to `order`.
    fn derivative(&mut self, value: ExpressionId, variable: Variable, order: u32, origin: &IrOrigin) -> bool {
        self.need.first = Some((variable, origin.clone()));
        if !self.need.variables.contains(&variable) {
            self.need.variables.push(variable);
        }
        if !self.closures.is_empty() {
            self.need.in_a_closure = Some(origin.clone());
        }
        let counted = self.counted.is_none_or(|counted| counted == variable);
        let mut read = if counted { order + 1 } else { order };
        if read > self.limit {
            self.need.unbounded = Some(origin.clone());
            read = self.limit;
        }
        self.need.highest = self.need.highest.max(read);
        self.expression(value, read) | counted
    }

    /// The values `arms`, one of which runs, `asked` of each.
    fn arms(&mut self, arms: &[ExpressionId], asked: &Asked) -> bool {
        let after = std::mem::take(&mut self.flow);
        let mut before = HeldDemand::new();
        let mut works = false;
        for arm in arms {
            self.flow = after.clone();
            works |= self.asked(*arm, asked.clone());
            Self::join(&mut before, &self.flow);
        }
        self.flow = if arms.is_empty() { after } else { before };
        works
    }

    /// A loop over `body`, `asked` of its value; it `ends` by itself where its `condition`, or its range, says so.
    fn looped(&mut self, condition: Option<ExpressionId>, body: &[StatementId], ends: bool, asked: Asked) -> bool {
        let after = std::mem::take(&mut self.flow);
        let mut head = if ends { after.clone() } else { HeldDemand::new() };
        let outer = std::mem::replace(&mut self.grew, false);
        let mut any = false;
        let works = loop {
            self.grew = false;
            self.flow = head.clone();
            self.loops.push(LoopDemand { after: after.clone(), head: head.clone(), asked: asked.clone() });
            let mut works = self.statements(body);
            self.loops.pop();
            if ends {
                Self::join(&mut self.flow, &after);
            }
            if let Some(condition) = condition {
                works |= self.expression(condition, 0);
            }
            let rose = Self::join(&mut head, &self.flow);
            any |= self.grew;
            if !(rose || self.grew) {
                break works;
            }
        };
        self.flow = head;
        self.grew = outer | any;
        works
    }

    /// The closure over `body`, a function value demanded to `order`: what it captures is read where it is made, and its body,
    /// written where it is called, reads the tangents of it.
    fn closure(&mut self, body: ExpressionId, order: u32) -> bool {
        let after = self.flow.clone();
        let loops = std::mem::take(&mut self.loops);
        self.returns.push((after.clone(), Asked::Whole(order)));
        self.closures.push(order);
        let works = self.expression(body, order);
        self.closures.pop();
        self.returns.pop();
        self.loops = loops;
        Self::join(&mut self.flow, &after);
        works
    }

    /// Whether a value of `value_type` has a tangent.
    fn carries(&self, value_type: &ValueType) -> bool {
        TangentShape::carries(self.builder, value_type)
    }
}
