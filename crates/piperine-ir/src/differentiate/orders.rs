//! The order of derivative each `ddx` of a block forms (§14.2.3), read before the tangent pass writes anything.
//!
//! The order of a `ddx` is one more than the highest order in what its argument was made from: `ddx(ddx(x))` and
//! `let g = ddx(x); ddx(g)` form the order 2, and `y = ddx(y) * v` unrolled forms the order `k` in its pass `k`. The size of the
//! tangents doubles with the order, so [`Orders::above`] finds the first `ddx`, in the order the code runs, that forms one above
//! the highest the language takes. The walk is forward, over what each local holds at the point, and stops at that `ddx`.

use std::collections::{BTreeMap, BTreeSet};

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{Expression, IrOrigin, Statement};

use super::SignalValues;
use super::shape::TangentShape;

/// What a value was made from: the highest order of a `ddx` in it, and the `ddx` of the source it reads the result of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Made {
    /// The highest order.
    order: u32,
    /// The `ddx` of the source, each by its number in [`Orders::sources`].
    from: BTreeSet<usize>,
}

impl Made {
    /// Adds what `other` was made from.
    fn join(&mut self, other: Made) {
        self.order = self.order.max(other.order);
        self.from.extend(other.from);
    }
}

/// What each local holds at one point; a local not listed was made from no `ddx`.
type Held = BTreeMap<u32, Made>;

/// The points and the values that leave a loop.
#[derive(Debug, Default)]
struct Exits {
    /// What the locals hold at a `break`.
    broken: Held,
    /// What they hold at a `continue`.
    continued: Held,
    /// The values the `break`s give.
    value: Made,
}

/// The first `ddx` of an order above the one asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OrderAbove {
    /// Where the `ddx` stands.
    pub(crate) origin: IrOrigin,
    /// Which copy of it this is, from 1 in the order they run, when it reads the result of another copy: the pass of its
    /// unrolled loop.
    pub(crate) pass: Option<u32>,
}

/// The forward walk.
pub(crate) struct Orders<'b> {
    /// The builder that holds the code.
    builder: &'b IrBuilder,
    /// The explicit signals the code reads the unknown of.
    signals: &'b SignalValues,
    /// The highest order taken.
    highest: u32,
    /// What the locals hold where the walk stands.
    held: Held,
    /// The loops around the point, innermost last.
    loops: Vec<Exits>,
    /// The values the `return`s of each dispatch around the point give, innermost last.
    returns: Vec<Made>,
    /// The `ddx` of the source met, by the place they stand at.
    sources: BTreeMap<(std::sync::Arc<str>, u32, u32), usize>,
    /// The copies met of each of them.
    copies: Vec<BTreeSet<ExpressionId>>,
    /// The `ddx` looked for.
    found: Option<OrderAbove>,
}

impl<'b> Orders<'b> {
    /// The first `ddx` of `statements`, then of `last`, that forms a derivative of an order above `highest`.
    pub(crate) fn above(builder: &'b IrBuilder, signals: &'b SignalValues, statements: &[StatementId], last: Option<ExpressionId>, highest: u32) -> Option<OrderAbove> {
        let mut walk = Orders { builder, signals, highest, held: Held::new(), loops: Vec::new(), returns: Vec::new(), sources: BTreeMap::new(), copies: Vec::new(), found: None };
        walk.statements(statements);
        if let Some(last) = last {
            walk.value(last);
        }
        walk.found
    }

    /// Joins `other` into `held`; whether something was added.
    fn join(held: &mut Held, other: &Held) -> bool {
        let mut grew = false;
        for (local, made) in other {
            let known = held.entry(*local).or_default();
            let before = known.clone();
            known.join(made.clone());
            grew |= *known != before;
        }
        grew
    }

    /// The statements `statements`, up to the `ddx` looked for.
    fn statements(&mut self, statements: &[StatementId]) {
        for statement in statements {
            if self.found.is_some() {
                return;
            }
            self.statement(*statement);
        }
    }

    /// The statement `statement`: what the local it writes was made from.
    fn statement(&mut self, statement: StatementId) {
        match self.builder.statement_kind(statement) {
            Some(Statement::Let { local, initial_value }) => {
                let made = self.value(*initial_value);
                self.held.insert(*local, made);
            }
            Some(assignment @ Statement::Assign { place, operator, value }) => {
                let mut made = Made::default();
                for operand in assignment.operands() {
                    // an operator reads what the place held after its indexes run and before its value does
                    if operand == *value && operator.is_some() {
                        made.join(self.held.get(&place.local).cloned().unwrap_or_default());
                    }
                    let of_operand = self.value(operand);
                    if operand == *value {
                        made.join(of_operand);
                    }
                }
                if place.path.is_empty() && operator.is_none() {
                    self.held.insert(place.local, made);
                } else {
                    self.held.entry(place.local).or_default().join(made);
                }
            }
            Some(other) => {
                for operand in other.operands() {
                    self.value(operand);
                }
            }
            None => {}
        }
    }

