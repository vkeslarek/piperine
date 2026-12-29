//! What can fault a run: the one answer every step that moves or drops code asks. A statement that can fault runs for that
//! effect even when nothing reads what it computes, so whoever keeps statements by what reads them (the plan's reads, the back
//! end's slice) keeps these too; a form that can fault is never computed where the source did not compute it.

use std::collections::BTreeSet;

use super::Body;
use crate::build::IrBuilder;
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{Expression, Ir, Statement, ValueType};

/// Where the search reads the nodes: a finished design, or one still being built. A node that is not there is `None`, and code
/// that reaches it is taken to fault.
pub(crate) trait FaultNodes {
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

/// The forms of a statement still to be looked at for a fault.
pub(crate) struct FaultSearch<'a, N: FaultNodes> {
    /// The nodes searched.
    nodes: &'a N,
    /// The expressions an earlier search found to raise no fault.
    known: &'a BTreeSet<ExpressionId>,
    /// Whether what is searched is a statement that stands where the source wrote it, not code to be moved.
    whole: bool,
    /// The statements found and not yet read.
    statements: Vec<StatementId>,
    /// The expressions found and not yet read.
    expressions: Vec<ExpressionId>,
    /// The expressions read.
    seen: BTreeSet<ExpressionId>,
}

impl<'a, N: FaultNodes> FaultSearch<'a, N> {
    /// The search of code to be moved, `statements` and `expressions` of `nodes`, where the expressions `known` raise no fault.
    pub(crate) fn of_moved_code(nodes: &'a N, known: &'a BTreeSet<ExpressionId>, statements: Vec<StatementId>, expressions: Vec<ExpressionId>) -> Self {
        FaultSearch { nodes, known, whole: false, statements, expressions, seen: BTreeSet::new() }
    }

    /// The search of `value`, a value that holds the test of every variant it reads a field of, where the expressions `known`
    /// were found by such a search to raise no fault.
    pub(crate) fn of_whole_value(nodes: &'a N, known: &'a BTreeSet<ExpressionId>, value: ExpressionId) -> Self {
        FaultSearch { nodes, known, whole: true, statements: Vec::new(), expressions: vec![value], seen: BTreeSet::new() }
    }

    /// The expressions read when none can fault; `None` when what was found holds a fault.
    pub(crate) fn clean(mut self) -> Option<BTreeSet<ExpressionId>> {
        (!self.found()).then_some(self.seen)
    }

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
        // the field of a variant is read under the test of its variant (a pattern makes both). A statement searched whole holds the
        // test: taking the read to fault would keep every `match` over an `Option` in the function a Newton iteration runs. Whoever
        // runs the statement elsewhere asks `moved_statement_can_fault` (`variant_reads`)
        let tested = self.whole && matches!(kind, Expression::VariantField { .. });
        if !tested && !self.names_an_element(kind) && kind.can_fault_itself(own, left) {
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

    /// Whether `kind` reads an element of an array at an index written as a number within it.
    fn names_an_element(&self, kind: &Expression) -> bool {
        let Expression::Index { expression, index } = kind else { return false };
        match (self.nodes.type_at(*expression), self.nodes.form(*index)) {
            (Some(ValueType::Array(_, count)), Some(Expression::Integer(at))) => (0..i128::from(*count)).contains(at),
            _ => false,
        }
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
        FaultSearch { nodes: self, known: &BTreeSet::new(), whole: true, statements: vec![statement], expressions: Vec::new(), seen: BTreeSet::new() }.found()
    }

    /// Whether the write `statement` makes can fault, what it evaluates aside: an element of an array out of range, or a compound
    /// division, remainder or shift.
    pub fn write_can_fault(&self, statement: StatementId) -> bool {
        FaultSearch { nodes: self, known: &BTreeSet::new(), whole: true, statements: Vec::new(), expressions: Vec::new(), seen: BTreeSet::new() }.writes_can_fault(statement)
    }

    /// Whether the evaluation of `expression` where it stands can fault, in itself, in what runs under it or in a function it
    /// calls.
    pub fn expression_can_fault(&self, expression: ExpressionId) -> bool {
        FaultSearch { nodes: self, known: &BTreeSet::new(), whole: true, statements: Vec::new(), expressions: vec![expression], seen: BTreeSet::new() }.found()
    }
}

impl Body<'_> {
    /// Whether a statement of the `analog` block can fault (`Ir::statement_can_fault`).
    pub fn can_fault(&self) -> bool {
        self.analog().unwrap_or(&[]).iter().any(|statement| self.ir().statement_can_fault(*statement))
    }
}
