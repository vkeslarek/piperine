//! The branches a body sources (`source_branches.rs`).

use crate::model::reading::Body;
use crate::model::Branch;
use crate::model::source_branches::*;

impl<'a> Body<'a> {
    /// The branches the current of an instance of this body is sought among (§8.3), each with its index.
    pub fn source_branches(&self) -> Vec<(usize, &'a Branch)> {
        SourceBranches { body: *self, operator: None }.candidate_branches()
    }
}
