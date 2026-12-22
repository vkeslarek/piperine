//! A `let` assigned after its declaration, read where code stands alone (a `ddx` value, a `ddt` state, a `noise` density,
//! a `delay` input): such code reads a block-local `let` as the expression that bound it (`ValueScope::let_sources`), which
//! is stale once the `let` is assigned. An assignment leaves the `let` holding a value that is lowered where the assignment
//! stands, so every later read sees it:
//!
//! * `y = e` and `y op= e` hold `e` (or the operator applied to the value held before and `e`);
//! * an assignment under the arms of an `if` or `match` holds an `if` of the new and the previous value;
//! * an assignment to a field or an element (`y.f = e`, `y[k] = e`) holds the aggregate with that part replaced, an element at
//!   a run-time index an element-wise `if` over its positions;
//! * an assignment in an unrolled loop (`unroll.rs`) is one assignment per iteration, the loop variable its constant.
//!
//! A `let` bound from a `let` that is assigned later keeps the value it was bound to: its source is read in the environment
//! of its binding (`environment.rs`), so `let d = m * m; m = m * 10.0;` leaves `d` as the `m` of the `let` (§14.2.3,
//! "The unit").
//!
//! A `limit` the value reads is read as its site: the value is the limited value transformed by the assignments, and the
//! derivative is taken through the `limit` (`results.rs`). An assignment whose value cannot be named, because it sits in a loop
//! that stays a loop, leaves the `let` unreadable: the read is refused by name, with the diagnostic the assignment would
//! have been refused with (`E0416` for a loop).

use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BinaryOperator, BodyExpressionId, BodyExpressionKind, DeclarationId, DesignDiagnostic, PomResolution};
use crate::refusal::forms::ValueForm;

/// How one assignment is written: the place it assigns, the operator of `op=`, the value, and the function of the `impl` a
/// library type's `op=` calls.
pub(super) struct AssignmentNote {
    /// The assignment expression.
    pub(super) assignment: BodyExpressionId,
    /// The place assigned.
    pub(super) target: BodyExpressionId,
    /// The operator of `op=`; `None` for `=`.
    pub(super) operator: Option<BinaryOperator>,
    /// The value written.
    pub(super) value: BodyExpressionId,
    /// The function of the `impl` a library type's `op=` calls.
    pub(super) method: Option<DeclarationId>,
}

/// One step of a place below a `let`, as written.
enum WrittenStep {
    /// A field of a struct or a tuple, by position.
    Field(u32),
    /// An element of an array, by the expression that indexes it.
    Index(BodyExpressionId),
}

/// One step of a place below a `let`, lowered where no local is readable.
enum LoweredStep {
    /// A field of a struct or a tuple, by position.
    Field(u32),
    /// An element of an array, by the lowered index.
    Index(LoweredExpr),
}

