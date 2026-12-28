//! The branches an operator sources (`source_branches.rs`).

use crate::model::{Branch, OperatorHandle};
use crate::model::source_branches::*;

impl<'a> OperatorHandle<'a> {
    /// The branches the current of the operator is sought among (§8.3), each with its index in the body of its placer.
    pub fn source_branches(&self) -> Vec<(usize, &'a Branch)> {
        SourceBranches { body: self.placer().body(), operator: Some(self.record()) }.candidate_branches()
    }

    /// Every branch the module of the operator writes, each with its index in the body of its placer.
    pub fn written_branches(&self) -> Vec<(usize, &'a Branch)> {
        SourceBranches { body: self.placer().body(), operator: Some(self.record()) }.written()
    }
}
