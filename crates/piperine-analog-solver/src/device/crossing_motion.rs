//! How the time of a crossing moves with a param (LRM §23.3 rule 2), and when it has no derivative (rule 5): the crossed
//! expression `e` is kept at zero, so `dt/dp` is what the param moves it by over its slope in time.

use crate::error::AnalogError;

use super::assembly::Assembly;
use super::tangent::PointTangent;

/// The slope of a watched expression at an accepted point: what the next point tells its curvature from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossingSlope {
    /// The point's time in seconds.
    pub time: f64,
    /// `de/dt` there.
    pub slope: f64,
}

/// A watched expression `e` at one point: its value and how it moves with the time and with one param.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossingMotion {
    /// The instance and the crossing's index in its table, as [`Rising`](super::Rising) names a watch.
    pub watch: (usize, usize),
    /// `de/dt` along the solution.
    pub slope: f64,
    /// `d2e/dt2`, from the slopes at this point and the one before it; 0 with no point before.
    pub curvature: f64,
    /// `e`.
    pub value: f64,
    /// `de/dp` at a fixed time, the unknowns' own motion included.
    pub fixed: f64,
}

impl CrossingMotion {
    /// `dt/dp` of the crossing. It means nothing where the crossing [grazes](CrossingMotion::grazes).
    pub fn time_tangent(&self) -> f64 {
        -self.fixed / self.slope
    }

    /// Whether the crossing lies within `ttol` seconds of an extremum of `e`: its time cannot be told from the
    /// extremum's, and it has no derivative.
    pub fn grazes(&self, ttol: f64) -> bool {
        self.slope.abs() <= self.curvature.abs() * ttol
    }

    /// Whether a change of the param by `param_change` moves the extremum of `e` near this point across zero, so that a
    /// crossing appears or disappears. A straight `e` has no extremum.
    pub fn extremum_within(&self, param_change: f64) -> bool {
        self.curvature != 0.0 && (self.value - self.slope * self.slope / (2.0 * self.curvature)).abs() <= (self.fixed * param_change).abs()
    }
}

impl Assembly {
    /// The motion of crossing `watch` at the point `at`, solved on a step with a free end: `base` is the tangent of the
    /// unknowns with the end held and `direction` what a motion of the end by 1 adds to it. `before` is the slope at the
    /// accepted point before it.
    pub fn crossing_motion(&mut self, _watch: (usize, usize), _at: &PointTangent<'_>, _base: &[f64], _direction: &[f64], _before: Option<CrossingSlope>) -> Result<CrossingMotion, AnalogError> {
        Err(Assembly::no_tangent("the motion of a crossing", "T15"))
    }
}
