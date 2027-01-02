//! The values of a sweep axis, and the grid of the points of several.

use piperine_ir::Ir;

use super::point::BatchPoint;
use super::{Sweep, SweepAxis};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::request::PointLimit;
use crate::session::{ParamTarget, ParamTrial};

impl SweepAxis {
    /// The path of the param the axis varies, as written.
    pub(crate) fn param(&self) -> &str {
        match self {
            SweepAxis::Linear { param, .. } | SweepAxis::Values { param, .. } | SweepAxis::Log { param, .. } => param,
        }
    }

    /// `E0802` when `target`, the param of the axis, holds a whole number and a value the axis computes for it is rounded. A list computes
    /// none.
    fn refuse_rounded(&self, target: &ParamTarget, ir: &Ir) -> Result<(), Failure> {
        match self {
            SweepAxis::Linear { from, to, step, .. } => target.refuse_rounded_steps(ir, *from, *to, *step),
            SweepAxis::Log { from, to, points, .. } => target.refuse_rounded_scale(ir, *from, *to, *points),
            SweepAxis::Values { .. } => Ok(()),
        }
    }

    /// The values, in order: `from + k * step` while not past `to` (the `dc` rule, with its 1e-9 tolerance on `k`); the list
    /// as given; `from * (to / from).powf(k / (points - 1))`, the last exactly `to`. `P0010` naming the param for an axis with
    /// no point or more than the limit, a `step` that does not move toward `to`, or a `log` scale with a bound not greater than 0.
    pub(crate) fn values(&self) -> Result<Vec<HostValue>, Failure> {
        match self {
            SweepAxis::Linear { from, to, step, .. } => self.linear(*from, *to, *step),
            SweepAxis::Values { values, .. } => {
                if values.is_empty() {
                    return Err(self.refused("it has no value"));
                }
                if values.len() > PointLimit::MOST {
                    return Err(self.too_many());
                }
                Ok(values.clone())
            }
            SweepAxis::Log { from, to, points, .. } => self.logarithmic(*from, *to, *points),
        }
    }

    /// The values of a linear axis.
    fn linear(&self, from: f64, to: f64, step: f64) -> Result<Vec<HostValue>, Failure> {
        if !(from.is_finite() && to.is_finite() && step.is_finite()) {
            return Err(self.refused("`from`, `to` and `step` must be finite"));
        }
        // counted as the `dc` sweep's points are
        let count = PointLimit::sweep(from, to, step).map_err(|fault| self.refused(fault.message()))?;
        let count = u32::try_from(count).map_err(|_| self.too_many())?;
        self.collected(count, |k| from + f64::from(k) * step)
    }

    /// The values of a logarithmic axis, both ends exact.
    fn logarithmic(&self, from: f64, to: f64, points: u32) -> Result<Vec<HostValue>, Failure> {
        if !(from > 0.0 && from.is_finite() && to > 0.0 && to.is_finite()) {
            return Err(self.refused("a `log` scale needs `from` and `to` greater than 0"));
        }
        if points == 0 {
            return Err(self.refused("it has no point"));
        }
        if points as usize > PointLimit::MOST {
            return Err(self.refused(&format!("`points` {points} gives more than {} points", PointLimit::MOST)));
        }
        let last = points - 1;
        self.collected(points, |k| match k {
            0 => from,
            k if k == last => to,
            k => from * (to / from).powf(f64::from(k) / f64::from(last)),
        })
    }

    /// `count` real values, `value(k)` the `k`-th; `P0010` when they do not fit in memory.
    fn collected(&self, count: u32, value: impl Fn(u32) -> f64) -> Result<Vec<HostValue>, Failure> {
        let mut values = Vec::new();
        values.try_reserve_exact(count as usize).map_err(|_| self.refused("its points do not fit in memory"))?;
        values.extend((0..count).map(|k| HostValue::Real(value(k))));
        Ok(values)
    }

    /// The `P0010` of an axis with more points than the limit.
    fn too_many(&self) -> Failure {
        self.refused(&format!("its list gives more than {} points", PointLimit::MOST))
    }

