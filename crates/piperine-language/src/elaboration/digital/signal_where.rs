//! The `where` of a signal in the body (part II §5.1.11): every commit and every definition of the carrier is guarded by
//! it, a fault of the run (`E0231`) when it is false, and a false initial value is `E0231` at elaboration.

use piperine_ir::{CommitTarget, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, TypeConstant, ValueType};

use super::DigitalLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};

/// One commit of a reaction, as written.
pub(super) struct SignalCommit {
    /// The carrier written.
    pub(super) carrier: u32,
    /// The value committed.
    pub(super) value: LoweredExpr,
    /// The delay of the commit, if it has one.
    pub(super) after: Option<LoweredExpr>,
    /// The part of the carrier written, `None` for all of it.
    pub(super) target: Option<CommitTarget>,
}

impl DigitalLowering<'_, '_, '_> {
    /// The statement of `commit`, written at `place`: the commit itself, or, for a signal with a `where`, a block that
    /// holds the value once, faults when the `where` is false for it and commits it. `None` after a diagnostic.
    pub(super) fn guarded_commit(&mut self, scope: &mut ElaboratorScope, commit: SignalCommit, place: (crate::msl::Span, &IrOrigin)) -> Option<LoweredStmt> {
        let SignalCommit { carrier, value, after, target } = commit;
        let Some((signal, condition)) = self.signal_where(scope.values.frame, carrier) else {
            return Some(self.statement(Statement::Commit { carrier, value, after, target }));
        };
        let (span, origin) = place;
        if target.is_some() {
            let message = "a commit of a part of a signal with a `where`: the `where` judges the whole value, so the whole value is committed (§5.1.11)";
            self.report(scope.values.file, Diagnostic::new("E0318", message.to_string(), span, "commit the whole signal"));
            return None;
        }
        let mut statements = Vec::new();
        let value = self.held(scope, &mut statements, "where.value", value, origin);
        // what the condition's lowering leaves to run before it (the locals of a loop) runs after the value is held
        let outer = std::mem::take(&mut scope.values.pending);
        let holds = self.signal_where_holds(scope, (signal, condition), value);
        statements.append(&mut std::mem::replace(&mut scope.values.pending, outer));
        let holds = holds?;
        let fault = self.signal_where_fault(carrier, ("the commit of the reaction", origin), value, &ValueType::Unit);
        let then = self.emit(Expression::Block { statements: Vec::new(), value: None }, ValueType::Unit, origin.clone());
        let guard = self.emit(Expression::If { condition: holds, then, otherwise: fault }, ValueType::Unit, origin.clone());
        statements.push(self.statement(Statement::Expression(guard)));
        statements.push(self.statement(Statement::Commit { carrier, value, after, target }));
        let block = self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone());
        Some(self.statement(Statement::Expression(block)))
    }

    /// The value of a definition of `carrier`: `value` itself, or, for a signal with a `where`, `value` where the `where`
    /// holds for it and the fault where it does not. A definition has no local, so the value is read twice.
    pub(super) fn guarded_definition(&mut self, scope: &ElaboratorScope, carrier: u32, value: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some((signal, condition)) = self.signal_where(scope.values.frame, carrier) else { return Some(value) };
        // lowered as the value of a drive is: its locals are the drives' table's, and it is one block
        let mut sub = ElaboratorScope::sub_scope(scope);
        sub.values.locals = self.state.digital.structure.drive_locals.table.clone();
        sub.values.committed_value = Some((signal, value));
        let holds = self.lower_drive_part(&mut sub, condition);
        self.state.digital.structure.drive_locals.table = sub.values.locals;
        let holds = holds?;
        let ty = self.type_of(value);
        let fault = self.signal_where_fault(carrier, ("the definition", origin), value, &ty);
        Some(self.emit(Expression::If { condition: holds, then: value, otherwise: fault }, ty, origin.clone()))
    }

    /// The signal of the frame `frame` that the carrier `carrier` is, with its `where`, when it has one.
    fn signal_where(&self, frame: usize, carrier: u32) -> Option<(DeclarationId, BodyExpressionId)> {
        let carriers = &self.state.structure.frames.get(frame)?.carriers;
        carriers.iter().filter(|(_, index)| **index == carrier).find_map(|(signal, _)| match &self.state.design.declaration_data(*signal).kind {
            DeclarationKind::Signal(data) => data.where_.map(|condition| (*signal, condition)),
            _ => None,
        })
    }

    /// The `where` of the signal lowered in `scope`, the signal's own name read as `value`.
    fn signal_where_holds(&mut self, scope: &mut ElaboratorScope, (signal, condition): (DeclarationId, BodyExpressionId), value: LoweredExpr) -> Option<LoweredExpr> {
        let outer = scope.values.committed_value.replace((signal, value));
        let lowered = self.values().lower_expression(scope, condition);
        scope.values.committed_value = outer;
        lowered
    }

    /// The fault of a false `where` at the drive `what` of `carrier`: it names the carrier, the drive and, after its
    /// text, the value.
    fn signal_where_fault(&mut self, carrier: u32, (what, origin): (&str, &IrOrigin), value: LoweredExpr, ty: &ValueType) -> LoweredExpr {
        let name = self.state.digital.structure.carriers[carrier as usize].name.clone();
        let message = format!("E0231: the `where` of the signal `{name}` is false at {what} ({}:{}:{}) for the value ", origin.file, origin.line, origin.column);
        let index = i128::from(self.state.builder.text(&message));
        let message = self.emit(Expression::Integer(index), ValueType::Text, origin.clone());
        self.values().emit_panic(message, Some(value), ty, origin.clone())
    }

    /// `E0231` when the initial value the signal `signal` of the frame `frame` starts at fails its `where`, judged over the
    /// params the frame has, each at its default where the body does not fix it (D-8).
    pub(super) fn check_signal_initial_value(&mut self, frame: usize, signal: DeclarationId, initial: Option<TypeConstant>) {
        let data = self.state.design.declaration_data(signal).clone();
        let DeclarationKind::Signal(declared) = &data.kind else { return };
        let (Some(condition), Some(initial)) = (declared.where_, initial) else { return };
        let fixed = self.frame_bindings(frame);
        let mut bindings = self.structure().default_bindings(frame).overlaid(&fixed);
        bindings.bind(signal, initial);
        let substitution = self.state.structure.frames[frame].substitution.clone();
        let outer = self.state.constants.set_substitution(substitution);
        let judged = self.state.constants.value(condition, &bindings);
        self.state.constants.set_substitution(outer);
        match judged {
            Ok(TypeConstant::Bool(false)) => {
                let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
                let message = format!("the initial value {initial} of the signal `{}{name}` fails its `where` (§5.1.11)", self.state.structure.frames[frame].prefix);
                let span = self.state.design.expression_node(condition).span;
                self.report(data.file, Diagnostic::new("E0231", message, span, "`where` is false for the initial value"));
            }
            Ok(_) => {}
            Err(fault) => self.const_fault(&fault, "the `where` of a signal"),
        }
    }
}
