//! The one effect (Part I §3, P4.2): an expression *emits* when it calls `emit`, directly or through a function, a method or a
//! closure it calls. The stage inference tracks it beside the stage, by the same walk over the same declarations, so a call
//! carries it the way it carries a stage. `emit` may stand in a reaction, in `analog` and in a `fn` (whose callers then
//! carry the effect); written, or reached, in a module body or in a const context it is `E0601` (Appendix B.2.1: the rows
//! whose "Emits" is no), which the judge of the positions (`judge.rs`) asks of each.

use std::collections::BTreeSet;

use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::check::Checker;

use super::inference::{EmitCause, StageTable};
use super::StageLink;

/// The judge of the effect *emits* at a position whose "Emits" is no: it reads what the stage inference found of the
/// expression standing there.
pub(in crate::types) struct EmissionJudge<'c, 'd, 't> {
    /// The check whose positions are judged and whose diagnostics take the findings.
    checker: &'c mut Checker<'d>,
    /// The stages and effects the inference decided.
    table: &'t StageTable,
}

impl<'c, 'd, 't> EmissionJudge<'c, 'd, 't> {
    /// The code of an `emit` out of place.
    pub(in crate::types) const OUT_OF_PLACE: &'static str = "E0601";

    /// A judge over `checker`, after every declaration is typed, reading `table`.
    pub(in crate::types) fn new(checker: &'c mut Checker<'d>, table: &'t StageTable) -> Self {
        EmissionJudge { checker, table }
    }

    /// `E0601` at the call in `root` that emits: the one that writes `emit`, the one that calls the function reaching it, or
    /// the one given (or calling) a function value that reaches it, named with the chain. A closure written there is a
    /// function body (Appendix B.2.1, row 24), which emits only where it is called.
    pub(in crate::types) fn judge_site(&mut self, root: BodyExpressionId) {
        let mut at = root;
        let mut visited = BTreeSet::new();
        while visited.insert(at) {
            match self.table.emission(at) {
                None => return,
                Some(EmitCause::Part(part)) => at = part,
                Some(cause) => return self.report(at, cause),
            }
        }
    }

    /// `E0601` where a call of a function value `root` holds emits, at a position whose reader calls it (the kernel of `convolve`, row 5): at the call
    /// a closure literal writes, else at the value held.
    pub(in crate::types) fn judge_called_content(&mut self, root: BodyExpressionId) {
        let mut at = root;
        let mut visited = BTreeSet::new();
        while visited.insert(at) {
            match self.table.held_emission(at) {
                None => return,
                Some(EmitCause::Body(body)) => return self.judge_site(body),
                Some(EmitCause::Held(part, ..)) => at = part,
                Some(cause) => return self.report(at, cause),
            }
        }
    }

    /// `E0601` at the call `expr`, which emits for `cause`.
    fn report(&mut self, expr: BodyExpressionId, cause: EmitCause) {
        let message = match cause {
            EmitCause::Called(_) => "`emit` is written in a reaction, in `analog` or in a `fn` only (§19 rule 10)".to_string(),
            _ => format!("`emit` is reached through {}, where it may not be written: only a reaction, `analog` and a `fn` may emit (§19 rule 10)", self.chain_text(&self.table.emit_chain(expr))),
        };
        let file = self.checker.file_of_expression(expr);
        let span = self.checker.state.design.expression_node(expr).span;
        self.checker.coded(file, Self::OUT_OF_PLACE, span, message, "`emit` out of place");
    }

    /// The text of a chain of an emission: the functions it is read through, each calling the next, as `` `f` calling `g` ``.
    fn chain_text(&self, chain: &[StageLink]) -> String {
        let names: Vec<String> = chain.iter().filter_map(|link| match link {
            StageLink::Through(declaration) => Some(format!("`{}`", self.declaration_name(*declaration))),
            StageLink::Leaf { .. } => None,
        }).collect();
        if names.is_empty() { "a function value it is given or calls".to_string() } else { names.join(" calling ") }
    }

    /// The name `declaration` is written with, empty for an anonymous one.
    fn declaration_name(&self, declaration: DeclarationId) -> String {
        self.checker.state.design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }
}
