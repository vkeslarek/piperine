//! [`InputBindings`]: the `let`s `terms_block` binds the inputs of its sites with (a derivative's state, a delay's input,
//! time and bound, the input of a convolution or of a last-accepted site), one per input, under the name its term writes.
//!
//! An input that reads no local of the body is bound first, before the block and outside every condition. One that reads a
//! local is bound after the block: the elaborator binds what the call reads to a top-level local where the call stands, so
//! the value is computed once, in the block, and every condition around the call is behind it (§14 rule 9).

use std::collections::BTreeSet;

use piperine_ir::{ExpressionId, Local};
use piperine_plan::{PlanMode, PlanSource};

use crate::TranspileError;

use super::AnalogPrinter;

/// The bindings of the inputs of a body's sites: their lines, and the reads they use.
#[derive(Debug, Default)]
pub struct InputBindings {
    /// The `let`s of the inputs that read no local, in site order.
    pub lines: Vec<String>,
    /// The `let`s of the inputs that read a local of the block, in site order.
    pub after_block: Vec<String>,
    /// The reads the bindings use, those of the locals they read aside.
    pub sources: BTreeSet<PlanSource>,
}

impl InputBindings {
    /// Binds the input `e` of a site to the variable `name`; the input reads `own`, the site's table of locals, when it has
    /// one, else the locals of the body.
    pub fn bind(&mut self, printer: &AnalogPrinter<'_>, name: &str, own: &[Local], e: ExpressionId) -> Result<(), TranspileError> {
        let mut locals = BTreeSet::new();
        printer.reads(e, PlanMode::Terms, &mut locals, &mut self.sources);
        let line = format!("let {name} = {};", printer.site_input(PlanMode::Terms, own, e)?);
        if locals.is_empty() { self.lines.push(line) } else { self.after_block.push(line) }
        Ok(())
    }

    /// Adds the bindings of `other` after these.
    pub fn extend(&mut self, other: InputBindings) {
        self.lines.extend(other.lines);
        self.after_block.extend(other.after_block);
        self.sources.extend(other.sources);
    }
}
