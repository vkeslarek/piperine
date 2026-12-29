//! [`CodeLength`]: how long a piece of code may run, by its form alone. Straight-line code runs each of its operations once, so its
//! length is their number, those of the functions it calls included, and a loop over a range written as numbers runs its body once
//! per pass. Code that reaches another loop, a recursive call or a call of a function value has none: the bounds of a run (the
//! iterations of one loop, the depth of a recursion) bound neither nested loops nor a recursion that calls itself twice.

use std::collections::BTreeMap;

use piperine_ir::{Expression, ExpressionId, FunctionId, Ir, StatementId};

/// Counts the operations of code, each expression and each function once.
pub(super) struct CodeLength<'ir> {
    ir: &'ir Ir,
    /// The length of each expression counted.
    expressions: BTreeMap<ExpressionId, u64>,
    /// The length of the body of each function counted; one whose count is not over yet has no bound, for only a recursion asks.
    functions: BTreeMap<FunctionId, u64>,
}

impl<'ir> CodeLength<'ir> {
    /// The length of code with no bound.
    const UNBOUNDED: u64 = u64::MAX;
    /// The most operations of code that may run where the source did not run it: a fraction of a millisecond.
    const SHORT: u64 = 1 << 16;

    /// The lengths of the code of `ir`, none counted yet.
    pub(super) fn new(ir: &'ir Ir) -> Self {
        CodeLength { ir, expressions: BTreeMap::new(), functions: BTreeMap::new() }
    }

    /// Whether `e` may run long.
    pub(super) fn is_long(&mut self, e: ExpressionId) -> bool {
        self.of(e) > Self::SHORT
    }

    /// Whether `statement` may run long.
    pub(super) fn is_long_statement(&mut self, statement: StatementId) -> bool {
        self.of_statement(statement) > Self::SHORT
    }

    /// The length of `e`.
    fn of(&mut self, e: ExpressionId) -> u64 {
        if let Some(length) = self.expressions.get(&e) {
            return *length;
        }
        let kind = self.ir.expression(e);
        let passes = self.passes(kind);
        let own = match kind {
            Expression::ForRange { .. } if passes.is_some() => 1,
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::CallValue { .. } => Self::UNBOUNDED,
            // making a closure runs none of its body
            Expression::Closure { .. } => return 1,
            Expression::Call { function, .. } => self.of_function(*function),
            Expression::ArrayRepeat { count, .. } => *count,
            _ => 1,
        };
        let operands = kind.operands().into_iter().fold(own, |length, operand| length.saturating_add(self.of(operand)));
        let body = kind.statements().iter().fold(0, |length: u64, statement| length.saturating_add(self.of_statement(*statement)));
        let length = operands.saturating_add(body.saturating_mul(passes.unwrap_or(1)));
        self.expressions.insert(e, length);
        length
    }

    /// The most passes a loop over a range written as numbers makes; `None` for any other form.
    fn passes(&self, kind: &Expression) -> Option<u64> {
        let Expression::ForRange { low, high, .. } = kind else { return None };
        match (self.ir.expression(*low), self.ir.expression(*high)) {
            (Expression::Integer(low), Expression::Integer(high)) => u64::try_from(high.saturating_sub(*low).saturating_add(1).max(0)).ok(),
            _ => None,
        }
    }

    /// The length of `statement`.
    fn of_statement(&mut self, statement: StatementId) -> u64 {
        self.ir.statement(statement).operands().into_iter().fold(1, |length, operand| length.saturating_add(self.of(operand)))
    }

    /// The length of the body of `function`.
    fn of_function(&mut self, function: FunctionId) -> u64 {
        if let Some(length) = self.functions.get(&function) {
            return *length;
        }
        self.functions.insert(function, Self::UNBOUNDED);
        let length = self.of(self.ir.function(function).body());
        self.functions.insert(function, length);
        length
    }
}
