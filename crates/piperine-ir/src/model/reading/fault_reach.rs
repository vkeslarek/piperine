//! What can fault a run: the one answer every step that moves or drops code asks. A statement that can fault runs for that
//! effect even when nothing reads what it computes, so whoever keeps statements by what reads them (the plan's reads, the back
//! end's slice) keeps these too; a form that can fault is never computed where the source did not compute it.

use std::collections::BTreeSet;

use super::Body;
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{Expression, Ir, Statement};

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
        // the field of a variant is read under the test of its variant, which stands in the same statement (a pattern makes both): taking
        // it to fault would keep every `match` over an `Option` in the function a Newton iteration runs
        if !matches!(kind, Expression::VariantField { .. }) && kind.can_fault_itself(self.ir.expression_type(at), left) {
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
