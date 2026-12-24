//! What the protocol hands a host of a run's gradients: the derivatives of a point ([`GradientView`]), those of a record
//! ([`RecordGradient`]), and why one is missing ([`MissingGradient`]). Plain numbers, in the order the host asked for them:
//! nothing here names a side.
//!
//! Between the owner and its sides a derivative travels as a [`Motion`]: a number, or the number of its reason in the one table
//! of the run ([`MissingReasons`]), which both sides and the owner hold.

use std::sync::{Arc, Mutex, PoisonError};

use super::sides::{AnalogCopySlot, EventNetId};

/// Why a derivative does not exist (§23.3).
#[derive(Clone, Debug, PartialEq)]
pub enum MissingGradient {
    /// The value only touches the level of its crossing, so the time of the event has no derivative (`E0807`).
    Grazing {
        /// The crossing, as `<instance path>.<event>`.
        cross: String,
        /// The time of the event, seconds; the first one, of a crossing that grazes at several.
        time: f64,
    },
    /// An arbitrarily small change of the param makes an event appear, disappear or change its order (`E0808`).
    EventAppears {
        /// The event: a crossing or a reaction, by the path of its instance.
        event: String,
    },
    /// Whether a small change of the param makes an event appear or disappear cannot be told: in the first step after a jump, or of a run, the
    /// value comes nearer the level of its crossing than that step resolves, or passes it and comes back (`E0808`).
    EventUndecided {
        /// The crossing, by the path of its instance.
        event: String,
    },
    /// A value that moves with the param reaches another through a cast to `f16`, `f32` or `f128`, which carries no derivative yet
    /// (`P0010`).
    Rounded {
        /// What is read, in words.
        read: String,
        /// What is written from it, in words.
        written: String,
    },
}

impl MissingGradient {
    /// Whether both are the same diagnostic of the same event, whatever its time.
    fn is_of_the_event_of(&self, other: &MissingGradient) -> bool {
        match (self, other) {
            (MissingGradient::Grazing { cross, .. }, MissingGradient::Grazing { cross: another, .. }) => cross == another,
            (MissingGradient::EventAppears { event }, MissingGradient::EventAppears { event: another }) => event == another,
            (MissingGradient::EventUndecided { event }, MissingGradient::EventUndecided { event: another }) => event == another,
            (MissingGradient::Rounded { .. }, MissingGradient::Rounded { .. }) => self == other,
            (MissingGradient::Grazing { .. } | MissingGradient::EventAppears { .. } | MissingGradient::EventUndecided { .. } | MissingGradient::Rounded { .. }, _) => false,
        }
    }
}

/// The derivatives of an accepted point, each at the fixed time of the point. A missing one is its reason; `None` is a value the
/// run was not asked to carry, which a host reports and never reads as 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GradientView {
    /// By param and unknown: the derivative, or its reason's position in `missing`.
    unknowns: Vec<Vec<Result<f64, u32>>>,
    /// By param and position in the request's list of observed reals.
    observed: Vec<Vec<Result<f64, u32>>>,
    /// The reasons of the run so far.
    missing: Vec<MissingGradient>,
}

impl GradientView {
    /// The derivatives of a point: of the unknowns and of the observed reals, by param, each a number or a position in
    /// `missing`.
    pub fn new(unknowns: Vec<Vec<Result<f64, u32>>>, observed: Vec<Vec<Result<f64, u32>>>, missing: Vec<MissingGradient>) -> GradientView {
        GradientView { unknowns, observed, missing }
    }

    /// `d(unknown)/d(param)`, the unknown by its index in the solution.
    pub fn unknown(&self, param: usize, index: usize) -> Option<Result<f64, &MissingGradient>> {
        self.read(&self.unknowns, param, index)
    }

    /// The derivative of the observed real at `position` of the request's list.
    pub fn observed(&self, param: usize, position: usize) -> Option<Result<f64, &MissingGradient>> {
        self.read(&self.observed, param, position)
    }

    /// The entry of `table` for a param and a column, its reason looked up.
    fn read(&self, table: &[Vec<Result<f64, u32>>], param: usize, column: usize) -> Option<Result<f64, &MissingGradient>> {
        match *table.get(param)?.get(column)? {
            Ok(value) => Some(Ok(value)),
            Err(reason) => self.missing.get(reason as usize).map(Err),
        }
    }
}