impl ValueLowering<'_, '_, '_> {
    /// Notes the assignment `note`: the `let` it assigns holds a new value where code stands alone, or is unreadable there.
    pub(super) fn note_assignment(&mut self, scope: &mut ElaboratorScope, note: &AssignmentNote) {
        if scope.values.in_replay {
            return;
        }
        let Some((binding, steps)) = self.assigned_place(scope, note.target) else { return };
        let outcome = self.tracked_value(scope, binding, &steps, note);
        // the result of a `limit` the `let` bound is what it held before: the value after the assignment is read from here on
        scope.analog.limit_results.remove(&binding);
        match outcome {
            Ok(held) => {
                // a value that reads the replay of a loop binds the locals of that replay: it is read only where they may be bound
                match self.replays_read(scope, held) {
                    Some(refusals) => scope.values.replay_held.insert(binding, refusals),
                    None => scope.values.replay_held.remove(&binding),
                };
                scope.values.assigned_values.insert(binding, held);
                scope.values.unreadable.remove(&binding);
            }
            Err(refusals) => {
                // a loop that stays a loop starts from the value held before it (`replays.rs`)
                if scope.values.loops.is_empty() {
                    scope.values.assigned_values.remove(&binding);
                }
                scope.values.unreadable.insert(binding, refusals);
            }
        }
    }

    /// The value the `let` `binding` holds after its assignments, read where code stands alone: where it is differentiated the
    /// value keeps the flow of a branch with no potential contribution a leaf, and anywhere else that flow is the sum of the
    /// contributions to it (`branch_flows.rs`). `None` after a diagnostic.
    pub(super) fn read_assigned_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, span: crate::msl::Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let held = scope.values.assigned_values.get(&binding).copied()?;
        if scope.analog.differentiated {
            return Some(held);
        }
        self.analog().with_held_flows_as_sums(scope, held, span, origin)
    }

    /// Refuses the read of the `let` `binding` that an assignment left unreadable, by the diagnostics of that assignment.
    pub(super) fn refuse_unreadable(&mut self, scope: &ElaboratorScope, binding: DeclarationId) -> Option<LoweredExpr> {
        for refusal in scope.values.unreadable.get(&binding).cloned().unwrap_or_default() {
            if !self.state.diagnostics.contains(&refusal) {
                self.state.diagnostics.push(refusal);
            }
        }
        None
    }

    /// The `let` the place `target` is rooted at and the steps below it; `None` for a place that is no `let` of a path.
    fn assigned_place(&self, scope: &ElaboratorScope, target: BodyExpressionId) -> Option<(DeclarationId, Vec<WrittenStep>)> {
        let mut at = self.peel_parentheses(target);
        let mut steps = Vec::new();
        loop {
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Field { expression: base, name, .. } => {
                    let index = self.field_index(&self.typed(*base)?, &name.text)?;
                    steps.push(WrittenStep::Field(index));
                    at = self.peel_parentheses(*base);
                }
                BodyExpressionKind::Index { expression: base, index } => {
                    steps.push(WrittenStep::Index(*index));
                    at = self.peel_parentheses(*base);
                }
                BodyExpressionKind::Path(path) => {
                    steps.reverse();
                    return match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution)? {
                        PomResolution::Declaration(binding) if scope.values.let_sources.contains_key(&binding) || scope.values.pattern_values.contains_key(&binding) => Some((binding, steps)),
                        _ => None,
                    };
                }
                _ => return None,
            }
        }
    }

    /// The value the `let` `binding` holds after the assignment `note`, or the diagnostics that refuse a read of it.
    fn tracked_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, steps: &[WrittenStep], note: &AssignmentNote) -> Result<LoweredExpr, Vec<DesignDiagnostic>> {
        let span = self.state.design.expression_node(note.target).span;
        let reported = self.state.diagnostics.len();
        if !scope.values.loops.is_empty() {
            // the loop is replayed where it ends, unless it stands in code that holds no local (`replays.rs`)
            if !scope.digital.no_locals {
                let refused = scope.values.unreadable.contains_key(&binding);
                scope.values.loop_assigned.entry(binding).or_insert(refused);
            }
            return Err(self.loop_refusal(scope, binding, span));
        }
        let nameable = scope.analog.nesting == 0 && (scope.values.decisions == 0 || !scope.analog.guards.is_empty());
        if nameable && let Some(held) = self.assigned_value(scope, binding, steps, note) {
            return Ok(held);
        }
        if self.state.diagnostics.len() == reported {
            self.refuse(scope.values.file, span, ValueForm::NameWithNoValueHere);
        }
        Err(self.state.diagnostics.split_off(reported))
    }

    /// The diagnostics a read of `binding` is refused by where code stands alone while a loop that stays a loop assigns it: the
    /// assignment at `span` has no value that can be named (`E0416`).
    fn loop_refusal(&mut self, scope: &ElaboratorScope, binding: DeclarationId, span: crate::msl::Span) -> Vec<DesignDiagnostic> {
        let reported = self.state.diagnostics.len();
        let name = self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let message = format!("`{name}` is assigned in a loop that stays a loop, so its value cannot be named for code that stands alone: give the loop a constant trip count and nothing a `break` leaves (§11 rule 12)");
        self.report(scope.values.file, Diagnostic::new("E0416", message, span, "assigned in a loop that is not unrolled"));
        self.state.diagnostics.split_off(reported)
    }

    /// Before the outermost loop that stays a loop is lowered: every `let` of the block that its body assigns holds, in the
    /// body, a value that changes with the iteration, so code that stands alone there (a `ddx` value, a site input) cannot read
    /// the value it was bound to. Each is refused when read there, by the diagnostics of its first assignment; where the
    /// loop ends, its replay holds what they are (`replays.rs`).
    pub(super) fn refuse_loop_carried_reads(&mut self, scope: &mut ElaboratorScope, body: &crate::pom::BlockNode) {
        if !scope.values.loops.is_empty() {
            return;
        }
        let walk = crate::pom::BodyWalk::new(self.state.design);
        let mut expressions = Vec::new();
        for statement in walk.nested_statements(&body.statements) {
            for own in walk.statement_own_expressions(statement) {
                expressions.push(own);
                walk.descendants_depth_first(own, &mut expressions);
            }
        }
        for expression in expressions {
            let BodyExpressionKind::Assign { left, .. } = self.state.design.expression_node(expression).kind else { continue };
            let Some((binding, _)) = self.assigned_place(scope, left) else { continue };
            let refused = scope.values.unreadable.contains_key(&binding);
            if !scope.digital.no_locals {
                scope.values.loop_assigned.entry(binding).or_insert(refused);
            }
            if !refused {
                let span = self.state.design.expression_node(left).span;
                let refusals = self.loop_refusal(scope, binding, span);
                scope.values.unreadable.insert(binding, refusals);
            }
        }
    }

    /// The value the assigned `let` holds after `note`, lowered where no local is readable and where a `limit` is its
    /// site; under the arms of an `if` or `match` it is the new value where they hold and the value held before where they
    /// do not. `None` after a diagnostic.
    fn assigned_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, steps: &[WrittenStep], note: &AssignmentNote) -> Option<LoweredExpr> {
        let mut standalone = AnalogLowering::standalone_scope(scope);
        standalone.analog.differentiated = true;
        standalone.analog.value_input = true;
        standalone.analog.read_limit_sites = true;
        // the value may read the replay of a loop that ended before it (`replays.rs`), where the code holds locals: the `let`
        // then holds the chain of the statements that assigned it, the loop's replay and this assignment over it
        standalone.values.may_bind_locals = !scope.digital.no_locals;
        // the params of a closure the value holds take the ids after the table's own, which the body declares
        let own = scope.values.locals.len();
        standalone.values.locals = scope.values.locals.clone();
        let held = self.held_value(&mut standalone, binding, steps, note).and_then(|assigned| self.under_arms(scope, &mut standalone, binding, note.target, assigned))?;
        if !self.binds_only_closure_params(held, own..standalone.values.locals.len()) {
            let span = self.state.design.expression_node(note.target).span;
            self.refuse(scope.values.file, span, ValueForm::NameWithNoValueHere);
            return None;
        }
        scope.adopt_standalone(&mut standalone);
        scope.values.locals = standalone.values.locals;
        Some(held)
    }

    /// The diagnostics a read of the lowered `held` is refused by where no local may be bound, when it reads the value a `let`
    /// holds that holds the replay of a loop (`ValueScope::replay_held`), or the value of a `loop` (`ValueScope::loop_values`);
    /// `None` when it reads none.
    fn replays_read(&self, scope: &ElaboratorScope, held: LoweredExpr) -> Option<Vec<DesignDiagnostic>> {
        let mut replays: std::collections::BTreeMap<LoweredExpr, &Vec<DesignDiagnostic>> = scope.values.replay_held.iter().filter_map(|(binding, refusals)| scope.values.assigned_values.get(binding).map(|value| (*value, refusals))).collect();
        replays.extend(scope.values.loop_values.values().map(|held| (held.value, &held.refusals)));
        if replays.is_empty() {
            return None;
        }
        let (mut open, mut seen, mut refusals, mut read) = (vec![held], std::collections::BTreeSet::new(), Vec::new(), false);
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            if let Some(found) = replays.get(&at) {
                read = true;
                refusals.extend(found.iter().cloned());
                continue;
            }
            if let Some(kind) = self.state.builder.expression_kind(at) {
                open.extend(kind.operands());
            }
        }
        read.then_some(refusals)
    }

    /// Whether every local of `added` is a param of a closure the lowered `held` holds: a value that binds any other local
    /// has no value that can be named where code stands alone.
    pub(in crate::elaboration) fn binds_only_closure_params(&self, held: LoweredExpr, added: std::ops::Range<usize>) -> bool {
        if added.is_empty() {
            return true;
        }
        let mut params = std::collections::BTreeSet::new();
        let (mut open, mut seen) = (vec![held], std::collections::BTreeSet::new());
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            let Some(kind) = self.state.builder.expression_kind(at) else { continue };
            if let Expression::Closure { params: bound, .. } = kind {
                params.extend(bound.iter().map(|param| *param as usize));
            }
            open.extend(kind.operands());
        }
        added.into_iter().all(|local| params.contains(&local))
    }

    /// `assigned` where the arms the assignment sits in hold, the value `binding` held before where they do not; `assigned`
    /// itself for an assignment under no arm.
    fn under_arms(&mut self, scope: &ElaboratorScope, standalone: &mut ElaboratorScope, binding: DeclarationId, target: BodyExpressionId, assigned: LoweredExpr) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(target).span;
        let Some(condition) = self.analog().standalone_guard(scope, span, "an assignment")? else { return Some(assigned) };
        let before = self.value_before(standalone, binding)?;
        let value_type = self.type_of(assigned);
        let origin = self.expression_origin(target);
        Some(self.emit(Expression::If { condition, then: assigned, otherwise: before }, value_type, origin))
    }

    /// The value the `let` `binding` holds before the assignment being noted, lowered in `standalone`: what the assignments
    /// before it left, the `limit` it bound, the part a pattern bound it to, or its source expression.
    pub(in crate::elaboration) fn value_before(&mut self, standalone: &mut ElaboratorScope, binding: DeclarationId) -> Option<LoweredExpr> {
        if let Some(held) = standalone.values.assigned_values.get(&binding).copied() {
            return Some(held);
        }
        if standalone.analog.limit_results.contains_key(&binding) {
            return self.analog().bound_limit_result(standalone, binding);
        }
        // a name a pattern bound holds the part of the value it was bound to
        if let Some(bound) = standalone.values.pattern_values.get(&binding).copied() {
            return Some(bound);
        }
        let source = standalone.values.let_sources.get(&binding).copied()?;
        let entered = standalone.enter_environment_of(binding);
        let lowered = self.lower_expression(standalone, source);
        standalone.restore_environment(entered);
        lowered
    }

    /// The whole `let` after the assignment: its value before with the part `steps` name replaced by the value written.
    fn held_value(&mut self, standalone: &mut ElaboratorScope, binding: DeclarationId, steps: &[WrittenStep], note: &AssignmentNote) -> Option<LoweredExpr> {
        // `y = e` holds `e` alone: the value before is read only where a part or an operator keeps some of it, so it binds no
        // local the value does not hold (the params of a closure it was bound to)
        if steps.is_empty() && note.operator.is_none() && note.method.is_none() {
            return self.lower_expression(standalone, note.value);
        }
        let before = self.value_before(standalone, binding)?;
        let steps = self.lowered_steps(standalone, steps)?;
        let origin = self.expression_origin(note.target);
        let written = match note.method {
            Some(function) => self.lower_method_call(standalone, note.assignment, function, note.target, &[note.value], origin.clone())?,
            None => {
                let right = self.lower_expression(standalone, note.value)?;
                match note.operator {
                    None => right,
                    Some(operator) => {
                        let current = self.part_of(before, &steps, &origin)?;
                        let value_type = self.type_of(current);
                        self.emit(Expression::Binary { operator: Self::binary_op(operator), left: current, right }, value_type, origin.clone())
                    }
                }
            }
        };
        self.replaced(before, &steps, written, &origin)
    }

    /// The steps of a place with their indexes lowered in `standalone`.
    fn lowered_steps(&mut self, standalone: &mut ElaboratorScope, steps: &[WrittenStep]) -> Option<Vec<LoweredStep>> {
        let mut lowered = Vec::new();
        for step in steps {
            lowered.push(match step {
                WrittenStep::Field(index) => LoweredStep::Field(*index),
                WrittenStep::Index(index) => LoweredStep::Index(self.lower_expression(standalone, *index)?),
            });
        }
        Some(lowered)
    }

    /// The type of the part of a value of type `ty` that `step` names.
    fn step_type(&self, ty: &ValueType, step: &LoweredStep) -> Option<ValueType> {
        match (ty, step) {
            (ValueType::Array(element, _), LoweredStep::Index(_)) => Some((**element).clone()),
            (ValueType::Tuple(parts), LoweredStep::Field(index)) => parts.get(*index as usize).cloned(),
            (ValueType::Struct(id), LoweredStep::Field(index)) => self.state.values.type_arena.field_types(*id).get(*index as usize).cloned(),
            _ => None,
        }
    }

    /// The part of `whole` that `steps` name.
    fn part_of(&mut self, whole: LoweredExpr, steps: &[LoweredStep], origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut part = whole;
        for step in steps {
            let value_type = self.step_type(&self.type_of(part), step)?;
            part = match step {
                LoweredStep::Field(index) => self.emit(Expression::Field { expression: part, index: *index }, value_type, origin.clone()),
                LoweredStep::Index(index) => self.emit(Expression::Index { expression: part, index: *index }, value_type, origin.clone()),
            };
        }
        Some(part)
    }

    /// `old` with the part `steps` name replaced by `written`: a struct, a tuple or an array rebuilt part by part.
    fn replaced(&mut self, old: LoweredExpr, steps: &[LoweredStep], written: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some((first, rest)) = steps.split_first() else { return Some(written) };
        let whole_type = self.type_of(old);
        match (first, &whole_type) {
            (LoweredStep::Field(index), ValueType::Tuple(parts)) => {
                let fields = self.rebuilt_fields(old, (parts.len() as u32, *index), (rest, written), origin)?;
                Some(self.emit(Expression::Tuple(fields), whole_type.clone(), origin.clone()))
            }
            (LoweredStep::Field(index), ValueType::Struct(id)) => {
                let count = self.state.values.type_arena.field_types(*id).len() as u32;
                let fields = self.rebuilt_fields(old, (count, *index), (rest, written), origin)?;
                Some(self.emit(Expression::StructOf { value_type: *id, fields }, whole_type.clone(), origin.clone()))
            }
            (LoweredStep::Index(index), ValueType::Array(element, length)) => {
                let elements = self.rebuilt_elements(old, (*index, (**element).clone(), *length), (rest, written), origin)?;
                Some(self.emit(Expression::Array(elements), whole_type.clone(), origin.clone()))
            }
            _ => None,
        }
    }

    /// The fields of the struct or tuple `old` of `count` fields, field `changed` replaced through `rest` by `written`.
    fn rebuilt_fields(&mut self, old: LoweredExpr, (count, changed): (u32, u32), (rest, written): (&[LoweredStep], LoweredExpr), origin: &IrOrigin) -> Option<Vec<LoweredExpr>> {
        let mut fields = Vec::new();
        for position in 0..count {
            let value_type = self.step_type(&self.type_of(old), &LoweredStep::Field(position))?;
            let field = self.emit(Expression::Field { expression: old, index: position }, value_type, origin.clone());
            fields.push(if position == changed { self.replaced(field, rest, written, origin)? } else { field });
        }
        Some(fields)
    }

    /// The elements of the array `old`, the one at `index` replaced through `rest` by `written`: the one position of a
    /// constant index, every position guarded by `index == position` for any other.
    fn rebuilt_elements(&mut self, old: LoweredExpr, (index, element, length): (LoweredExpr, ValueType, u64), (rest, written): (&[LoweredStep], LoweredExpr), origin: &IrOrigin) -> Option<Vec<LoweredExpr>> {
        let constant = match self.state.builder.expression_kind(index) {
            Some(Expression::Integer(position)) => Some(*position),
            _ => None,
        };
        let index_type = self.type_of(index);
        let mut elements = Vec::new();
        for position in 0..length {
            let at = self.emit(Expression::Integer(position as i128), index_type.clone(), origin.clone());
            let kept = self.emit(Expression::Index { expression: old, index: at }, element.clone(), origin.clone());
            let changed = self.replaced(kept, rest, written, origin)?;
            elements.push(match constant {
                Some(wanted) if wanted == position as i128 => changed,
                Some(_) => kept,
                None => {
                    let condition = self.emit(Expression::Binary { operator: BinaryOp::Eq, left: index, right: at }, ValueType::Bool, origin.clone());
                    self.emit(Expression::If { condition, then: changed, otherwise: kept }, element.clone(), origin.clone())
                }
            });
        }
        Some(elements)
    }
}
