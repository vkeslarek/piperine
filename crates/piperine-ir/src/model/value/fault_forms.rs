//! Which forms can fault a run of themselves, the answer `reading/fault_reach.rs` closes over operands, statements and calls.

use super::Expression;
use crate::model::{BinaryOp, ValueType};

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
            Expression::Method { method, .. } => method.facts().can_fault,
            _ => false,
        }
    }

    /// Whether `operator` over a value of type `left` can fault.
    pub(in crate::model) fn operator_can_fault(operator: BinaryOp, left: &ValueType) -> bool {
        matches!(operator, BinaryOp::Div | BinaryOp::Rem | BinaryOp::Shl | BinaryOp::Shr) && !left.is_float()
    }
}
