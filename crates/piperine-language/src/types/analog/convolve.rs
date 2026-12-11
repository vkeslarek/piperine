//! The content of a `convolve` (Part IV §14.14.1): the `second_integral`, the `steady` and the `response` describe the kernel
//! once per analysis (ABI §7.3, condition 4), so each is judged by what it reads: a probe, a function of `std::core::solve`,
//! or a `let`, a function or a placement that reads one is later than `analysis`, and the argument is `E0458`. The judgement
//! is the checker's continuity (`continuity.rs`), which follows a name to the expression that gave it its value.

use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, BodyWalk, CallClass, DeclarationId, DeclarationKind};

use super::AnalogTyping;

/// The arguments of a `convolve` whose content is judged, with the words that name each in the message.
const JUDGED: [(&str, &str, &str); 3] = [
    ("second_integral", "`second_integral`", "its own argument, params and constants"),
    ("steady", "`steady`", "params and constants"),
    ("response", "`response`", "its own argument, params and constants"),
];

impl AnalogTyping<'_, '_> {
    /// Judges the content of the `second_integral`, the `steady` and the `response` among the `args` of the `convolve`
    /// call `call`: `E0458` at an argument that reads what varies during an analysis. A probe written in a closure is
    /// `E0450` already (§14.1), and is not reported twice.
    pub(in crate::types) fn convolution_content(&mut self, call: BodyExpressionId, args: &[BodyArgument]) {
        let file = self.file_of_expression(call);
        let module = self.module_name_of(call);
        for (position, (name, what, writing)) in JUDGED.iter().enumerate() {
            let Some(argument) = Self::argument_named(args, name, position + 1) else { continue };
            if self.probe_in_closure(argument) || !self.continuous(argument) {
                continue;
            }
            let message = format!("the {what} of `convolve` in module `{module}` reads what is not constant during an analysis (§14.14.1): write it over {writing}");
            let span = self.state.design.expression_node(argument).span;
            self.coded(file, "E0458", span, message, "reads what varies during an analysis");
        }
    }

    /// The argument written under `name`, or the one at `position` when none is named.
    fn argument_named(args: &[BodyArgument], name: &str, position: usize) -> Option<BodyExpressionId> {
        let named = args.iter().find(|argument| argument.name.as_ref().is_some_and(|written| written.text == name));
        named.or_else(|| args.get(position).filter(|argument| argument.name.is_none())).map(|argument| argument.value)
    }

    /// Whether `argument` is a closure that writes a probe: `E0450` reports it, and it is no content to judge.
    fn probe_in_closure(&self, argument: BodyExpressionId) -> bool {
        if !matches!(self.state.design.expression_node(argument).kind, BodyExpressionKind::Closure { .. }) {
            return false;
        }
        let mut below = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(argument, &mut below);
        below.iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Call { class: CallClass::Probe, .. }))
    }

    /// The name of the module whose `analog` block or body writes `expr`.
    fn module_name_of(&self, expr: BodyExpressionId) -> String {
        let mut at: DeclarationId = self.state.design.expression_node(expr).owner;
        loop {
            let data = self.state.design.declaration_data(at);
            match &data.kind {
                DeclarationKind::Module(_) => return data.name.as_ref().map_or_else(String::new, |name| name.text.clone()),
                DeclarationKind::Behavior(behavior) => match behavior.module {
                    Some(module) => at = module,
                    None => return String::new(),
                },
                _ => match data.parent {
                    Some(parent) => at = parent,
                    None => return String::new(),
                },
            }
        }
    }
}

