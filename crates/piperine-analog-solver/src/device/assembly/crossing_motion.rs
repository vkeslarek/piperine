//! The `Assembly` methods of `device::crossing_motion`.

use crate::device::assembly::Assembly;
use crate::device::crossing_motion::*;
use crate::device::tangent::{PointTangent, ReadTangents};
use crate::error::{AnalogError, SolverDomain};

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
