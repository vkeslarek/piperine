//! The argument a reference parameter of an inlined call is bound to (part I §3.1.6, `digital/references.rs`).

use super::FunctionLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, PomResolution};

impl FunctionLowering<'_, '_, '_> {
    /// What the reference parameter of a call is bound to for the argument `arg`: the argument itself (a name in the frame of
    /// the call), or, when it names a reference parameter of the function being inlined, what that one is bound to. A call that
    /// returns its own argument stands for that argument.
    pub(in crate::elaboration) fn handle_argument_target(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> BodyExpressionId {
        let arg = self.named_place(scope, arg);
        let arg = self.digital().returned_argument(arg).unwrap_or(arg);
        if let BodyExpressionKind::Path(path) = &self.state.design.expression_node(arg).kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution)
            && let Some(bound) = scope.digital.handles.get(&decl)
        {
            return *bound;
        }
        arg
    }
}
