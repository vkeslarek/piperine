//! The error of planning a body, and the refusal of one a build with gradients cannot differentiate.

use std::fmt;

/// A body the plan cannot lay out (an `Ir` that `Ir::check` refuses, built by a host through `IrBuilder` and planned without being
/// checked), or one a build with gradients cannot differentiate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanError {
    /// The name of the body that was being planned.
    pub body: String,
    /// What the body holds that has no layout.
    pub detail: String,
    /// Whether the body is sound and only its derivative is refused.
    without_gradient: bool,
}

impl PlanError {
    /// The error of body `body`, which holds `detail`.
    pub(crate) fn new(body: &str, detail: String) -> Self {
        Self { body: body.to_string(), detail, without_gradient: false }
    }

    /// The refusal of body `body` in a build with gradients, which `detail` keeps from being differentiated.
    pub(crate) fn without_gradient(body: &str, detail: String) -> Self {
        Self { body: body.to_string(), detail, without_gradient: true }
    }

    /// Whether the body is sound and only its derivative is refused.
    pub fn is_without_gradient(&self) -> bool {
        self.without_gradient
    }
}

impl fmt::Display for PlanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.without_gradient {
            return write!(formatter, "body {}: no gradient: {}", self.body, self.detail);
        }
        write!(formatter, "body {}: {}; check() refuses it", self.body, self.detail)
    }
}

impl std::error::Error for PlanError {}