    /// The `P0010` of this axis: `why`, naming its param.
    fn refused(&self, why: &str) -> Failure {
        Failure::Host { code: "P0010", message: format!("the sweep axis of `{}`: {why}", self.param()) }
    }
}

/// The points of a sweep: the product of the axes' values, the last axis moving fastest.
pub(crate) struct SweepGrid {
    /// The full path of each axis's param, or of its leaf, outermost first.
    labels: Vec<String>,
    /// The values of each axis.
    values: Vec<Vec<HostValue>>,
    /// Whether each axis is over a param of an integer type, whose column holds integers.
    whole: Vec<bool>,
    /// The number of the next point.
    next: usize,
}

impl SweepGrid {
    /// The axes resolved on `ir` (`E0801`), each a param or one leaf of a composite one, named once (`P0010`; a whole
    /// param names its leaves). `top` is the top module's path. A sweep with no axis, or with more points than the limit, is `P0010`.
    pub(crate) fn of(sweep: &Sweep, ir: &Ir, top: &str) -> Result<SweepGrid, Failure> {
        let refused = |message: String| Failure::Host { code: "P0010", message };
        if sweep.axes.is_empty() {
            return Err(refused("`sweeps` has no axis".to_string()));
        }
        let mut targets: Vec<ParamTarget> = Vec::with_capacity(sweep.axes.len());
        let mut values = Vec::with_capacity(sweep.axes.len());
        let mut whole = Vec::with_capacity(sweep.axes.len());
        let mut points = 1;
        for axis in &sweep.axes {
            let target = ParamTarget::resolve(ir, top, axis.param(), None)?;
            if let Some(other) = targets.iter().find(|other| other.covers(&target) || target.covers(other)) {
                let label = other.label();
                return Err(refused(format!("the sweep axis of `{}`: another axis names `{label}`", axis.param())));
            }
            let axis_values = axis.values()?;
            axis.refuse_rounded(&target, ir)?;
            points = PointLimit::product(points, axis_values.len())
                .ok_or_else(|| refused(format!("the sweep axis of `{}`: the grid has more than {} points", axis.param(), PointLimit::MOST)))?;
            whole.push(target.leaf.is_none() && target.holds_an_integer(ir));
            targets.push(target);
            values.push(axis_values);
        }
        Ok(SweepGrid { labels: targets.iter().map(ParamTarget::label).collect(), values, whole, next: 0 })
    }

    /// Whether each axis is over a param of an integer type.
    pub(crate) fn whole(&self) -> &[bool] {
        &self.whole
    }

    /// The full path of each axis's param, outermost first.
    pub(crate) fn labels(&self) -> &[String] {
        &self.labels
    }

    /// The refusal of the first value of an axis its param cannot take, whatever the `where`s say: an error of the request, given
    /// before any point runs.
    pub(crate) fn refuse_unreadable(&self, trial: &ParamTrial<'_>) -> Result<(), Failure> {
        for (label, axis) in self.labels.iter().zip(&self.values) {
            for value in axis {
                trial.takes(label, value)?;
            }
        }
        Ok(())
    }

    /// How many points the grid has.
    pub(crate) fn len(&self) -> usize {
        self.values.iter().map(Vec::len).product()
    }
}

impl Iterator for SweepGrid {
    type Item = BatchPoint;

    fn next(&mut self) -> Option<BatchPoint> {
        if self.next >= self.len() {
            return None;
        }
        let index = u32::try_from(self.next).ok()?;
        let mut rest = self.next;
        let mut values: Vec<(String, HostValue)> = self
            .labels
            .iter()
            .zip(&self.values)
            .rev()
            .map(|(label, axis)| {
                let value = axis[rest % axis.len()].clone();
                rest /= axis.len();
                (label.clone(), value)
            })
            .collect();
        values.reverse();
        self.next += 1;
        Some(BatchPoint { index, values })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.len() - self.next;
        (left, Some(left))
    }
}

