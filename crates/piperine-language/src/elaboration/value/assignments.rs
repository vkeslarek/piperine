//! A `let` assigned after its declaration, read where code stands alone (a `ddx` value, a `ddt` state, a `noise` density,
//! a `delay` input): such code reads a block-local `let` as the expression that bound it (`ValueScope::let_sources`), which
//! is stale once the `let` is assigned. An assignment written straight-line (no `if`, `match` or loop around it) leaves the
//! `let` holding a value that is lowered there, where the assignment stands, so every later read sees it; any other
//! assignment leaves the `let` unreadable there, which is refused when read (§14.2.3).

use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr};

use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BinaryOperator, BodyExpressionId, BodyExpressionKind, DeclarationId, PomResolution};

impl ValueLowering<'_, '_, '_> {
    /// Notes the assignment `target op= value` (`op` is `None` for `=`) of the expression `assignment`: the `let` it
    /// assigns holds a new value where code stands alone, or none. `through_method` is an assignment that calls the
    /// operator of a library type.
    pub(super) fn note_assignment(&mut self, scope: &mut ElaboratorScope, target: BodyExpressionId, operator: Option<BinaryOperator>, value: BodyExpressionId, through_method: bool) {
        let Some((binding, whole)) = self.assigned_binding(target) else { return };
        if !scope.values.let_sources.contains_key(&binding) {
            return;
        }
        scope.analog.limit_results.remove(&binding);
        let readable = whole && !through_method && scope.values.loops.is_empty() && scope.analog.nesting == 0 && (scope.values.decisions == 0 || !scope.analog.guards.is_empty());
        match readable.then(|| self.assigned_value(scope, binding, target, operator, value)).flatten() {
            Some(held) => {
                scope.values.assigned_values.insert(binding, held);
                scope.values.unreadable.remove(&binding);
            }
            None => {
                scope.values.assigned_values.remove(&binding);
                scope.values.unreadable.insert(binding);
            }
        }
    }

    /// The binding the place `target` is rooted at, and whether the place is that binding itself (no field or element).
    fn assigned_binding(&self, target: BodyExpressionId) -> Option<(DeclarationId, bool)> {
        let mut at = self.peel_parentheses(target);
        let mut whole = true;
        loop {
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Field { expression: base, .. } | BodyExpressionKind::Index { expression: base, .. } => {
                    at = self.peel_parentheses(*base);
                    whole = false;
                }
                BodyExpressionKind::Path(path) => {
                    return match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution)? {
                        PomResolution::Declaration(binding) => Some((binding, whole)),
                        _ => None,
                    };
                }
                _ => return None,
            }
        }
    }

    /// The value the assigned `let` holds after `target op= value`, lowered where no local is readable and where a `limit`
    /// is its argument (§14.7.4); under the condition of an `if` or `match` arm it is the new value where the condition
    /// holds and the value held before where it does not. `None` when that lowering is refused (what it reported is taken
    /// back: the assignment itself is lowered where it stands and reports what is wrong with it).
    fn assigned_value(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, target: BodyExpressionId, operator: Option<BinaryOperator>, value: BodyExpressionId) -> Option<LoweredExpr> {
        let reported = self.state.diagnostics.len();
        let mut standalone = AnalogLowering::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.differentiated = true;
        standalone.analog.value_input = true;
        let held = self.held_value(&mut standalone, binding, target, operator, value).and_then(|assigned| self.under_arms(scope, &mut standalone, binding, target, assigned));
        if held.is_none() || !standalone.values.locals.is_empty() {
            self.state.diagnostics.truncate(reported);
            return None;
        }
        scope.adopt_standalone(&mut standalone);
        held
    }

    /// `assigned` where the arms the assignment sits in hold, the value `target` held before where they do not; `assigned`
    /// itself for an assignment under no arm.
    fn under_arms(&mut self, scope: &ElaboratorScope, standalone: &mut ElaboratorScope, binding: DeclarationId, target: BodyExpressionId, assigned: LoweredExpr) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(target).span;
        let Some(condition) = self.analog().standalone_guard(scope, span, "an assignment")? else { return Some(assigned) };
        let before = self.value_before(standalone, binding)?;
        let value_type = self.type_of(assigned);
        let origin = self.expression_origin(target);
        Some(self.emit(Expression::If { condition, then: assigned, otherwise: before }, value_type, origin))
    }

    /// The value the `let` `binding` holds before the assignment being noted, lowered in `standalone`: the value the
    /// assignments before it left, or its source expression.
    fn value_before(&mut self, standalone: &mut ElaboratorScope, binding: DeclarationId) -> Option<LoweredExpr> {
        if let Some(held) = standalone.values.assigned_values.get(&binding).copied() {
            return Some(held);
        }
        let source = standalone.values.let_sources.get(&binding).copied()?;
        self.lower_expression(standalone, source)
    }

    /// `value`, or the operator applied to the value `target` holds and `value`, lowered in `standalone`.
    fn held_value(&mut self, standalone: &mut ElaboratorScope, binding: DeclarationId, target: BodyExpressionId, operator: Option<BinaryOperator>, value: BodyExpressionId) -> Option<LoweredExpr> {
        let right = self.lower_expression(standalone, value)?;
        let Some(operator) = operator else { return Some(right) };
        let left = self.value_before(standalone, binding)?;
        let value_type = self.type_of(left);
        let origin = self.expression_origin(target);
        Some(self.emit(Expression::Binary { operator: Self::binary_op(operator), left, right }, value_type, origin))
    }
}
