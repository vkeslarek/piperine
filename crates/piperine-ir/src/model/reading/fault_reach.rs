//! What can fault a run: the one answer every step that moves or drops code asks. A statement that can fault runs for that
//! effect even when nothing reads what it computes, so whoever keeps statements by what reads them (the plan's reads, the back
//! end's slice) keeps these too; a form that can fault is never computed where the source did not compute it.

use std::collections::BTreeSet;

use super::Body;
use crate::build::IrBuilder;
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
            ValueMethod::Min | ValueMethod::Max | ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Fract | ValueMethod::Signum | ValueMethod::Sin | ValueMethod::Cos | ValueMethod::Tan | ValueMethod::Asin | ValueMethod::Acos | ValueMethod::Atan | ValueMethod::Sinh | ValueMethod::Cosh | ValueMethod::Tanh | ValueMethod::Powf | ValueMethod::Powi | ValueMethod::Hypot | ValueMethod::IsNan | ValueMethod::IsFinite | ValueMethod::IsInfinite | ValueMethod::SaturatingAdd | ValueMethod::SaturatingSub | ValueMethod::SaturatingMul | ValueMethod::AddOverflows | ValueMethod::SubOverflows | ValueMethod::MulOverflows | ValueMethod::AbsDiff | ValueMethod::WrappingAdd | ValueMethod::WrappingSub | ValueMethod::WrappingMul | ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes | ValueMethod::RotateLeft | ValueMethod::RotateRight | ValueMethod::Copysign | ValueMethod::MulAdd | ValueMethod::ToDegrees | ValueMethod::ToRadians | ValueMethod::Cbrt | ValueMethod::ExpM1 | ValueMethod::Ln1p | ValueMethod::FiniteOrZero
        )
    }
}

/// Where the search reads the nodes: a finished design, or one still being built. A node that is not there is `None`, and code
/// that reaches it is taken to fault.
trait FaultNodes {
    /// The form of the expression `id`.
    fn form(&self, id: ExpressionId) -> Option<&Expression>;
    /// The type of the expression `id`.
    fn type_at(&self, id: ExpressionId) -> Option<&ValueType>;
    /// The statement `id`.
    fn statement_at(&self, id: StatementId) -> Option<&Statement>;
    /// The body of the function `id`.
    fn function_body(&self, id: FunctionId) -> Option<ExpressionId>;
}

impl FaultNodes for Ir {
    fn form(&self, id: ExpressionId) -> Option<&Expression> {
        Some(self.expression(id))
    }

    fn type_at(&self, id: ExpressionId) -> Option<&ValueType> {
        Some(self.expression_type(id))
    }

    fn statement_at(&self, id: StatementId) -> Option<&Statement> {
        Some(self.statement(id))
    }

    fn function_body(&self, id: FunctionId) -> Option<ExpressionId> {
        Some(self.function(id).body())
    }
}

impl FaultNodes for IrBuilder {
    fn form(&self, id: ExpressionId) -> Option<&Expression> {
        self.expression_kind(id)
    }

    fn type_at(&self, id: ExpressionId) -> Option<&ValueType> {
        self.expression_type(id)
    }

    fn statement_at(&self, id: StatementId) -> Option<&Statement> {
        self.statement_kind(id)
    }

    fn function_body(&self, id: FunctionId) -> Option<ExpressionId> {
        self.function_data(id).map(|function| function.body)
    }
}

/// The expressions of a design being built that were found to raise no fault: a later search over the same nodes reads each
/// of them once.
#[derive(Debug, Default)]
pub struct FaultFree {
    /// The expressions, the bodies of the functions they call among them.
    known: BTreeSet<ExpressionId>,
}

/// The forms of a statement still to be looked at for a fault.
struct FaultSearch<'a, N: FaultNodes> {
    /// The nodes searched.
    nodes: &'a N,
    /// The expressions an earlier search found to raise no fault.
    known: &'a BTreeSet<ExpressionId>,
    /// The statements found and not yet read.
    statements: Vec<StatementId>,
    /// The expressions found and not yet read.
    expressions: Vec<ExpressionId>,
    /// The expressions read.
    seen: BTreeSet<ExpressionId>,
}