/// A derivative between the owner and its sides: a number, or its reason's number in the run's [`MissingReasons`].
pub type Motion = Result<f64, u32>;

/// The reasons derivatives of a run are missing for, each once: one table, which the owner and both sides hold.
#[derive(Clone, Debug, Default)]
pub struct MissingReasons(Arc<Mutex<Vec<MissingGradient>>>);

impl MissingReasons {
    /// The number of `reason`, which is added when the run has not had its event yet. One event has one entry, the first: a crossing that
    /// grazes again is told by the time it first did, so the table does not grow with the length of the run.
    pub fn number(&self, reason: MissingGradient) -> u32 {
        let mut reasons = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let position = reasons.iter().position(|known| known.is_of_the_event_of(&reason)).unwrap_or_else(|| {
            reasons.push(reason);
            reasons.len() - 1
        });
        position as u32
    }

    /// The reason `number` stands for.
    pub fn reason(&self, number: u32) -> Option<MissingGradient> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(number as usize).cloned()
    }

    /// Every reason so far, by number.
    pub fn all(&self) -> Vec<MissingGradient> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Which solve the analog side is asked to differentiate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TangentSolve {
    /// None: the run is about to start, and nothing has a derivative but the params.
    Start,
    /// The equilibrium of a round of an operating point.
    Equilibrium,
    /// The step just accepted.
    Step,
    /// The step just accepted in place of the one before it, to the same event (§15.2 rule 4).
    Retake,
    /// The zero-width solve just accepted.
    ZeroWidth,
}

/// How an instant, and the continuous values its reactions read, move with each param.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstantMotion {
    /// By param: the change of it that the step of a difference is relative to, above 0.
    pub scales: Vec<f64>,
    /// By param: `dt/dp` of the instant.
    pub time: Vec<Motion>,
    /// By param and position in the samples: the derivative along the motion of the instant.
    pub samples: Vec<Vec<Motion>>,
    /// The crossings that did not fire and may at any move of a param.
    pub uncertain: Vec<UncertainEvent>,
}

/// A crossing that did not fire and may at any move of a param, so what its reactions would write has no derivative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UncertainEvent {
    /// The event net it would fire.
    pub event: EventNetId,
    /// The position of the param in the request.
    pub param: usize,
    /// The number of the reason.
    pub reason: u32,
}

/// The derivative of one real of a discrete value the analog side holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotMotion {
    /// The slot of the analog copy.
    pub slot: AnalogCopySlot,
    /// Where the real is in the slot's bytes.
    pub leaf: u32,
    /// Its derivative.
    pub value: Motion,
}

/// The derivatives of a solved point as the analog side has them, each at the fixed time of the point.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointMotions {
    /// By param and unknown.
    pub unknowns: Vec<Vec<Motion>>,
    /// By param and position in the request's list of observed reals; 0 at the position of a net, which is the discrete side's.
    pub observed: Vec<Vec<Motion>>,
}

/// One derivative of an observation that is a record, as the discrete side drains it.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordMotion {
    /// The position of the param in the request.
    pub param: usize,
    /// Where the real is in the record's bytes.
    pub leaf: u32,
    /// The derivative, or why there is none.
    pub value: Result<f64, MissingGradient>,
}

/// One derivative of a record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordGradient<'a> {
    /// The position of the param in the request.
    pub param: usize,
    /// Where the real is in the record's bytes.
    pub leaf: u32,
    /// The derivative, or why there is none.
    pub value: Result<f64, &'a MissingGradient>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crossing_that_grazes_again_keeps_its_first_entry() {
        let reasons = MissingReasons::default();
        let grazing = |cross: &str, time: f64| reasons.number(MissingGradient::Grazing { cross: cross.into(), time });
        let first = grazing("a.rise", 1.0);
        assert_eq!((1..1_000).map(|period| grazing("a.rise", f64::from(period))).max(), Some(first));
        assert_ne!(grazing("b.rise", 1.0), first);
        assert_ne!(reasons.number(MissingGradient::EventAppears { event: "a.rise".into() }), first, "another diagnostic of the same crossing");
        assert_eq!(reasons.all().len(), 3);
        assert_eq!(reasons.reason(first), Some(MissingGradient::Grazing { cross: "a.rise".into(), time: 1.0 }));
    }
}
