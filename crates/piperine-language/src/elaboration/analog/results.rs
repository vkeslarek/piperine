//! The result of a `limit` read where code stands alone (§14.2, §14.7): a `limit` call is one site and one `Limit` node,
//! read by every expression that names its result. A `ddx` value, and the value a `let` holds after an assignment
//! (`value/assignments.rs`), read that node. Its argument may read the locals of the `analog` block, which a derivative
//! cannot (§14 rule 9): the argument is lowered again where no local is readable, once per node, and `ddx` takes the
//! derivative of that in place of the argument (`Differentiation::with_limit_arguments`).

use super::AnalogLowering;
use piperine_ir::ExpressionId as LoweredExpr;

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId};

impl AnalogLowering<'_, '_, '_> {
    /// The `Limit` node the `let` `decl` binds, read inside a `ddx` value, with the expression its derivative is taken of
    /// recorded; `None` after a diagnostic.
    pub(in crate::elaboration) fn bound_limit_result(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId) -> Option<LoweredExpr> {
        let node = scope.analog.limit_results.get(&decl).copied()?;
        let call = self.peel_parentheses(*scope.values.let_sources.get(&decl)?);
        // the argument of the `limit` is read as it stood where the `let` was bound
        let entered = scope.enter_environment_of(decl);
        let read = self.limit_site_read(scope, node, call);
        scope.restore_environment(entered);
        read
    }

    /// The `Limit` node `node` of the `limit` call `call`, with the expression its derivative is taken of recorded;
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn limit_site_read(&mut self, scope: &mut ElaboratorScope, node: LoweredExpr, call: BodyExpressionId) -> Option<LoweredExpr> {
        if !self.state.analog.limit_tangents.contains_key(&node) {
            let argument = self.limit_argument(call)?;
            let mut standalone = Self::standalone_scope(scope);
            // read at a solution the argument holds no site of its own: a `limit` nested in it is its argument there (§14.7.4)
            standalone.analog.at_solution = true;
            standalone.analog.differentiated = true;
            standalone.analog.value_input = true;
            let tangent = self.values().lower_expression(&mut standalone, argument)?;
            scope.adopt_standalone(&mut standalone);
            self.state.analog.limit_tangents.insert(node, tangent);
        }
        Some(node)
    }

    /// The first argument of the `limit` call `call`.
    fn limit_argument(&self, call: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Call { arguments, .. } = &self.state.design.expression_node(call).kind else { return None };
        let written: Vec<BodyExpressionId> = arguments.iter().map(|argument| argument.value).collect();
        self.bound_arguments(call, &written).first().copied()
    }
}
