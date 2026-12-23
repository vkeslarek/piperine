//! The difference of a reaction (LRM §23.3 rule 4a): it is called twice more, its real reads moved forth and back along their
//! tangents, and half the difference of the two lists of commits over the step is the derivative of what it committed and
//! of when it is due. ABI §8.5 makes a reaction a function of its reads, so the calls are free of effect; their lists reach
//! no queue, no observer and no log.

use crate::error::DigitalError;

/// The difference of one reaction at one instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactionDifference {
    /// Whether the two lists of the first step differed and this is the second, finer one.
    pub finer: bool,
}

impl ReactionDifference {
    /// The step of the difference, relative to the param. A step, not a tolerance: the truncation is of its square and the
    /// rounding of the unit in the last place over it.
    pub const STEP: f64 = 1e-6;

    /// How many times smaller the finer step is.
    pub const FINER: f64 = 100.0;

    /// How far a param of value `param` moves: the step times the param, and the step itself for a param that is 0.
    pub fn change(&self, param: f64) -> f64 {
        let step = if self.finer { ReactionDifference::STEP / ReactionDifference::FINER } else { ReactionDifference::STEP };
        if param == 0.0 { step } else { step * param.abs() }
    }

    /// The refusal of a microstep of an engine that holds tangents: nothing differentiates its reactions yet.
    pub(crate) fn not_written() -> DigitalError {
        DigitalError::Unsupported { what: "the tangents of a reaction (gradients T17)" }
    }
}
