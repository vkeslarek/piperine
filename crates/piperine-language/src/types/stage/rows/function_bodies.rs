//! Row 24 of T1 (Appendix B.2.1): the body of a `fn`, a method or a closure admits what the call site admits, at most
//! `continuous`. An expression of stage `linearized` written in the body is `E0450`, also when the function is called from
//! `analog` (§14.2.1); anything else later than the call site admits is the code of the caller's position, said at the call
//! (the judge reads it through the function). A probe in a body is no fault in itself (§3.1.4). A module placed there is
//! `E0350`, an event source included.

use crate::pom::{BlockNode, BodyExpressionId, Design};

use super::super::judge::PositionSites;
use super::continuous_rows::BodyStatements;
use super::RowRule;

/// The rule of the body of a function.
pub(super) struct FunctionBodies;

impl RowRule for FunctionBodies {
    /// Row 24.
    fn rows(&self) -> &'static [u8] {
        &[24]
    }

    /// The judge reports a `linearized` read written in a function body (`E0450`): no check of the class of a core primitive
    /// or of a probe in a function says it.
    fn judges_written(&self) -> bool {
        true
    }
}

/// The body of a function or a closure, recorded as the positions of row 24.
pub(in crate::types) struct FunctionBodyPositions;

impl FunctionBodyPositions {
    /// Record each expression a statement of the block `body` holds.
    pub(in crate::types) fn note_block(positions: &mut PositionSites, design: &Design, body: &BlockNode) {
        BodyStatements::note(positions, design, body, 24, "the body of a `fn`, a method or a closure");
    }

    /// Record the expression that is the body of a closure.
    pub(in crate::types) fn note_closure(positions: &mut PositionSites, body: BodyExpressionId) {
        positions.note(body, 24, "the body of a `fn`, a method or a closure");
    }
}
