//! Diverging expressions (§1.5.16): `break`, `continue` and `return` have type `!`, which fits
//! wherever a value is expected (`let v = match o { Some(x) => x, None => return 0.0 }`). The IR
//! types every expression, so a diverging one is built again at the type its position needs: the
//! forms that hold one (a block ending in it, an `if` whose arms both end in it) are remembered
//! with the parts they were made of.

use super::ValueLowering;
use std::collections::BTreeMap;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, Statement, StatementId as LoweredStmt, ValueType};


/// How a diverging expression was built.
#[derive(Clone)]
enum Divergence {
    /// The exit itself: its `break`, `continue` or `return` node.
    Exit(Expression),
    /// A `break` or a `continue` of an unrolled loop, made of `statements`: the code after it is guarded or not lowered, and the value
    /// its position needs is a zero nothing reads (`control.rs`).
    Unrolled(Vec<LoweredStmt>),
    /// A block whose last expression diverges; `stmts` are those before it.
    Block { statements: Vec<LoweredStmt>, tail: LoweredExpr },
    /// An `if` whose two arms both diverge.
    Branch { condition: LoweredExpr, then: LoweredExpr, otherwise: LoweredExpr },
}

/// The diverging expressions lowered so far, by id, and the statements that are one.
#[derive(Default)]
pub(in crate::elaboration) struct Divergences {
    expressions: BTreeMap<usize, Divergence>,
    /// A statement `exit;` by id: the expression it holds.
    statements: BTreeMap<usize, LoweredExpr>,
}

impl Divergences {
    /// Whether `expr` diverges.
    pub(in crate::elaboration) fn diverges(&self, expr: LoweredExpr) -> bool {
        self.expressions.contains_key(&expr.index())
    }

    /// Whether `expr` ends the run of the code around it: it diverges, and by no exit of an unrolled loop, whose code goes on with a
    /// flag set.
    pub(in crate::elaboration) fn ends_code(&self, expr: LoweredExpr) -> bool {
        match self.expressions.get(&expr.index()) {
            None | Some(Divergence::Unrolled(_)) => false,
            Some(Divergence::Exit(_)) => true,
            Some(Divergence::Block { tail, .. }) => self.ends_code(*tail),
            Some(Divergence::Branch { then, otherwise, .. }) => self.ends_code(*then) && self.ends_code(*otherwise),
        }
    }

    /// Remembers that statement `stmt` is `Statement::Expression(expr)` of a diverging expression.
    pub(in crate::elaboration) fn note_statement(&mut self, stmt: LoweredStmt, statement: &Statement) {
        if let Statement::Expression(expr) = statement
            && self.diverges(*expr)
        {
            self.statements.insert(stmt.index(), *expr);
        }
    }
}

impl ValueLowering<'_, '_, '_> {
    /// A `break`, `continue` or `return` node `exit`, typed `()` until a position asks for more.
    pub(super) fn emit_exit(&mut self, exit: Expression, origin: piperine_ir::IrOrigin) -> LoweredExpr {
        let lowered = self.emit(exit.clone(), ValueType::Unit, origin);
        self.state.values.divergences.expressions.insert(lowered.index(), Divergence::Exit(exit));
        lowered
    }

    /// An exit of an unrolled loop, which `statements` record, typed `()` until a position asks for more.
    pub(super) fn emit_unrolled_exit(&mut self, statements: Vec<LoweredStmt>, origin: piperine_ir::IrOrigin) -> LoweredExpr {
        let form = if statements.is_empty() { Expression::Unit } else { Expression::Block { statements: statements.clone(), value: None } };
        let lowered = self.emit(form, ValueType::Unit, origin);
        self.state.values.divergences.expressions.insert(lowered.index(), Divergence::Unrolled(statements));
        lowered
    }

    /// `panic(message)`, the text followed by the value of `shown` when the fault shows one, at the type `ty` the check gave the call: it diverges as an exit does, so a position that asks for
    /// another type still gets it.
    pub(in crate::elaboration) fn emit_panic(&mut self, message: LoweredExpr, shown: Option<LoweredExpr>, ty: &ValueType, origin: piperine_ir::IrOrigin) -> LoweredExpr {
        let exit = Expression::Panic { message, shown };
        let lowered = self.emit_exit(exit.clone(), origin);
        let fitted = self.fit_to(lowered, ty);
        self.note_exit(fitted, exit);
        fitted
    }

    /// Remembers that `expr` diverges and was made of `exit`.
    pub(super) fn note_exit(&mut self, expr: LoweredExpr, exit: Expression) {
        self.state.values.divergences.expressions.insert(expr.index(), Divergence::Exit(exit));
    }

    /// Remembers the block `block`, made of `stmts` and `value`, when it diverges: its value does,
    /// or it has none and its last statement is a diverging expression.
    pub(super) fn note_block(&mut self, block: LoweredExpr, stmts: &[LoweredStmt], value: Option<LoweredExpr>) {
        let form = match (value, stmts.split_last()) {
            (Some(tail), _) if self.state.values.divergences.diverges(tail) => Divergence::Block { statements: stmts.to_vec(), tail },
            (None, Some((last, before))) => match self.state.values.divergences.statements.get(&last.index()) {
                Some(tail) => Divergence::Block { statements: before.to_vec(), tail: *tail },
                None => return,
            },
            _ => return,
        };
        self.state.values.divergences.expressions.insert(block.index(), form);
    }

    /// Remembers the `if` `whole` when both its arms diverge.
    pub(super) fn note_branch(&mut self, whole: LoweredExpr, cond: LoweredExpr, then: LoweredExpr, otherwise: LoweredExpr) {
        if self.state.values.divergences.diverges(then) && self.state.values.divergences.diverges(otherwise) {
            self.state.values.divergences.expressions.insert(whole.index(), Divergence::Branch { condition: cond, then, otherwise });
        }
    }

    /// `expr` at the type `ty`: itself when it has it or does not diverge, else its form built
    /// again with `ty`.
    pub(in crate::elaboration) fn fit_to(&mut self, expr: LoweredExpr, ty: &ValueType) -> LoweredExpr {
        if self.type_of(expr) == *ty {
            return expr;
        }
        let Some(form) = self.state.values.divergences.expressions.get(&expr.index()).cloned() else { return expr };
        let origin = self.state.values.expression_origins[expr.index()].clone();
        let remembered = form.clone();
        let fitted = match form {
            Divergence::Exit(exit) => self.emit(exit, ty.clone(), origin),
            Divergence::Unrolled(statements) => {
                let Some(zero) = self.zero(ty, origin.clone()) else { return expr };
                self.emit(Expression::Block { statements, value: Some(zero) }, ty.clone(), origin)
            }
            Divergence::Block { statements: stmts, tail } => {
                let tail = self.fit_to(tail, ty);
                self.emit(Expression::Block { statements: stmts, value: Some(tail) }, ty.clone(), origin)
            }
            Divergence::Branch { condition: cond, then, otherwise } => {
                let (then, otherwise) = (self.fit_to(then, ty), self.fit_to(otherwise, ty));
                self.emit(Expression::If { condition: cond, then, otherwise }, ty.clone(), origin)
            }
        };
        // it diverges as it did, for the position after this one
        self.state.values.divergences.expressions.insert(fitted.index(), remembered);
        fitted
    }
}
