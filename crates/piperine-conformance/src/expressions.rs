//! Typed value expressions drawn from a fixed seed, and the model that computes each one twice.

/// The drawn expressions.
pub struct ExpressionSet;

impl ExpressionSet {
    /// How many designs the gate compiles for them; counted with the run cases against the suite's bound.
    pub const DESIGNS: usize = 8;
}
