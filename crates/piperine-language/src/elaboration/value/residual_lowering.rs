//! The value lowering as the lowering of the evaluator's residual mode (`Evaluator::residual`, P3.3): every expression of value
//! code is lowered through the evaluator, which decides by the position the code stands in whether the expression is its
//! known value or the expression as written. Value code stands in rows of T1 that admit a stage later than `const` (a
//! definition, a body `let`, a reaction, the `analog` block, a function body), so it is lowered as written, and no value the
//! elaborator could compute takes its place.

use piperine_ir::{ExpressionId as LoweredExpr, ValueType};

use super::ValueLowering;
use crate::elaboration::constants::{ConstEval, ConstFault, ConstTree};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::evaluation::{EvaluationEnvironment, KnownValue, ResidualLowering};
use crate::pom::BodyExpressionId;
use crate::refusal::forms::ValueForm;
use crate::types::PositionRow;

/// The value lowering of one scope, as the evaluator writes a residual through it.
pub(super) struct ResidualValueLowering<'l, 'e, 'd, 't> {
    /// The lowering that writes the IR.
    lowering: &'l mut ValueLowering<'e, 'd, 't>,
    /// The scope the expression stands in.
    scope: &'l mut ElaboratorScope,
}

impl<'l, 'e, 'd, 't> ResidualValueLowering<'l, 'e, 'd, 't> {
    /// The residual lowering of `lowering` in `scope`.
    pub(super) fn new(lowering: &'l mut ValueLowering<'e, 'd, 't>, scope: &'l mut ElaboratorScope) -> Self {
        ResidualValueLowering { lowering, scope }
    }
}

impl<'d, 't> ResidualLowering<'d, 't> for ResidualValueLowering<'_, '_, 'd, 't> {
    /// The run's one engine.
    fn engine(&mut self) -> &mut ConstEval<'d, 't> {
        &mut self.lowering.state.constants
    }

    /// The params of the scope's frame and the indexes of the loops unrolled around it, under the generic arguments of the
    /// instance being lowered.
    fn environment(&mut self) -> EvaluationEnvironment {
        let substitution = self.lowering.state.constants.substitution().clone();
        EvaluationEnvironment::with_bindings(self.lowering.scope_bindings(self.scope)).substituted(substitution)
    }

    /// The expression lowered form by form.
    fn as_written(&mut self, expression: BodyExpressionId) -> Option<LoweredExpr> {
        self.lowering.lower_expression_as_written(self.scope, expression)
    }

    /// The value as the IR expression of the expression's type.
    fn known(&mut self, expression: BodyExpressionId, value: &KnownValue) -> Option<LoweredExpr> {
        let origin = self.lowering.expression_origin(expression);
        let Some(ty) = self.lowering.typed(expression).and_then(|ty| self.lowering.value_type(&ty)) else {
            let span = self.lowering.state.design.expression_node(expression).span;
            self.lowering.refuse(self.scope.values.file, span, ValueForm::ExpressionTypeCheckerGaveNoValueType);
            return None;
        };
        match value.tree() {
            ConstTree::Scalar(scalar) => Some(self.lowering.constant_expression(*scalar, ty, origin)),
            tree => self.lowering.tree_expression(tree, &ty as &ValueType, &origin),
        }
    }

    /// The fault, with the code of the position, named by its words.
    fn fault(&mut self, fault: &ConstFault, position: &PositionRow) {
        self.lowering.const_fault(fault, position.position);
    }
}
