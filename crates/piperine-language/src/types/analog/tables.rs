//! The state of analog behaviour: which expressions are continuous.

use crate::pom::{Design, BodyExpressionId};

use super::continuity::AnalogContinuity;

/// What checking analog behaviour (§14) keeps: which expressions are continuous.
#[derive(Clone)]
pub(in crate::types) struct AnalogTables {
    /// What the check knows of continuity, filled as it goes (`continuity.rs`).
    pub(super) continuity: AnalogContinuity,
}

impl AnalogTables {
    /// The empty state of a check of `design`.
    pub(in crate::types) fn new(design: &Design) -> Self {
        AnalogTables { continuity: AnalogContinuity::new(design) }
    }

    /// The expressions found continuous.
    pub(in crate::types) fn continuous_set(&self) -> impl Iterator<Item = BodyExpressionId> + '_ {
        self.continuity.continuous_set()
    }
}
