//! How the time of a crossing moves with a param (LRM §23.3 rule 2), and when it has no derivative (rule 5): the crossed
//! expression `e` is kept at zero, so `dt/dp` is what the param moves it by over its slope in time.

use crate::error::{AnalogError, SolverDomain};

use super::assembly::Assembly;
use super::tangent::{PointTangent, ReadTangents};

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
    /// The motion of crossing `watch` at the point `at`, whose own time does not move there: `fixed` is the derivative of the
    /// unknowns at that time and `rate` their `dx/dt`. `before` is the slope at the
    /// accepted point before it. The time of `at` is not read: `fixed` and the discrete tangents are those of a time that stays.
    pub fn crossing_motion(&mut self, watch: (usize, usize), at: &PointTangent<'_>, fixed: &[f64], rate: &[f64], before: Option<CrossingSlope>) -> Result<CrossingMotion, AnalogError> {
        self.check_direction(at.solution, &at.reads, &[fixed, rate])?;
        let instance = watch.0;
        let (function, write) = self.crossing_real(watch)?;
        self.evaluate_at_solution(at.solution, at.ambient, true)?;
        let solve = (at.solution, at.ambient);
        let value = self.state[instance].functions[function].f64(write);
        let fixed = self.instance_motion(instance, solve, at.reads.along(fixed, 0.0))?.derivative(function, write, 0)?;
        let clock = ReadTangents { slots: &[], scale: Self::time_scale(at, rate, before) };
        let slope = self.instance_motion(instance, solve, clock.along(rate, 1.0))?.derivative(function, write, 0)?;
        let curvature = before.map(|before| (slope - before.slope, at.ambient.time - before.time)).filter(|(_, elapsed)| *elapsed > 0.0);
        Ok(CrossingMotion { watch, slope, curvature: curvature.map_or(0.0, |(change, elapsed)| change / elapsed), value, fixed })
    }

    /// Where the value of the crossing `watch` is written, in its instance.
    pub(super) fn crossing_real(&self, (instance, crossing): (usize, usize)) -> Result<(usize, usize), AnalogError> {
        let plan = self.plan.instances.get(instance).and_then(|instance| instance.crossings.get(crossing));
        plan.and_then(|crossing| crossing.value).ok_or_else(|| {
            AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: no function writes crossing {crossing} of instance {instance}"))
        })
    }

    /// The time a difference along the solution is relative to, for a crossing that declares no partial against a read: the step
    /// that led to the point; at the first one, that in which the solution moves by its own size; 1 s where it does not move.
    fn time_scale(at: &PointTangent<'_>, rate: &[f64], before: Option<CrossingSlope>) -> f64 {
        let largest = |values: &[f64]| values.iter().fold(0.0, |largest: f64, value| largest.max(value.abs()));
        let step = before.map(|before| at.ambient.time - before.time);
        let usable = |scale: &f64| scale.is_finite() && *scale > 0.0;
        step.filter(usable).or_else(|| Some(largest(at.solution) / largest(rate)).filter(usable)).unwrap_or(1.0)
    }
}
