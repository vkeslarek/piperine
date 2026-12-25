//! The order the arguments of a call run in (§3.2.17): the order written, named ones included. The lowering of a call reads its
//! arguments in the order of the parameters, so where the two differ and an argument has an effect, each is held in a local first,
//! in the order written, and the call reads the locals. A call whose arguments have no effect is lowered as it stands.

use piperine_ir::{ExpressionId as LoweredExpr, StatementId as LoweredStmt};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::ValueLowering;
use crate::elaboration::value::operand_exits::ExitArms;
use crate::pom::{BinaryOperator, BodyExpressionId, BodyExpressionKind, BodyWalk};
use crate::types::{Callee, CalleeMethod, RecordArgument};

impl ValueLowering<'_, '_, '_> {
    /// Whether the arguments of the call `call` must be held before it is lowered: one is written before an argument of an earlier
    /// parameter, one has an effect, and one is not held yet. A placement is structure, which no order runs; an argument that leaves
    /// the code is ordered by its exit (`operand_exits.rs`); a scope that holds no locals assigns none.
    pub(in crate::elaboration) fn reorders_arguments(&self, scope: &ElaboratorScope, call: BodyExpressionId) -> bool {
        if scope.digital.no_locals || matches!(self.state.types.callee(call), Some(Callee::Module(_))) {
            return false;
        }
        let written = self.state.design.written_arguments(call);
        let walk = BodyWalk::new(self.state.design);
        if written.iter().all(|value| scope.values.held.contains_key(&self.state.design.inside_parentheses(*value))) || written.iter().any(|value| walk.leaves(*value)) {
            return false;
        }
        let positions = self.parameter_positions(call, &written);
        positions.windows(2).any(|pair| pair[0] > pair[1]) && written.iter().any(|value| self.has_effect(*value))
    }

    /// The position of the parameter, or of the field of a named variadic after them (§3.2.12), that each of `written` binds.
    fn parameter_positions(&self, call: BodyExpressionId, written: &[BodyExpressionId]) -> Vec<usize> {
        let slots = self.state.types.binding(call).unwrap_or_default();
        let fields = self.state.types.record_arguments(call).unwrap_or_default();
        let position = |value: &BodyExpressionId| {
            let parameter = slots.iter().position(|slot| *slot == Some(*value));
            parameter.or_else(|| fields.iter().position(|field| matches!(field, RecordArgument::Field { value: given, .. } if given == value)).map(|field| slots.len() + field))
        };
        written.iter().filter_map(position).collect()
    }

    /// Whether running `argument` may write a place or a record, or fault in code of its own: it holds an assignment, a block or a
    /// choice (whose statements may), or a call of a function.
    pub(super) fn has_effect(&self, argument: BodyExpressionId) -> bool {
        let mut inside = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(argument, &mut inside);
        inside.into_iter().any(|expression| match self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Assign { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } => true,
            BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::MethodCall { .. } => true,
            BodyExpressionKind::Call { .. } => !matches!(self.state.types.callee(expression), Some(Callee::Core(_))),
            // an operator that runs a written `impl`
            _ => self.state.types.callee(expression).is_some(),
        })
    }

    /// Whether running `expression` does nothing but give its value: it writes nothing, runs no code of its own, cannot leave
    /// the code around it (`return`, `break`, `?`) and cannot fault (an index, a division). Only such an expression may run
    /// later than it is written, or not at all.
    pub(super) fn only_gives_its_value(&mut self, expression: BodyExpressionId) -> bool {
        let mut inside = Vec::new();
        let design = self.state.design;
        BodyWalk::new(design).descendants_depth_first(expression, &mut inside);
        inside.into_iter().all(|at| match design.expression_node(at).kind {
            BodyExpressionKind::Binary { op: BinaryOperator::Div | BinaryOperator::Rem, .. } => false,
            BodyExpressionKind::Literal(_) | BodyExpressionKind::Path(_) | BodyExpressionKind::Parenthesized(_) | BodyExpressionKind::Field { .. } => true,
            BodyExpressionKind::Unary { .. } | BodyExpressionKind::Binary { .. } | BodyExpressionKind::Cast { .. } => self.state.types.callee(at).is_none(),
            BodyExpressionKind::Tuple(_) | BodyExpressionKind::Array(_) | BodyExpressionKind::Range { .. } => true,
            BodyExpressionKind::MethodCall { .. } => self.state.constants.called_row(at) == Some(CalleeMethod::ArrayLen),
            _ => false,
        })
    }

    /// Holds the operands of the call `call`, its receiver first and its arguments in the order written, their `let`s appended to
    /// `out`. `Some(false)` when an exit decided at elaboration was met, `None` after a diagnostic.
    pub(in crate::elaboration) fn hold_written_arguments(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, arms: &mut ExitArms, call: BodyExpressionId) -> Option<bool> {
        for operand in BodyWalk::new(self.state.design).operands(call) {
            if scope.values.held.contains_key(&operand) {
                continue;
            }
            if !self.settle_operands(scope, out, arms, operand)? || !self.hold_operand(scope, out, arms, operand)? {
                return Some(false);
            }
        }
        Some(true)
    }

    /// The call `call`, whose arguments are not written in the order of the parameters they bind, as a block that runs them in the
    /// order written and then the call. `None` after a diagnostic.
    pub(super) fn lower_in_written_order(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<LoweredExpr> {
        self.lower_once_held(scope, call, |values, scope, statements, arms| values.hold_written_arguments(scope, statements, arms, call))
    }
}
