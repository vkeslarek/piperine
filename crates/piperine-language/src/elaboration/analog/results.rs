//! The result of a `limit` read where code stands alone (§14.2, §14.7): a `limit` call is one site and one `Limit` node,
//! read by every expression that names its result. A `ddx` value, and the value a `let` holds after an assignment
//! (`value/assignments.rs`), read that node. The potential of its branch, when the branch ends at an explicit node, may read the
//! locals of the `analog` block, which a derivative cannot (§14 rule 9): it is lowered again where no local is readable, once per
//! node, and `ddx` takes the derivative of that in its place (`Differentiation::with_limit_arguments`).

use super::AnalogLowering;
use piperine_ir::ExpressionId as LoweredExpr;

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::DeclarationId;

impl AnalogLowering<'_, '_, '_> {
    /// The `Limit` node the `let` `decl` binds, read inside a `ddx` value, with the expression its derivative is taken of
    /// recorded; `None` after a diagnostic.
    pub(in crate::elaboration) fn bound_limit_result(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId) -> Option<LoweredExpr> {
        let node = scope.analog.limit_results.get(&decl).copied()?;
        // the potential is read as it stood where the `let` was bound
        let entered = scope.enter_environment_of(decl);
        let read = self.limit_site_read(scope, node);
        scope.restore_environment(entered);
        read
    }

    /// The `Limit` node `node`, with the expression its derivative is taken of, the potential of its branch, recorded;
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn limit_site_read(&mut self, scope: &mut ElaboratorScope, node: LoweredExpr) -> Option<LoweredExpr> {
        if !self.state.analog.limit_tangents.contains_key(&node) {
            let Some(branch) = self.state.analog.limited_branches.get(&node).cloned() else {
                self.internal_error("a `limit` was read that no site made");
                return None;
            };
            let mut standalone = Self::standalone_scope(scope);
            // read at a solution the potential holds no site of its own: a `limit` an explicit node reads is its potential there (§14.7.4)
            standalone.analog.at_solution = true;
            standalone.analog.differentiated = true;
            standalone.analog.value_input = true;
            let tangent = self.branch_potential(&mut standalone, branch.call, branch.operands)?;
            scope.adopt_standalone(&mut standalone);
            self.state.analog.limit_tangents.insert(node, tangent);
        }
        Some(node)
    }
}
