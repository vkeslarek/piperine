//! The input of a `last_accepted` (Part IV §14.15.1): a value input of stage at most `continuous`, so a call whose
//! declaration names the stage `linearized` (`#[stage(linearized)]`) in it is `E0450`: the solver evaluates the input at
//! every accepted solution, where nothing is linearized.

use crate::pom::{BodyArgument, BodyExpressionKind, BodyWalk, PomResolution};
use crate::types::Stage;

use super::AnalogTyping;

impl AnalogTyping<'_, '_> {
    /// Judges the input among the `args` of the `last_accepted` call: `E0450` at each call of a `linearized` item in it.
    pub(in crate::types) fn last_accepted_input(&mut self, call: crate::pom::BodyExpressionId, args: &[BodyArgument]) {
        let Some(input) = args.first().map(|argument| argument.value) else { return };
        let file = self.file_of_expression(call);
        let mut below = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(input, &mut below);
        for expr in below {
            let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(expr).kind else { continue };
            let BodyExpressionKind::Path(path) = &self.state.design.expression_node(*callee).kind else { continue };
            let Some(PomResolution::Declaration(item)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { continue };
            if Stage::declared_by(self.state.design, item) != Some(Stage::Linearized) {
                continue;
            }
            let span = self.state.design.expression_node(expr).span;
            let message = "the input of `last_accepted` is of stage `linearized` (§14.15.1): it is evaluated at every accepted solution, where nothing is linearized".to_string();
            self.coded(file, "E0450", span, message, "a `linearized` input");
        }
    }
}
