//! The derivative through an explicit signal that keeps its unknown (§6 rule 19, §14.2.3). The potential of such a signal is the
//! expression of its one contribution, whether or not the solver holds an unknown for it (Appendix C.1.2, note 7). A read of it is
//! an [`crate::model::Expression::Probe`] like any other, so the code given to the pass says which local holds the value
//! contributed: the tangent of the probe is the tangent of that local.
//!
//! What a site of the body gives is read the same way. A `delay` by zero is its operand; by more it is a value of the past, constant to
//! the derivative. A `ddt` of a value that moves with the variable has no derivative against the present value of the probe alone, so
//! a derivative through one is refused.

use std::collections::BTreeMap;

use crate::ids::ExpressionId;
use crate::model::{BinaryOp, Expression, HistoryOperator, HistorySiteId, IrOrigin, Statement, Terminal, ValueType};

use super::shape::Tangent;
use super::{Differentiation, NotDifferentiable, Variable};

/// What a `delay` of the body reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelayedValue {
    /// The value it delays.
    pub input: ExpressionId,
    /// By how much.
    pub time: ExpressionId,
}

/// The explicit signals the code given to the pass reads the unknown of, and the sites whose results it reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignalValues {
    /// The local that holds the value of each signal, by the number of its node: the code binds it before it reads the node.
    pub held: BTreeMap<u32, u32>,
    /// The local that holds the sum of the values whose time derivatives are terms of each signal, by the number of its node.
    pub rates: BTreeMap<u32, u32>,
    /// The node each number past the nodes of the body stands for: the code names by such a number the signal of another instance it
    /// reads itself, which is the result of that instance, constant to a derivative against anything else (§14.2.3).
    pub results: BTreeMap<u32, u32>,
    /// The value each `ddt` of the body that is a site differentiates, by the number of the site.
    pub states: Vec<ExpressionId>,
    /// What each `delay` of the body reads, by the number of the site.
    pub delays: Vec<DelayedValue>,
}

impl SignalValues {
    /// The node `end` names, a number of `results` included.
    fn node_named(&self, end: Terminal) -> Terminal {
        match end {
            Terminal::Node(number) => Terminal::Node(self.results.get(&number).copied().unwrap_or(number)),
            _ => end,
        }
    }

    /// Whether the potential between `plus` and `minus` is the variable `variable`: `Some(false)` as the variable names it,
    /// `Some(true)` the other way round, `None` for another potential.
    pub(crate) fn reverses(&self, variable: Variable, plus: Terminal, minus: Terminal) -> Option<bool> {
        let Variable::Potential { plus: above, minus: below } = variable else { return None };
        let named = (self.node_named(plus), self.node_named(minus));
        if named == (above, below) {
            return Some(false);
        }
        (named == (below, above)).then_some(true)
    }

    /// The locals that hold the values of the ends `ends` of a probe, and the values its `ddt` terms differentiate.
    pub(crate) fn locals_of(&self, ends: [Terminal; 2]) -> impl Iterator<Item = u32> {
        ends.into_iter().flat_map(|end| match end {
            Terminal::Node(node) => [self.held.get(&node).copied(), self.rates.get(&node).copied()],
            _ => [None, None],
        }).flatten()
    }

    /// The value the result `kind` of a `ddt` or a `delay` of the body moves with; `None` for any other expression.
    pub(crate) fn moves_with(&self, kind: &Expression) -> Option<ExpressionId> {
        match kind {
            Expression::History(HistorySiteId { operator: HistoryOperator::Derivative, index }) => self.states.get(*index as usize).copied(),
            Expression::History(HistorySiteId { operator: HistoryOperator::Delay, index }) => self.delays.get(*index as usize).map(|delayed| delayed.input),
            _ => None,
        }
    }
}

