//! The one effect (Part I §3, P4.2): an expression *emits* when it calls `emit`, directly or through a function, a method or a
//! closure it calls. The stage inference tracks it beside the stage, by the same walk over the same declarations, so a call
//! carries it the way it carries a stage. `emit` may stand in a reaction, in `analog` and in a `fn` (whose callers then
//! carry the effect); written, or reached, in a module body or in a const context it is `E0601` (Appendix B.2.1: the rows
//! whose "Emits" is no).

use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::check::Checker;

use super::inference::{EmitCause, StageInference};
use super::StageLink;

/// The judge of the effect *emits*: it reads what the stage inference found of the calls written where `emit` may not stand.
pub(in crate::types) struct EmissionJudge<'c, 'd> {
    /// The check whose calls are judged and whose diagnostics take the findings.
    checker: &'c mut Checker<'d>,
}

impl<'c, 'd> EmissionJudge<'c, 'd> {
    /// A judge over `checker`, after every declaration is typed.
    pub(in crate::types) fn new(checker: &'c mut Checker<'d>) -> Self {
        EmissionJudge { checker }
    }

    /// `E0601` for every call written outside a reaction, `analog` and a `fn` that emits: the one that writes `emit`, or the
    /// one that calls the function reaching it, named with the chain. A call that emits only because a part of it does is
    /// reported at that part.
    pub(in crate::types) fn judge(&mut self) {
        let written: Vec<BodyExpressionId> = self.checker.state.values.calls_outside_emission().collect();
        if written.is_empty() {
            return;
        }
        let state = &self.checker.state;
        let table = StageInference::new(state.design, &state.result, state.analog.bindings()).of_every(written.iter().copied());
        for expr in written {
            let Some(cause) = table.emission(expr).filter(|cause| !matches!(cause, EmitCause::Part(_))) else { continue };
            let message = match cause {
                EmitCause::Called(_) => "`emit` is written in a reaction, in `analog` or in a `fn` only (§19 rule 10)".to_string(),
                _ => format!("`emit` is reached through {}, where it may not be written: only a reaction, `analog` and a `fn` may emit (§19 rule 10)", self.chain_text(&table.emit_chain(expr))),
            };
            let file = self.checker.file_of_expression(expr);
            let span = self.checker.state.design.expression_node(expr).span;
            self.checker.coded(file, "E0601", span, message, "`emit` out of place");
        }
    }

    /// The text of a chain of an emission: the functions it is read through, each calling the next, as `` `f` calling `g` ``.
    fn chain_text(&self, chain: &[StageLink]) -> String {
        let names: Vec<String> = chain.iter().filter_map(|link| match link {
            StageLink::Through(declaration) => Some(format!("`{}`", self.declaration_name(*declaration))),
            StageLink::Leaf { .. } => None,
        }).collect();
        names.join(" calling ")
    }

    /// The name `declaration` is written with, empty for an anonymous one.
    fn declaration_name(&self, declaration: DeclarationId) -> String {
        self.checker.state.design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }
}