#[cfg(test)]
mod tests {
    use super::{SweepAxis, SweepGrid};
    use crate::failure::Failure;
    use crate::host_value::HostValue;

    /// The axes and grids these tests read.
    struct Axes;

    impl Axes {
        /// The reals of `axis`.
        fn reals(axis: &SweepAxis) -> Vec<f64> {
            axis.values()
                .unwrap_or_else(|f| panic!("{f}"))
                .into_iter()
                .map(|value| match value {
                    HostValue::Real(real) => real,
                    other => panic!("a real, found {other:?}"),
                })
                .collect()
        }

        fn linear(from: f64, to: f64, step: f64) -> SweepAxis {
            SweepAxis::Linear { param: "r1.r".into(), from, to, step }
        }

        fn log(from: f64, to: f64, points: u32) -> SweepAxis {
            SweepAxis::Log { param: "r1.r".into(), from, to, points }
        }
    }

    #[test]
    fn smo01_ac4_a_log_axis_is_even_in_the_logarithm() {
        let values = Axes::reals(&Axes::log(1e3, 1e5, 3));
        assert_eq!(values.len(), 3);
        assert_eq!(values[0].to_bits(), 1e3_f64.to_bits());
        assert_eq!(values[2].to_bits(), 1e5_f64.to_bits());
        assert!(values[1].to_bits().abs_diff(1e4_f64.to_bits()) <= 4, "{}", values[1]);
        assert_eq!(Axes::reals(&Axes::log(1e3, 1e5, 1)), [1e3]);
    }

    #[test]
    fn a_linear_axis_follows_the_dc_rule() {
        assert_eq!(Axes::reals(&Axes::linear(1e3, 3e3, 1e3)), [1000.0, 2000.0, 3000.0]);
        assert_eq!(Axes::reals(&Axes::linear(3.0, 1.0, -1.0)), [3.0, 2.0, 1.0]);
    }

    #[test]
    fn smo02_ac7_an_axis_with_no_point_is_p0010() {
        let axes = [
            SweepAxis::Values { param: "r1.r".into(), values: Vec::new() },
            Axes::linear(1.0, 2.0, 0.0),
            Axes::linear(1.0, 2.0, -1.0),
            Axes::log(0.0, 1e3, 3),
            Axes::log(1.0, 1e3, 0),
        ];
        for axis in axes {
            match axis.values() {
                Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`r1.r`"), "{message}"),
                other => panic!("{axis:?}: P0010, found {other:?}"),
            }
        }
    }

    #[test]
    fn an_axis_with_more_points_than_the_limit_is_p0010_naming_the_key() {
        for (axis, key) in [(Axes::linear(0.0, 1e7, 1.0), "`step`"), (Axes::log(1.0, 1e3, u32::MAX), "`points`")] {
            match axis.values() {
                Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`r1.r`") && message.contains(key) && message.contains("10000000"), "{message}"),
                other => panic!("{axis:?}: P0010, found {other:?}"),
            }
        }
    }

    #[test]
    fn the_last_axis_of_a_grid_moves_fastest() {
        let grid = SweepGrid {
            labels: vec!["Top.a".into(), "Top.b".into()],
            whole: vec![false, false],
            values: vec![
                vec![HostValue::Integer(10), HostValue::Integer(11)],
                vec![HostValue::Integer(20), HostValue::Integer(21), HostValue::Integer(22)],
            ],
            next: 0,
        };
        assert_eq!(grid.len(), 6);
        let points: Vec<(u32, Vec<String>)> = grid.map(|point| (point.index, point.values.iter().map(|(_, value)| value.shown()).collect())).collect();
        let expected: Vec<(u32, Vec<String>)> = [("10", "20"), ("10", "21"), ("10", "22"), ("11", "20"), ("11", "21"), ("11", "22")]
            .into_iter()
            .zip(0..)
            .map(|((a, b), index)| (index, vec![a.to_string(), b.to_string()]))
            .collect();
        assert_eq!(points, expected);
    }
}
