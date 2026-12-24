//! The `where` of a signal in the body (part II §5.1.11): every commit and every definition of the carrier is guarded by
//! it, a fault of the run (`E0231`) when it is false. A false initial value is `E0231` at elaboration, over the params each
//! instance has (`structure/initial_values.rs`), and in the run when a host wrote one since.

use piperine_ir::{Carrier, CarrierRole, CommitTarget, DigitalReaction, EventSource, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, TypeConstant, ValueType};

use super::DigitalLowering;
use crate::elaboration::constants::ConstFault;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::frame_params::FrameParams;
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

/// The `where` of a signal with an initial value, as each instance of the body is judged by it.
#[derive(Clone)]
pub(in crate::elaboration) struct InitialCondition {
    /// The frame of the module that declares the signal.
    pub(in crate::elaboration) frame: usize,
    /// The signal.
    pub(in crate::elaboration) signal: DeclarationId,
    /// Its `where`, as written.
    pub(in crate::elaboration) condition: BodyExpressionId,
    /// The carrier of the body the signal is.
    pub(in crate::elaboration) carrier: u32,
    /// The name the body holds it by: after the place of the operator that declares it, if one does.
    pub(in crate::elaboration) name: String,
    /// The value it starts at in every instance; `None` when each starts at the value of a param (`structure/live_starts.rs`).
    pub(in crate::elaboration) initial: Option<TypeConstant>,
    /// Whether the `where` reads a param the body does not fix, so the run judges it too.
    judged_at_start: bool,
    /// The params of the operators the signal is declared in, outermost first; empty for one of the body's own module.
    pub(in crate::elaboration) operators: Vec<FrameParams>,
}

