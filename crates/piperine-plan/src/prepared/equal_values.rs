//! [`EqualValues`]: which constant expressions of a body have one value by the way they are written. The elaborator writes the value
//! a placement gives a param of an inlined module at each read of it, with a copy of every `let` it names, so one setup of the source
//! is dozens of expressions of the `Ir`. Two are equal when they are the same form over equal operands, a local standing for the
//! value its `let` binds. What a form raises names where it is written, so one that can fault is equal to one of the same place alone.

use std::collections::BTreeMap;

use piperine_ir::{Expression, ExpressionId, Ir, Statement, StatementId};

use super::constancy::Constancy;

/// The first expression met of each value.
pub(super) struct EqualValues<'c, 'ir> {
    ir: &'ir Ir,
    constancy: &'c Constancy<'ir>,
    /// The first expression of each written form.
    forms: BTreeMap<String, ExpressionId>,
    /// The first expression equal to each expression asked; `None` for one equal to itself alone.
    first: BTreeMap<ExpressionId, Option<ExpressionId>>,
}

impl<'c, 'ir> EqualValues<'c, 'ir> {
    /// The values of a body `constancy` tells the constants of, none met yet.
    pub(super) fn new(ir: &'ir Ir, constancy: &'c Constancy<'ir>) -> Self {
        EqualValues { ir, constancy, forms: BTreeMap::new(), first: BTreeMap::new() }
    }

    /// The first expression met equal to the constant `e`, itself when none was; `None` where the form of `e` does not tell: a loop, a
    /// closure, a local some statement writes.
    pub(super) fn first(&mut self, e: ExpressionId) -> Option<ExpressionId> {
        if let Some(first) = self.first.get(&e) {
            return *first;
        }
        let first = self.find(e);
        self.first.insert(e, first);
        first
    }

    /// [`Self::first`] of an expression not asked before.
    fn find(&mut self, e: ExpressionId) -> Option<ExpressionId> {
        let form = match self.ir.expression(e) {
            Expression::Local(local) => return self.bound_value(*local).and_then(|value| self.first(value)),
            Expression::Block { statements, value: Some(value) } => self.block_form(statements, *value)?,
            Expression::Closure { .. } | Expression::Dispatch { .. } | Expression::CallValue { .. } | Expression::Block { .. } | Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => return None,
            kind => {
                let operands = kind.operands().into_iter().map(|operand| self.first(operand)).collect::<Option<Vec<_>>>()?;
                format!("{:?}", kind.with_operands(&operands)?)
            }
        };
        let place = self.fault_place(e);
        Some(*self.forms.entry(format!("{form} {:?} {place}", self.ir.expression_type(e))).or_insert(e))
    }

    /// The value the `let` of the constant `local` binds; `None` for a local that a statement writes and for one no `let` binds.
    pub(super) fn bound_value(&self, local: u32) -> Option<ExpressionId> {
        match self.constancy.definers(local).as_slice() {
            [binding] => Self::initial_value(self.ir, *binding),
            _ => None,
        }
    }

    /// The value the `let` `statement` binds; `None` for another statement.
    fn initial_value(ir: &Ir, statement: StatementId) -> Option<ExpressionId> {
        match ir.statement(statement) {
            Statement::Let { initial_value, .. } => Some(*initial_value),
            _ => None,
        }
    }

    /// The form of a block of `let`s no statement writes, over the value of each: one whose fault its value does not read counts too.
    fn block_form(&mut self, statements: &[StatementId], value: ExpressionId) -> Option<String> {
        let mut parts = Vec::with_capacity(statements.len());
        for statement in statements {
            let local = self.constancy.statement(*statement).binds?;
            let bound = self.bound_value(local)?;
            parts.push(self.first(bound)?);
        }
        Some(format!("Block {parts:?} {:?}", self.first(value)?))
    }

    /// Where a fault of `e` itself says it is; nothing for a form that raises none.
    fn fault_place(&self, e: ExpressionId) -> String {
        let ir = self.ir;
        let kind = ir.expression(e);
        let left = match kind {
            Expression::Binary { left, .. } => Some(ir.expression_type(*left)),
            _ => None,
        };
        if kind.can_fault_itself(ir.expression_type(e), left) { format!("{:?}", ir.expression_origin(e)) } else { String::new() }
    }
}