impl<N: FaultNodes> FaultSearch<'_, N> {
    /// Whether what was found holds a fault, in itself or under it.
    fn found(&mut self) -> bool {
        loop {
            if let Some(statement) = self.statements.pop() {
                if self.writes_can_fault(statement) {
                    return true;
                }
                let operands = self.nodes.statement_at(statement).map(Statement::operands).unwrap_or_default();
                self.expressions.extend(operands);
            } else if let Some(at) = self.expressions.pop() {
                if !self.known.contains(&at) && self.seen.insert(at) && self.read(at) {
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
        match self.nodes.statement_at(statement) {
            Some(Statement::Assign { place, operator, value }) => {
                place.index_operands().next().is_some() || operator.is_some_and(|operator| self.nodes.type_at(*value).is_none_or(|left| Expression::operator_can_fault(operator, left)))
            }
            Some(_) => false,
            None => true,
        }
    }

    /// Whether the form of `at` can fault; else what runs under it is added to what is still to be read.
    fn read(&mut self, at: ExpressionId) -> bool {
        let (Some(kind), Some(own)) = (self.nodes.form(at), self.nodes.type_at(at)) else { return true };
        let left = match kind {
            Expression::Binary { left, .. } => self.nodes.type_at(*left),
            _ => None,
        };
        if kind.can_fault_itself(own, left) {
            return true;
        }
        match kind {
            // making a closure runs none of its body: a call of it is a `CallValue`
            Expression::Closure { .. } => return false,
            Expression::Call { function, .. } => {
                let Some(body) = self.nodes.function_body(*function) else { return true };
                // a function on a call cycle faults past the depth bound; one already read was on none
                if !self.known.contains(&body) && !self.seen.contains(&body) && self.calls_itself(*function) {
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

    /// Whether a call of `function` can reach a call of `function` again.
    fn calls_itself(&self, function: FunctionId) -> bool {
        let mut open: Vec<ExpressionId> = self.nodes.function_body(function).into_iter().collect();
        let mut seen: BTreeSet<ExpressionId> = BTreeSet::new();
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            let Some(kind) = self.nodes.form(at) else { continue };
            if let Expression::Call { function: called, .. } = kind {
                if *called == function {
                    return true;
                }
                open.extend(self.nodes.function_body(*called));
            }
            open.extend(kind.operands());
            open.extend(kind.statements().iter().filter_map(|under| self.nodes.statement_at(*under)).flat_map(Statement::operands));
        }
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
        FaultSearch { nodes: self, known: &BTreeSet::new(), statements: vec![statement], expressions: Vec::new(), seen: BTreeSet::new() }.found()
    }
}

impl IrBuilder {
    /// Whether computing `expression` can fault, in itself, under it or in a function it calls. A function the builder does not
    /// hold yet is taken to fault. What is found to raise none is added to `free`.
    pub fn expression_can_fault(&self, free: &mut FaultFree, expression: ExpressionId) -> bool {
        self.fault_from(free, Vec::new(), vec![expression])
    }

    /// [`IrBuilder::expression_can_fault`] for the statement `statement`.
    pub fn statement_can_fault(&self, free: &mut FaultFree, statement: StatementId) -> bool {
        self.fault_from(free, vec![statement], Vec::new())
    }

    /// Whether the search that starts from `statements` and `expressions` finds a fault.
    fn fault_from(&self, free: &mut FaultFree, statements: Vec<StatementId>, expressions: Vec<ExpressionId>) -> bool {
        let mut search = FaultSearch { nodes: self, known: &free.known, statements, expressions, seen: BTreeSet::new() };
        if search.found() {
            return true;
        }
        let seen = search.seen;
        free.known.extend(seen);
        false
    }
}

impl Body<'_> {
    /// Whether a statement of the `analog` block can fault (`Ir::statement_can_fault`).
    pub fn can_fault(&self) -> bool {
        self.analog().unwrap_or(&[]).iter().any(|statement| self.ir().statement_can_fault(*statement))
    }
}
