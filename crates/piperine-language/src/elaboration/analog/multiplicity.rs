//! The multiplicity of an instance (`InstanceMultiplicity`, §8.5.6): an instance whose `count` is `M` behaves as `M` copies side by
//! side, their matching nodes joined. `M` is the product of `count` over the instance and its ancestors (`structure/multipliers.rs`),
//! a value of the body computed where it is used, so a param it reads stays settable.
//!
//! * a flow contribution adds `M` times the flow of one copy;
//! * the flow unknown of a potential branch is the total, and a read of it in the model is the flow of one copy, the total over `M`;
//! * the copies are uncorrelated, so their powers add: the density of a source is that of one copy over `M`, since the contribution
//!   that reads it is multiplied by `M` (`M * M * psd / M`), and a potential contribution, which is not, is the mean of `M` copies;
//! * a count that is not finite and positive ends the run (`E0105`), judged at the start of the `analog` code of the instance.

use super::unroll::Expansion;
use super::AnalogLowering;
use piperine_ir::{Addend, BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, IrReal, Operator, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::multipliers::{InstanceReceiver, MultiplicityFactor};
use crate::pom::{DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};

impl AnalogLowering<'_, '_, '_> {
    /// The number of copies the module of the frame `frame` stands for, `Some(None)` for an instance that is one copy with no factor to
    /// compute. `None` after a diagnostic.
    fn multiplicity(&mut self, scope: &mut ElaboratorScope, frame: usize) -> Option<Option<LoweredExpr>> {
        let mut product: Option<LoweredExpr> = None;
        for factor in self.structure().multiplicity_factors(frame) {
            let count = self.lower_count(scope, &factor)?;
            product = Some(match product {
                Some(so_far) => {
                    let origin = self.origin_of(so_far)?;
                    self.emit(Expression::Binary { operator: BinaryOp::Mul, left: so_far, right: count }, ValueType::F64, origin)
                }
                None => count,
            });
        }
        Some(product)
    }

    /// The origin of the expression `expression`.
    fn origin_of(&self, expression: LoweredExpr) -> Option<IrOrigin> {
        self.state.builder.expression_origin(expression).cloned()
    }

    /// The value of `count` for the instance `factor` names: its body with `self` the instance, inlined, the locals it binds added to
    /// `scope`'s. `None` after a diagnostic.
    fn lower_count(&mut self, scope: &mut ElaboratorScope, factor: &MultiplicityFactor) -> Option<LoweredExpr> {
        let count = self.structure().count_of(factor.module, &factor.substitution)?;
        let data = self.state.design.declaration_data(count.item).clone();
        let DeclarationKind::Fn(function) = &data.kind else { return None };
        let body = function.body.clone()?;
        let instance = data.children.iter().copied().find(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)))?;
        let origin = self.state.locator.origin(data.file, body.span);
        let mut own = ElaboratorScope::sub_scope(scope);
        own.values.file = data.file;
        own.values.locals = scope.values.locals.clone();
        own.values.receivers.insert(instance, factor.receiver);
        own.analog.in_analog_code = true;
        own.analog.expanding.push(Expansion::begin(count.item, own.values.decisions));
        let outer = self.state.constants.set_substitution(count.substitution);
        let lowered = self.values().lower_inlined_body_value(&mut own, &body, count.item, origin.clone());
        self.state.constants.set_substitution(outer);
        scope.values.locals = own.values.locals;
        let (statements, value) = lowered?;
        let mut all = own.values.pending;
        all.extend(statements);
        let value = value?;
        if all.is_empty() {
            return Some(value);
        }
        Some(self.emit(Expression::Block { statements: all, value: Some(value) }, ValueType::F64, origin))
    }

    /// The addends of a flow contribution of the module of the frame `scope` reads, each multiplied by the number of its copies; a
    /// charge is multiplied under its `ddt`. `None` after a diagnostic.
    pub(super) fn flow_of_every_copy(&mut self, scope: &mut ElaboratorScope, addends: Vec<Addend>) -> Option<Vec<Addend>> {
        let frame = scope.values.frame;
        let mut multiplied = Vec::new();
        for addend in addends {
            // an expression has one parent: each addend is multiplied by a count of its own
            let Some(copies) = self.multiplicity(scope, frame)? else {
                multiplied.push(addend);
                continue;
            };
            let origin = self.origin_of(addend.value)?;
            let value = self.emit(Expression::Binary { operator: BinaryOp::Mul, left: copies, right: addend.value }, ValueType::F64, origin);
            // a report finds where a `ddt` was written by the value of its addend
            if addend.operator == Operator::Ddt
                && let Some(written) = self.state.digital.structure.whole_derivatives.iter_mut().rev().find(|written| written.value == addend.value)
            {
                written.value = value;
            }
            multiplied.push(Addend { value, ..addend });
        }
        Some(multiplied)
    }

    /// The density of a noise source of the module of the frame `scope` reads, `density` that of one copy. `None` after a diagnostic.
    pub(super) fn density_over_copies(&mut self, scope: &mut ElaboratorScope, density: LoweredExpr) -> Option<LoweredExpr> {
        let frame = scope.values.frame;
        let Some(copies) = self.multiplicity(scope, frame)? else { return Some(density) };
        let origin = self.origin_of(density)?;
        Some(self.emit(Expression::Binary { operator: BinaryOp::Div, left: density, right: copies }, ValueType::F64, origin))
    }

    /// The flow of one copy of the branch `branch`, read by the module of the frame `frame`: the unknown is the total of the copies. The
    /// number of copies is computed in `scope`, whose locals it may bind. `None` after a diagnostic.
    pub(super) fn read_branch_flow(&mut self, scope: &mut ElaboratorScope, frame: usize, branch: u32, origin: IrOrigin) -> Option<LoweredExpr> {
        let copies = self.multiplicity(scope, frame)?;
        let total = self.emit(Expression::Flow { branch }, ValueType::F64, origin.clone());
        Some(match copies {
            Some(copies) => self.emit(Expression::Binary { operator: BinaryOp::Div, left: total, right: copies }, ValueType::F64, origin),
            None => total,
        })
    }

    /// `derivative`, taken against the flow unknown of a branch of the module of the frame `scope` reads, against the flow of one copy,
    /// which is what the module reads: the unknown is `M` times it. `None` after a diagnostic.
    pub(super) fn against_the_flow_of_one_copy(&mut self, scope: &mut ElaboratorScope, derivative: LoweredExpr) -> Option<LoweredExpr> {
        let frame = scope.values.frame;
        let Some(copies) = self.multiplicity(scope, frame)? else { return Some(derivative) };
        let origin = self.origin_of(derivative)?;
        Some(self.emit(Expression::Binary { operator: BinaryOp::Mul, left: copies, right: derivative }, ValueType::F64, origin))
    }

    /// The statements that end the run when the count of the body's module, or of an operator the body holds, is not finite and positive.
    /// They stand first in the `analog` code.
    pub(in crate::elaboration) fn judge_counts(&mut self, scope: &mut ElaboratorScope) -> Vec<LoweredStmt> {
        let mut statements = Vec::new();
        for frame in 0..self.state.structure.frames.len() {
            if frame != 0 && !self.structure().is_operator(frame) {
                continue;
            }
            let own = self.structure().multiplicity_factors(frame).pop().filter(|factor| matches!(factor.receiver, InstanceReceiver::Frame(at) if at == frame));
            let Some(own) = own else { continue };
            if let Some(count) = self.lower_count(scope, &own) {
                self.judge_count(scope, &mut statements, frame, count);
            }
        }
        statements
    }

    /// Appends to `out` the judgement of `count`, the count of the module of the frame `frame`.
    fn judge_count(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, frame: usize, count: LoweredExpr) {
        let Some(origin) = self.origin_of(count) else { return };
        let local = self.digital().store_local(scope, out, "multiplicity".to_string(), count);
        let read = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
        let zero = self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, origin.clone());
        let largest = self.emit(Expression::Real(IrReal::new(f64::MAX)), ValueType::F64, origin.clone());
        let positive = self.emit(Expression::Binary { operator: BinaryOp::GreaterThan, left: read, right: zero }, ValueType::Bool, origin.clone());
        let finite = self.emit(Expression::Binary { operator: BinaryOp::LessEqual, left: read, right: largest }, ValueType::Bool, origin.clone());
        let counts = self.emit(Expression::Binary { operator: BinaryOp::And, left: positive, right: finite }, ValueType::Bool, origin.clone());
        let held = &self.state.structure.frames[frame];
        let of = if frame == 0 { String::new() } else { format!(" of `{}`", held.prefix.trim_end_matches('.')) };
        let text = self.state.builder.text(&format!("the `count` of `InstanceMultiplicity`{of} is not finite and positive (§8.5.6)"));
        let message = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
        let refused = self.values().emit_panic(message, None, &ValueType::Unit, origin.clone());
        let accepted = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let judged = self.emit(Expression::If { condition: counts, then: accepted, otherwise: refused }, ValueType::Unit, origin);
        out.push(self.statement(Statement::Expression(judged)));
    }

    /// The instance `receiver` names inside a `count`: its `self`, or a parameter `self` was given to.
    pub(in crate::elaboration) fn instance_receiver(&self, scope: &ElaboratorScope, receiver: BodyExpressionId) -> Option<InstanceReceiver> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.state.design.inside_parentheses(receiver)).kind else { return None };
        let Some(PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        scope.values.receivers.get(&named).copied()
    }
}