impl Differentiation<'_> {
    /// The form named when a derivative reads an explicit signal before the code binds the local that holds the value contributed to it:
    /// a broken invariant of the code given, never a silent 0.
    pub const SIGNAL_NOT_BOUND: &'static str = "a read of a signal ahead of the value contributed to it";

    /// The form named when a derivative reads a `delay` by zero whose operand the walk cannot write out where it stands: a broken
    /// invariant of the code given, never a silent 0.
    pub const DELAYED_CODE: &'static str = "a `delay` of code that stands in the table of its site";

    /// The form named when a derivative reads the time derivative of a value that moves with the variable.
    pub const RATE_OF_A_MOVING_VALUE: &'static str = "the `ddt` of a value that depends on the probe";

    /// The tangent of the output of the history site `site`: a `last_accepted` and a `convolve` are what the accepted past makes them,
    /// constant to a derivative.
    pub(crate) fn history_tangent(&mut self, site: HistorySiteId, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        match site.operator {
            HistoryOperator::Derivative => self.rate_tangent(site.index, origin),
            HistoryOperator::Delay => self.delay_tangent(site.index, origin),
            HistoryOperator::Convolution | HistoryOperator::LastAccepted => Ok(Tangent::Zero),
        }
    }

    /// The tangent of the result of the `ddt` that is the site `site`: 0 where the value it differentiates does not move.
    fn rate_tangent(&mut self, site: u32, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let Some(state) = self.signals.states.get(site as usize).copied() else { return Ok(Tangent::Zero) };
        if self.depends_on_the_variable(state)? {
            return Err(NotDifferentiable { form: Self::RATE_OF_A_MOVING_VALUE, origin: origin.clone(), pass: None });
        }
        Ok(Tangent::Zero)
    }

    /// Whether `value`, code that stands in the table of a site, reads anything that moves with the variable.
    fn depends_on_the_variable(&mut self, value: ExpressionId) -> Result<bool, NotDifferentiable> {
        for at in self.reached_from(value) {
            let is_leaf = matches!(self.builder.expression_kind(at), Some(Expression::Local(_) | Expression::Probe { .. } | Expression::Flow { .. } | Expression::History(_)));
            if !is_leaf {
                continue;
            }
            match self.tangent(at) {
                Ok(Tangent::Zero) => {}
                Ok(Tangent::Of(_)) => return Ok(true),
                // a local that only decides a choice of the value has no tangent written, and moves the value all the same
                Err(refused) if refused.form == Self::TANGENT_NOT_WRITTEN => return Ok(true),
                Err(refused) => return Err(refused),
            }
        }
        Ok(false)
    }

    /// `value` and every expression under it, but for the limiter and the seed of a `limit`, which are no part of its value (§18 rule 3).
    fn reached_from(&self, value: ExpressionId) -> Vec<ExpressionId> {
        let mut found = Vec::new();
        let mut open = vec![value];
        while let Some(at) = open.pop() {
            found.push(at);
            let Some(kind) = self.builder.expression_kind(at) else { continue };
            match kind {
                Expression::Limit { unlimited, .. } => open.push(*unlimited),
                _ => open.extend(kind.operands()),
            }
            open.extend(kind.statements().iter().filter_map(|statement| self.builder.statement_kind(*statement)).flat_map(Statement::operands));
        }
        found
    }

    /// The tangent of the operand `input` of a `delay` by zero. The walk writes out no statement of what stands in the table of a site,
    /// so the code given names the value of an operand that calls a function by a local.
    fn delayed_input_tangent(&mut self, input: ExpressionId, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let writes = self.reached_from(input).into_iter().filter_map(|at| self.builder.expression_kind(at)).any(|kind| matches!(kind, Expression::Call { .. } | Expression::CallValue { .. }) || !kind.statements().is_empty());
        if writes && self.depends_on_the_variable(input)? {
            return Err(NotDifferentiable { form: Self::DELAYED_CODE, origin: origin.clone(), pass: None });
        }
        if writes { Ok(Tangent::Zero) } else { self.tangent(input) }
    }

    /// The tangent of the result of the `delay` that is the site `site`: that of its operand where the delay is zero, 0 where it is a
    /// value of the past.
    fn delay_tangent(&mut self, site: u32, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let Some(delayed) = self.signals.delays.get(site as usize).copied() else { return Ok(Tangent::Zero) };
        if let Some(Expression::Real(time)) = self.builder.expression_kind(delayed.time) {
            return if time.get() == 0.0 { self.delayed_input_tangent(delayed.input, origin) } else { Ok(Tangent::Zero) };
        }
        let Tangent::Of(then) = self.delayed_input_tangent(delayed.input, origin)? else { return Ok(Tangent::Zero) };
        let time = self.again(delayed.time);
        let zero = self.zero(origin);
        let condition = self.add_expression(Expression::Binary { operator: BinaryOp::Eq, left: time, right: zero }, ValueType::Bool, origin);
        let otherwise = self.zero(origin);
        Ok(Tangent::Of(self.add_expression(Expression::If { condition, then, otherwise }, ValueType::F64, origin)))
    }

    /// The tangent of the potential between `plus` and `minus`, which is not the variable: the difference of the tangents of its two
    /// ends.
    pub(crate) fn signal_tangent(&mut self, plus: Terminal, minus: Terminal, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let above = self.end_tangent(plus, origin)?;
        let below = self.end_tangent(minus, origin)?;
        Ok(match (above, below) {
            (above, Tangent::Zero) => above,
            (Tangent::Zero, Tangent::Of(below)) => Tangent::Of(self.negate(below, origin)),
            (Tangent::Of(above), Tangent::Of(below)) => Tangent::Of(self.difference(above, below, origin)),
        })
    }

    /// The tangent of the potential of `end`: that of the value contributed to an explicit signal, 0 for any other node.
    fn end_tangent(&mut self, end: Terminal, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let Terminal::Node(node) = end else { return Ok(Tangent::Zero) };
        if let Some(rate) = self.signals.rates.get(&node).copied()
            && self.held_tangent(rate, origin)? != Tangent::Zero
        {
            return Err(NotDifferentiable { form: Self::RATE_OF_A_MOVING_VALUE, origin: origin.clone(), pass: None });
        }
        match self.signals.held.get(&node).copied() {
            Some(local) => self.held_tangent(local, origin),
            None => Ok(Tangent::Zero),
        }
    }

    /// The tangent of `local`, which holds a value of an explicit signal: refused where the code has not bound it yet.
    fn held_tangent(&mut self, local: u32, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let not_bound = || NotDifferentiable { form: Self::SIGNAL_NOT_BOUND, origin: origin.clone(), pass: None };
        if !self.frame.as_ref().is_some_and(|frame| frame.is_bound(local)) {
            return Err(not_bound());
        }
        self.local(local, origin).map_err(|refused| if refused.form == Self::TANGENT_NOT_WRITTEN { not_bound() } else { refused })
    }
}