impl DigitalLowering<'_, '_, '_> {
    /// The statement of `commit`, written at `place`: the commit itself, or, for a signal with a `where`, a block that
    /// holds the value once, faults when the `where` is false for it and commits it. `None` after a diagnostic.
    pub(super) fn guarded_commit(&mut self, scope: &mut ElaboratorScope, commit: SignalCommit, place: (crate::msl::Span, &IrOrigin)) -> Option<LoweredStmt> {
        let SignalCommit { carrier, value, after, target } = commit;
        let Some((signal, condition)) = self.signal_where(scope.values.frame, carrier) else {
            let (span, origin) = place;
            if !self.positions_within_limit(scope, carrier, target.as_ref(), span) {
                return None;
            }
            return Some(self.commit_at_positions(scope, SignalCommit { carrier, value, after, target }, origin));
        };
        let (span, origin) = place;
        if target.is_some() {
            let message = "a commit of a part of a signal with a `where`: the `where` judges the whole value, so the whole value is committed (§5.1.11)";
            self.report(scope.values.file, Diagnostic::new("E0318", message.to_string(), span, "commit the whole signal"));
            return None;
        }
        let mut statements = Vec::new();
        let value = self.where_guard(scope, &mut statements, (signal, condition), (carrier, value), ("the commit of the reaction", origin))?;
        statements.push(self.statement(Statement::Commit { carrier, value, after, target }));
        let block = self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin.clone());
        Some(self.statement(Statement::Expression(block)))
    }

    /// Adds to `statements` what holds `value`, written to `carrier` at `place`, once and faults when the `where` `condition` of
    /// `signal` is false for it: the value held. `None` after a diagnostic.
    fn where_guard(&mut self, scope: &mut ElaboratorScope, statements: &mut Vec<LoweredStmt>, judge: (DeclarationId, BodyExpressionId), (carrier, value): (u32, LoweredExpr), (what, origin): (&str, &IrOrigin)) -> Option<LoweredExpr> {
        let value = self.held(scope, statements, "where.value", value, origin);
        // what the condition's lowering leaves to run before it (the locals of a loop) runs after the value is held
        let outer = std::mem::take(&mut scope.values.pending);
        let holds = self.signal_where_holds(scope, judge, value);
        statements.append(&mut std::mem::replace(&mut scope.values.pending, outer));
        let holds = holds?;
        let fault = self.signal_where_fault(carrier, (what, origin), value, &ValueType::Unit);
        let then = self.emit(Expression::Block { statements: Vec::new(), value: None }, ValueType::Unit, origin.clone());
        let guard = self.emit(Expression::If { condition: holds, then, otherwise: fault }, ValueType::Unit, origin.clone());
        statements.push(self.statement(Statement::Expression(guard)));
        Some(value)
    }

    /// The value of a definition of `carrier`: `value` itself, or, for a signal with a `where`, `value` where the `where`
    /// holds for it and the fault where it does not. A definition has no local, so the value is read twice.
    pub(super) fn guarded_definition(&mut self, scope: &ElaboratorScope, carrier: u32, value: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some((signal, condition)) = self.signal_where(scope.values.frame, carrier) else { return Some(value) };
        // lowered as the value of a drive is: its locals are the drives' table's, and it is one block
        let mut sub = ElaboratorScope::sub_scope(scope);
        sub.values.locals = self.state.digital.structure.drive_locals.clone();
        sub.values.committed_value = Some((signal, value));
        let holds = self.lower_drive_part(&mut sub, condition);
        self.state.digital.structure.drive_locals = sub.values.locals;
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

    /// Keeps the `where` of the signal `signal` of the frame `frame`, the carrier `carrier` that starts at `initial`, for the
    /// placement to judge over the params each instance has, and for the run when it or the initial value reads a param the body
    /// does not fix, which a host may write after the elaboration. `initial` is `None` for a carrier that starts at a param.
    pub(super) fn keep_initial_condition(&mut self, frame: usize, signal: DeclarationId, carrier: u32, initial: Option<TypeConstant>) {
        let DeclarationKind::Signal(declared) = &self.state.design.declaration_data(signal).kind else { return };
        let Some(condition) = declared.where_ else { return };
        let mut fixed = self.frame_bindings(frame);
        if let Some(initial) = initial {
            self.bind_param(&mut fixed, signal, initial);
        }
        let substitution = self.state.structure.frames[frame].substitution.clone();
        let outer = self.state.constants.set_substitution(substitution);
        let judged = self.state.constants.value(condition, &fixed);
        self.state.constants.set_substitution(outer);
        let judged_at_start = initial.is_none() || matches!(judged, Err(ConstFault::UnboundParam { .. }));
        let name = self.state.digital.structure.carriers[carrier as usize].name.clone();
        self.state.digital.structure.initial_conditions.push(InitialCondition { frame, signal, condition, carrier, name, initial, judged_at_start, operators: Vec::new() });
    }

    /// What the signal of `condition` starts at, of the type `ty`: its constant, or a read of the param it starts at.
    fn start_value(&mut self, condition: &InitialCondition, ty: ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        if let Some(initial) = condition.initial {
            return Some(self.values().constant_expression(initial, ty, origin.clone()));
        }
        let item = piperine_ir::StartItem::Carrier(condition.carrier);
        // none after the diagnostic that kept the body from having the param
        let param = self.state.digital.structure.planned_starts.iter().map(|start| start.live_start()).find(|start| start.item == item)?.param;
        Some(self.emit(Expression::Param(param), ty, origin.clone()))
    }

    /// The reaction that judges, as an analysis starts, the initial value of each signal whose `where` reads a param a host may
    /// have written since the elaboration: the initial value is the commit at `(0, 0)` (§5.2 rule 5), checked like any (§5.1.11).
    pub(in crate::elaboration) fn judge_initial_values_at_start(&mut self, scope: &ElaboratorScope) {
        let conditions: Vec<InitialCondition> = self.state.digital.structure.initial_conditions.iter().filter(|condition| condition.judged_at_start).cloned().collect();
        let Some(first) = conditions.first() else { return };
        let origin = self.state.locator.declaration(first.signal);
        // the event of `init()`: a carrier that is true from the start on changes at (0, 0)
        let start = self.add_carrier(Carrier { name: "signals$start".to_string(), value_type: ValueType::Bool, role: CarrierRole::Internal, initial_value: Some(TypeConstant::Bool(true)), origin: origin.clone(), count: None });
        let event = self.add_event(EventSource::Changed(start), &[], origin.clone());
        let mut body = ElaboratorScope::sub_scope(scope);
        body.digital.in_reaction = true;
        body.values.named.open_root(0);
        let mut statements = Vec::new();
        for condition in conditions {
            let origin = self.state.locator.declaration(condition.signal);
            let ty = self.state.digital.structure.carriers[condition.carrier as usize].value_type.clone();
            let Some(value) = self.start_value(&condition, ty, &origin) else { continue };
            let entry = self.structure().enter_frame(&mut body, condition.frame);
            self.where_guard(&mut body, &mut statements, (condition.signal, condition.condition), (condition.carrier, value), ("the initial value", &origin));
            self.structure().leave_frame(&mut body, entry);
        }
        body.values.named.close();
        self.state.digital.structure.reactions.push(DigitalReaction { on: vec![event], statements, locals: body.values.locals, origin });
    }
}
