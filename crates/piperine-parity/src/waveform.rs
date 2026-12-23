//! A transient result read at other times: ngspice's print grid is not the solver's step grid, so
//! a parity test evaluates the solver's waveform at the exported times, by linear interpolation or by one of the
//! integrator's own order.

/// The values of one quantity at the solver's accepted steps.
#[derive(Clone, Debug)]
pub struct Waveform {
    times: Vec<f64>,
    values: Vec<f64>,
}

impl Waveform {
    /// A waveform over strictly increasing `times`. Panics when the lengths differ or a time does
    /// not increase: a malformed result is a harness failure, not a value to compare.
    pub fn new(times: Vec<f64>, values: Vec<f64>) -> Self {
        assert_eq!(times.len(), values.len(), "a waveform holds one value per time");
        assert!(times.windows(2).all(|pair| pair[1] > pair[0]), "the times of a waveform increase strictly");
        Waveform { times, values }
    }

    /// The first and the last time of the result.
    pub fn span(&self) -> (f64, f64) {
        (self.times[0], self.times[self.times.len() - 1])
    }

    /// The value at `t`, linear between the two bracketing steps; `None` outside the first and
    /// last time of the result (nothing is extrapolated).
    pub fn at(&self, t: f64) -> Option<f64> {
        let upper = self.upper_step(t)?;
        Some(if self.times[upper] == t { self.values[upper] } else { self.linear(upper, t) })
    }

    /// The value at `t` to the second order, the integrator's (TR-BDF2): the line between the two bracketing steps bent by the
    /// curvature of the steps around them, so that reading a result between its steps costs no more than the steps did. The
    /// curvature is the smaller of the ones measured with the step before and with the step after, and none where they differ
    /// in sign or a neighbour is missing: a corner of the waveform (a breakpoint) bends neither of its two sides. `None`
    /// outside the first and last time of the result.
    pub fn at_second_order(&self, t: f64) -> Option<f64> {
        let upper = self.upper_step(t)?;
        if self.times[upper] == t {
            return Some(self.values[upper]);
        }
        let (t0, t1) = (self.times[upper - 1], self.times[upper]);
        Some(self.linear(upper, t) + self.curvature(upper) * (t - t0) * (t - t1))
    }

    /// The index of the first step at or after `t`; `None` when `t` lies outside the result. It is 0 only when `t` is the
    /// first time itself.
    fn upper_step(&self, t: f64) -> Option<usize> {
        let (first, last) = (*self.times.first()?, *self.times.last()?);
        (t >= first && t <= last).then(|| self.times.partition_point(|time| *time < t))
    }

    /// The value at `t` on the line from the step before `upper` to the step `upper`.
    fn linear(&self, upper: usize, t: f64) -> f64 {
        let (t0, t1) = (self.times[upper - 1], self.times[upper]);
        let (v0, v1) = (self.values[upper - 1], self.values[upper]);
        v0 + (v1 - v0) * (t - t0) / (t1 - t0)
    }

    /// The slope from the step before `upper` to the step `upper`.
    fn slope(&self, upper: usize) -> f64 {
        (self.values[upper] - self.values[upper - 1]) / (self.times[upper] - self.times[upper - 1])
    }

    /// The second divided difference over the steps `middle - 1`, `middle` and `middle + 1`; `None` when the result holds no
    /// such three.
    fn second_difference(&self, middle: usize) -> Option<f64> {
        if middle == 0 || middle + 1 >= self.times.len() {
            return None;
        }
        Some((self.slope(middle + 1) - self.slope(middle)) / (self.times[middle + 1] - self.times[middle - 1]))
    }

    /// The curvature that bends the interval ending at the step `upper`: of the second differences centred on its two ends the
    /// one smaller in magnitude, 0 when their signs differ or one is missing.
    fn curvature(&self, upper: usize) -> f64 {
        match (self.second_difference(upper - 1), self.second_difference(upper)) {
            (Some(before), Some(after)) if before * after > 0.0 => {
                if before.abs() < after.abs() { before } else { after }
            }
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_outside_the_result_is_none() {
        let waveform = Waveform::new(vec![0.0, 1.0, 3.0], vec![0.0, 10.0, 30.0]);
        assert_eq!(waveform.at(-1e-12), None);
        assert_eq!(waveform.at(3.0 + 1e-12), None);
        assert_eq!(waveform.at(0.0), Some(0.0));
        assert_eq!(waveform.at(3.0), Some(30.0));
        assert_eq!(waveform.at(0.5), Some(5.0));
        assert_eq!(waveform.at(2.0), Some(20.0));
        assert_eq!(waveform.at_second_order(-1e-12), None);
        assert_eq!(waveform.at_second_order(3.0 + 1e-12), None);
        assert_eq!(waveform.at_second_order(0.0), Some(0.0));
        assert_eq!(waveform.at_second_order(3.0), Some(30.0));
        assert_eq!(waveform.at_second_order(2.0), Some(20.0));
    }

    #[test]
    fn a_parabola_is_read_exactly_between_uneven_steps() {
        // t^2 at 0, 1, 3, 4: every second difference is 1
        let parabola = Waveform::new(vec![0.0, 1.0, 3.0, 4.0], vec![0.0, 1.0, 9.0, 16.0]);
        assert_eq!(parabola.at_second_order(2.0), Some(4.0));
        assert_eq!(parabola.at(2.0), Some(5.0));
    }

    #[test]
    fn a_corner_bends_neither_of_its_two_sides() {
        // flat up to the step at 2, then a ramp: the difference centred on the corner is the only one that is not 0
        let corner = Waveform::new(vec![0.0, 1.0, 2.0, 3.0, 4.0], vec![0.0, 0.0, 0.0, 10.0, 20.0]);
        assert_eq!(corner.at_second_order(1.5), Some(0.0));
        assert_eq!(corner.at_second_order(2.5), Some(5.0));
    }
}
