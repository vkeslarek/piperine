//! The content stage of an elaboration value (P2.6; Part IV §14.14.1, Part III §8.1.19): a value with no run-time
//! form is a choice among known leaves, so what fixes it is the latest stage of its selector, of the values of its
//! environment and of what each leaf reads, a closure's parameters taken as `const`: a probe or a carrier read whose handle is one
//! of them has its stage (`inference/parameter_reads.rs`). The inference (`inference.rs`) already
//! gives each part its share: the selector and every other part the value reads are its stage, and what a call of a function
//! value it holds would read (a closure's body over its captures, a function named as a value, one chosen by an `if` or held
//! in an aggregate) is the stage it holds. The content stage is the later of the two, read from the checked forms of the
//! closures and events the check typed; a value that holds no function value has its stage as its content.
//!
//! A position of T1 judges the content stage of what stands there (`judge.rs`): a closure that probes a node it captured is no
//! param value (`E0321`), and a kernel of `convolve` that reads the solve is `E0458` (row 19).

use crate::pom::BodyExpressionId;

use super::inference::StageTable;
use super::{Stage, StageLink};

/// The content stage of the expressions of one stage table.
pub(in crate::types) struct ContentStage<'t> {
    /// The stages the inference decided.
    table: &'t StageTable,
}

impl<'t> ContentStage<'t> {
    /// The content stages over `table`.
    pub(in crate::types) fn new(table: &'t StageTable) -> Self {
        ContentStage { table }
    }

    /// The content stage of `expr`: the later of its stage and of what a call of a function value it holds reads; `None` for
    /// an expression the inference did not reach.
    pub(in crate::types) fn of(&self, expr: BodyExpressionId) -> Option<Stage> {
        Some(self.table.stage(expr)?.latest(self.table.held_stage(expr)?))
    }

    /// Whether the content stage of `expr` is later than its own stage: what sets it is read by a call of a function value
    /// `expr` holds, not by `expr` itself.
    pub(in crate::types) fn held_is_later(&self, expr: BodyExpressionId) -> bool {
        matches!((self.table.stage(expr), self.table.held_stage(expr)), (Some(stage), Some(held)) if held > stage)
    }

    /// The chain from `expr` to what sets its content stage, outermost first: each declaration read through, then the leaf.
    pub(in crate::types) fn chain(&self, expr: BodyExpressionId) -> Vec<StageLink> {
        if self.held_is_later(expr) { self.table.held_chain(expr) } else { self.table.chain(expr) }
    }
}
