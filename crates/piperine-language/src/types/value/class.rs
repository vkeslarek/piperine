//! The function class of a body (part I §3): what it touches decides where it may be called. The
//! checker infers the classes that restrict a call: a body that reads the environment of the solve
//! is solve-reading, one that reaches `emit` is emitting; every other body is pure.

/// The classes of a function or a closure; a body may belong to several, and the restrictions add
/// up (§3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::types) struct FunctionClass {
    /// Reads `now()`, `freq()`, `gmin()`, `source_scale()` or `analysis(..)`.
    pub(in crate::types) solve_reading: bool,
    /// Reaches `emit`.
    pub(in crate::types) emitting: bool,
}

impl FunctionClass {
    /// The class of a body that belongs to every class of `self` and of `other`.
    pub(super) fn union(self, other: FunctionClass) -> FunctionClass {
        FunctionClass { solve_reading: self.solve_reading || other.solve_reading, emitting: self.emitting || other.emitting }
    }

}
