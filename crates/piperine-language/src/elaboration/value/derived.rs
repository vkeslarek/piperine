//! Derived comparisons of `Option`s and `T::default()` (H.8 rules 2 to 4, §1.5.23; feature
//! `composite-values`, CV-12).
//!
//! A struct, tuple, array or enum is one IR value, so its `==` and `<` are the IR's `Binary` on
//! two aggregates (the printer derives the order). An `Option` is not one value in value code, it
//! is the pair `(is, value)`, so a comparison of two of them is built from the halves: equal when
//! the flags agree and, for a `Some`, the payloads are equal; ordered with `None` lowest (§1.5.23)
//! and `Some` by payload. `T::default()` is `Expr::Default(T)`, the default of an `Option` its
//! `None`.

use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use super::compound::Pair;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::GenericsForm;
use crate::pom::{BinaryOperator, BodyExpressionId};

/// Which operand of a comparison a read names.
#[derive(Clone, Copy)]
enum Side {
    /// The left operand.
    Left,
    /// The right operand.
    Right,
}

impl Side {
    /// The other operand.
    fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

/// The four values an `Option` comparison reads, each held in a local so it is evaluated once.
struct OptionOperands {
    /// The flag and the payload locals of the left operand.
    left: (u32, u32),
    /// The flag and the payload locals of the right operand.
    right: (u32, u32),
    /// The type of both payloads.
    payload: ValueType,
    /// Where the comparison is written.
    origin: IrOrigin,
}

impl ValueLowering<'_, '_, '_> {
    /// `lhs op rhs` over two `Option`s with a comparison operator. `None` after a diagnostic.
    pub(super) fn lower_option_comparison(&mut self, scope: &mut ElaboratorScope, op: BinaryOperator, lhs: BodyExpressionId, rhs: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let (left, right) = (self.lower_option(scope, lhs)?, self.lower_option(scope, rhs)?);
        let span = self.state.design.expression_node(lhs).span;
        let mut stmts = Vec::new();
        let operands = self.hold_operands(scope, &mut stmts, left, right, origin.clone());
        let result = match op {
            BinaryOperator::Eq => self.options_equal(&operands),
            BinaryOperator::Ne => {
                let equal = self.options_equal(&operands);
                self.negated(equal, &origin)
            }
            BinaryOperator::LessThan => self.option_below(&operands, Side::Left),
            BinaryOperator::GreaterThan => self.option_below(&operands, Side::Right),
            BinaryOperator::LessEqual => self.option_not_above(&operands, Side::Left),
            BinaryOperator::GreaterEqual => self.option_not_above(&operands, Side::Right),
            _ => {
                self.refuse(scope.values.file, span, GenericsForm::OperatorOtherThanComparisonOnOptions);
                return None;
            }
        };
        Some(self.emit(Expression::Block { statements: stmts, value: Some(result) }, ValueType::Bool, origin))
    }

    /// Binds the halves of both operands to locals, the binding statements added to `stmts`.
    fn hold_operands(&mut self, scope: &mut ElaboratorScope, stmts: &mut Vec<LoweredStmt>, left: Pair, right: Pair, origin: IrOrigin) -> OptionOperands {
        let payload = self.type_of(left.value);
        let mut hold = |this: &mut Self, value: LoweredExpr| {
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("option$cmp{local}"), value_type: this.type_of(value), mutable: false });
            stmts.push(this.statement(Statement::Let { local, initial_value: value }));
            local
        };
        let left = (hold(self, left.is), hold(self, left.value));
        let right = (hold(self, right.is), hold(self, right.value));
        OptionOperands { left, right, payload, origin }
    }

    /// A fresh read of the flag of the operand on `side`.
    fn flag_of(&mut self, operands: &OptionOperands, side: Side) -> LoweredExpr {
        let local = match side {
            Side::Left => operands.left.0,
            Side::Right => operands.right.0,
        };
        self.emit(Expression::Local(local), ValueType::Bool, operands.origin.clone())
    }

    /// A fresh read of the payload of the operand on `side`.
    fn payload_of(&mut self, operands: &OptionOperands, side: Side) -> LoweredExpr {
        let local = match side {
            Side::Left => operands.left.1,
            Side::Right => operands.right.1,
        };
        self.emit(Expression::Local(local), operands.payload.clone(), operands.origin.clone())
    }

    /// `lhs op rhs` of the known operands, a `bool`.
    fn joined(&mut self, op: BinaryOp, lhs: LoweredExpr, rhs: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Binary { operator: op, left: lhs, right: rhs }, ValueType::Bool, origin.clone())
    }

    /// `!a` of a known `bool`.
    fn negated(&mut self, a: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        self.emit(Expression::Unary { operator: UnaryOp::Not, expression: a }, ValueType::Bool, origin.clone())
    }

    /// `a == b` of two `Option`s: `a.is == b.is && (!a.is || a.value == b.value)` (H.8 rule 2).
    fn options_equal(&mut self, operands: &OptionOperands) -> LoweredExpr {
        let origin = &operands.origin;
        let (left_is, right_is) = (self.flag_of(operands, Side::Left), self.flag_of(operands, Side::Right));
        let same_flag = self.joined(BinaryOp::Eq, left_is, right_is, origin);
        let (left_value, right_value) = (self.payload_of(operands, Side::Left), self.payload_of(operands, Side::Right));
        let same_value = self.joined(BinaryOp::Eq, left_value, right_value, origin);
        let present = self.flag_of(operands, Side::Left);
        let absent = self.negated(present, origin);
        let payload_agrees = self.joined(BinaryOp::Or, absent, same_value, origin);
        self.joined(BinaryOp::And, same_flag, payload_agrees, origin)
    }

    /// `a < b` for `low` the left operand, `b < a` for the right: `None` is below every `Some`, two
    /// `Some`s order by payload (H.8 rule 3, §1.5.23).
    fn option_below(&mut self, operands: &OptionOperands, low: Side) -> LoweredExpr {
        let origin = &operands.origin;
        let high = low.other();
        let low_flag = self.flag_of(operands, low);
        let low_absent = self.negated(low_flag, origin);
        let high_present = self.flag_of(operands, high);
        let none_below_some = self.joined(BinaryOp::And, low_absent, high_present, origin);
        let (low_present, high_present) = (self.flag_of(operands, low), self.flag_of(operands, high));
        let both_present = self.joined(BinaryOp::And, low_present, high_present, origin);
        let (low_value, high_value) = (self.payload_of(operands, low), self.payload_of(operands, high));
        let ordered = self.joined(BinaryOp::LessThan, low_value, high_value, origin);
        let by_payload = self.joined(BinaryOp::And, both_present, ordered, origin);
        self.joined(BinaryOp::Or, none_below_some, by_payload, origin)
    }

    /// `a <= b` for `low` the left operand, `b <= a` for the right: below, or equal.
    fn option_not_above(&mut self, operands: &OptionOperands, low: Side) -> LoweredExpr {
        let below = self.option_below(operands, low);
        let equal = self.options_equal(operands);
        self.joined(BinaryOp::Or, below, equal, &operands.origin)
    }
}