    /// What the value of `expression` was made from; nothing for one whose type has no tangent.
    fn value(&mut self, expression: ExpressionId) -> Made {
        if self.found.is_some() {
            return Made::default();
        }
        let Some(data) = self.builder.expression_data(expression) else { return Made::default() };
        let made = match &data.kind {
            Expression::Local(local) => self.held.get(local).cloned().unwrap_or_default(),
            // the potential of an explicit signal is the value contributed to it
            Expression::Probe { plus, minus } => {
                let mut made = Made::default();
                for local in self.signals.locals_of([*plus, *minus]) {
                    made.join(self.held.get(&local).cloned().unwrap_or_default());
                }
                made
            }
            Expression::Derivative(_) | Expression::Delay(_) => self.signals.moves_with(&data.kind).map(|read| self.value(read)).unwrap_or_default(),
            Expression::Ddx { value, .. } => {
                let made = self.value(*value);
                self.derivative(expression, made, &data.origin)
            }
            Expression::Block { statements, value } => {
                self.statements(statements);
                value.map(|value| self.value(value)).unwrap_or_default()
            }
            Expression::If { condition, then, otherwise } => {
                self.value(*condition);
                self.arms(&[*then, *otherwise])
            }
            Expression::Dispatch { value, arms } => {
                let captured = self.value(*value);
                for local in arms.iter().flat_map(|arm| arm.environment.iter()) {
                    self.held.insert(*local, captured.clone());
                }
                self.returns.push(Made::default());
                let mut made = self.arms(&arms.iter().map(|arm| arm.body).collect::<Vec<_>>());
                made.join(self.returns.pop().unwrap_or_default());
                made
            }
            Expression::Loop { body } => self.looped(None, body, false),
            Expression::While { condition, body } => self.looped(Some(*condition), body, true),
            Expression::ForRange { low, high, body, .. } => {
                self.value(*low);
                self.value(*high);
                self.looped(None, body, true)
            }
            Expression::Break(value) => {
                let value = value.map(|value| self.value(value)).unwrap_or_default();
                if let Some(around) = self.loops.last_mut() {
                    around.value.join(value);
                    Self::join(&mut around.broken, &self.held);
                }
                Made::default()
            }
            Expression::Continue => {
                if let Some(around) = self.loops.last_mut() {
                    Self::join(&mut around.continued, &self.held);
                }
                Made::default()
            }
            Expression::Return(value) => {
                let value = value.map(|value| self.value(value)).unwrap_or_default();
                if let Some(around) = self.returns.last_mut() {
                    around.join(value);
                }
                Made::default()
            }
            Expression::Closure { body, .. } => self.closure(*body),
            // the limiter and the seed are no part of the value a `ddx` reads (§18 rule 3)
            Expression::Limit { unlimited, limiter, seed, .. } => {
                let made = self.value(*unlimited);
                self.value(*limiter);
                seed.map(|seed| self.value(seed));
                made
            }
            kind => {
                let mut made = Made::default();
                for operand in kind.operands() {
                    made.join(self.value(operand));
                }
                made
            }
        };
        if TangentShape::carries(self.builder, &data.value_type) { made } else { Made::default() }
    }

    /// The result of the `ddx` `expression`, whose argument was `made`.
    fn derivative(&mut self, expression: ExpressionId, mut made: Made, origin: &IrOrigin) -> Made {
        if self.found.is_some() {
            return made;
        }
        let next = self.sources.len();
        let source = *self.sources.entry((origin.file.clone(), origin.line, origin.column)).or_insert(next);
        if source == self.copies.len() {
            self.copies.push(BTreeSet::new());
        }
        self.copies[source].insert(expression);
        made.order += 1;
        if made.order > self.highest {
            let pass = made.from.contains(&source).then_some(self.copies[source].len() as u32);
            self.found = Some(OrderAbove { origin: origin.clone(), pass });
        }
        made.from.insert(source);
        made
    }

    /// The values `arms`, one of which runs.
    fn arms(&mut self, arms: &[ExpressionId]) -> Made {
        let before = self.held.clone();
        let (mut after, mut made) = (Held::new(), Made::default());
        for arm in arms {
            self.held = before.clone();
            made.join(self.value(*arm));
            Self::join(&mut after, &self.held);
        }
        self.held = if arms.is_empty() { before } else { after };
        made
    }

    /// A loop over `body`, walked until what the locals hold where an iteration begins no longer grows; it `ends` by itself where
    /// its `condition`, or its range, says so.
    fn looped(&mut self, condition: Option<ExpressionId>, body: &[StatementId], ends: bool) -> Made {
        let mut head = self.held.clone();
        loop {
            self.held = head.clone();
            if let Some(condition) = condition {
                self.value(condition);
            }
            let ended = self.held.clone();
            self.loops.push(Exits::default());
            self.statements(body);
            let exits = self.loops.pop().unwrap_or_default();
            let grew = Self::join(&mut head, &self.held) | Self::join(&mut head, &exits.continued);
            if grew && self.found.is_none() {
                continue;
            }
            self.held = exits.broken;
            if ends {
                Self::join(&mut self.held, &ended);
            }
            return exits.value;
        }
    }

    /// The closure over `body`: what it captures, read where it is made.
    fn closure(&mut self, body: ExpressionId) -> Made {
        let (held, loops) = (self.held.clone(), std::mem::take(&mut self.loops));
        self.returns.push(Made::default());
        let mut made = self.value(body);
        made.join(self.returns.pop().unwrap_or_default());
        self.loops = loops;
        self.held = held;
        made
    }
}
