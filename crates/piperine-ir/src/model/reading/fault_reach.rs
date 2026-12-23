//! What can fault a run: the one answer every step that moves or drops code asks. A statement that can fault runs for that
//! effect even when nothing reads what it computes, so whoever keeps statements by what reads them (the plan's reads, the back
//! end's slice) keeps these too; a form that can fault is never computed where the source did not compute it.

use std::collections::BTreeSet;

use super::Body;
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{BinaryOp, Expression, Ir, Statement, ValueMethod, ValueType};

impl Expression {
    /// Whether computing this form can fault the run, the faults of its operands, of its statements and of a function it
    /// calls aside. `own` is the form's type and `left` the type of the left operand of a binary operator.
    pub fn can_fault_itself(&self, own: &ValueType, left: Option<&ValueType>) -> bool {
        match self {
            // the panics the run raises: `panic`, `unwrap` and `expect`, an index out of range, a table read outside its
            // table (`E0705`), a loop past the iteration bound (§1 rule 11)
            Expression::Panic { .. }
            | Expression::Unwrap { .. }
            | Expression::Index { .. }
            | Expression::CarrierElement { .. }
            | Expression::ElementPrevious { .. }
            | Expression::ElementChanged { .. }
            | Expression::Table { .. }
            | Expression::TableSlope { .. }
            | Expression::TableDerivative { .. }
            | Expression::Loop { .. }
            | Expression::While { .. }
            | Expression::ForRange { .. }
            // a function held as a value: which one runs is known in the run alone
            | Expression::CallValue { .. } => true,
            // a field read of a variant is right only under the test of its variant
            Expression::VariantField { .. } => true,
            // a division or a remainder by zero and a shift by a negative amount; a float does none of them
            Expression::Binary { operator, .. } => Self::operator_can_fault(*operator, left.unwrap_or(own)),
            Expression::Method { method, .. } => !Self::method_cannot_fault(*method),
            _ => false,
        }
    }

    /// Whether `operator` over a value of type `left` can fault.
    fn operator_can_fault(operator: BinaryOp, left: &ValueType) -> bool {
        matches!(operator, BinaryOp::Div | BinaryOp::Rem | BinaryOp::Shl | BinaryOp::Shr) && !left.is_float()
    }

    /// Whether a method raises no fault for any receiver: a real's, or an integer's that wraps or saturates. `clamp`
    /// (crossed bounds), `rem_euclid` and `div_euclid` (by zero), `pow` and an integer's `abs` are taken to fault, as is any
    /// method not named here.
    fn method_cannot_fault(method: ValueMethod) -> bool {
        matches!(
            method,
            ValueMethod::Min | ValueMethod::Max | ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Fract | ValueMethod::Signum | ValueMethod::Sin | ValueMethod::Cos | ValueMethod::Tan | ValueMethod::Asin | ValueMethod::Acos | ValueMethod::Atan | ValueMethod::Sinh | ValueMethod::Cosh | ValueMethod::Tanh | ValueMethod::Powf | ValueMethod::Powi | ValueMethod::Hypot | ValueMethod::IsNan | ValueMethod::IsFinite | ValueMethod::IsInfinite | ValueMethod::SaturatingAdd | ValueMethod::SaturatingSub | ValueMethod::SaturatingMul | ValueMethod::AddOverflows | ValueMethod::SubOverflows | ValueMethod::MulOverflows | ValueMethod::AbsDiff | ValueMethod::WrappingAdd | ValueMethod::WrappingSub | ValueMethod::WrappingMul | ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes | ValueMethod::RotateLeft | ValueMethod::RotateRight | ValueMethod::Copysign | ValueMethod::MulAdd | ValueMethod::ToDegrees | ValueMethod::ToRadians | ValueMethod::Cbrt | ValueMethod::ExpM1 | ValueMethod::Ln1p
        )
    }
}

/// The forms of a statement still to be looked at for a fault.
struct FaultSearch<'a> {
    /// The design searched.
    ir: &'a Ir,
    /// The statements found and not yet read.
    statements: Vec<StatementId>,
    /// The expressions found and not yet read.
    expressions: Vec<ExpressionId>,
    /// The expressions read.
    seen: BTreeSet<ExpressionId>,
}

impl FaultSearch<'_> {
    /// Whether what was found holds a fault, in itself or under it.
    fn found(mut self) -> bool {
        loop {
            if let Some(statement) = self.statements.pop() {
                if self.writes_can_fault(statement) {
                    return true;
                }
                self.expressions.extend(self.ir.statement(statement).operands());
            } else if let Some(at) = self.expressions.pop() {
                if self.seen.insert(at) && self.read(at) {
                    return true;
                }
            } else {
                return false;
            }
        }
    }

    /// Whether the write `statement` makes can fault: an element of an array out of range, or a compound division, remainder
    /// or shift.
    fn writes_can_fault(&self, statement: StatementId) -> bool {
        let Statement::Assign { place, operator, value } = self.ir.statement(statement) else { return false };
        place.index_operands().next().is_some() || operator.is_some_and(|operator| Expression::operator_can_fault(operator, self.ir.expression_type(*value)))
    }

    /// Whether the form of `at` can fault; else what runs under it is added to what is still to be read.
    fn read(&mut self, at: ExpressionId) -> bool {
        let kind = self.ir.expression(at);
        let left = match kind {
            Expression::Binary { left, .. } => Some(self.ir.expression_type(*left)),
            _ => None,
        };
        if kind.can_fault_itself(self.ir.expression_type(at), left) {
            return true;
        }
        match kind {
            // making a closure runs none of its body: a call of it is a `CallValue`
            Expression::Closure { .. } => return false,
            Expression::Call { function, .. } => {
                let body = self.ir.function(*function).body();
                // a function on a call cycle faults past the depth bound; one already read was on none
                if !self.seen.contains(&body) && self.ir.calls_itself(*function) {
                    return true;
                }
                self.expressions.push(body);
            }
            _ => {}
        }
        self.expressions.extend(kind.operands());
        self.statements.extend_from_slice(kind.statements());
        false
    }
}

impl Ir {
    /// Whether `statement` can fault where it stands, in itself, in a statement under it or in a function it calls. A
    /// `bound_step` of its own is none: the function of its site computes what it asks and raises its faults.
    pub fn statement_can_fault(&self, statement: StatementId) -> bool {
        if matches!(self.statement(statement), Statement::BoundStep { .. }) {
            return false;
        }
        FaultSearch { ir: self, statements: vec![statement], expressions: Vec::new(), seen: BTreeSet::new() }.found()
    }

    /// Whether a call of `function` can reach a call of `function` again.
    fn calls_itself(&self, function: FunctionId) -> bool {
        let mut open = vec![self.function(function).body()];
        let mut seen: BTreeSet<ExpressionId> = BTreeSet::new();
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            let kind = self.expression(at);
            if let Expression::Call { function: called, .. } = kind {
                if *called == function {
                    return true;
                }
                open.push(self.function(*called).body());
            }
            open.extend(kind.operands());
            open.extend(kind.statements().iter().flat_map(|under| self.statement(*under).operands()));
        }
        false
    }
}

impl Body<'_> {
    /// Whether a statement of the `analog` block can fault (`Ir::statement_can_fault`).
    pub fn can_fault(&self) -> bool {
        self.analog().unwrap_or(&[]).iter().any(|statement| self.ir().statement_can_fault(*statement))
    }
}
