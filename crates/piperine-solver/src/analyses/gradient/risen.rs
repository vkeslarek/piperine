//! The derivative of the time of a crossing inside a step that reads a jump, whose crossings are not located. The circuit is solved again up to the crossing
//! itself, in one, two and three first-order parts of equal length, and each solve gives the derivative of its own crossing. What the three differ by is
//! what first order leaves out: an expression of the time and of the params alone has the same derivative in all.

use crate::analyses::gradient::solved::SolvedStep;

/// The crossing as a solve in a number of parts makes it.
pub(super) struct RiseLook {
    /// The solved parts, from the start of the step to the crossing.
    pub(super) parts: Vec<SolvedStep>,
    /// The time from the start of the step to the crossing, seconds.
    pub(super) width: f64,
    /// The slope of the expression there, per second.
    pub(super) slope: f64,
}

/// The derivatives of the crossing in one, two and three parts.
pub(super) struct RiseMotions {
    /// The time from the start of the step to the crossing, as a part of the step.
    pub(super) at: f64,
    /// The slope by the number of parts.
    slopes: [f64; 3],
    /// By the number of parts and by param: the derivative of the time.
    times: [Vec<f64>; 3],
}

impl RiseMotions {
    /// The largest part of a derivative its error may be: what a derivative is right to, or refused.
    pub(super) const RESOLVED: f64 = 1e-4;

    /// The motions of the looks at one crossing in a step of `length` seconds, in the order of their parts, each with its derivatives by param.
    pub(super) fn new(length: f64, looks: [(RiseLook, Vec<f64>); 3]) -> RiseMotions {
        let widths = [0, 1, 2].map(|parts| looks[parts].0.width);
        let slopes = [0, 1, 2].map(|parts| looks[parts].0.slope);
        RiseMotions { at: (Self::extrapolated(widths) / length).clamp(0.0, 1.0), slopes, times: looks.map(|(_, times)| times) }
    }

    /// What a number tends to in ever more parts, from those in one, two and three.
    fn extrapolated([one, two, three]: [f64; 3]) -> f64 {
        0.5 * one - 4.0 * two + 4.5 * three
    }

    /// How far the extrapolation lies from the one that leaves out the solve in one part.
    fn left_out(numbers: [f64; 3]) -> f64 {
        let [_, two, three] = numbers;
        (Self::extrapolated(numbers) - (3.0 * three - 2.0 * two)).abs()
    }

    /// The most a number changes by over the parts there are and those to come, as a part of `size`.
    fn change([one, two, three]: [f64; 3], size: f64) -> f64 {
        1.5 * (three - one).abs().max((two - one).abs()) / size
    }

    /// `dt/dp` of the crossing by the param `param`; `None` where the parts do not resolve it. Two measures of the error stand side by side, for one alone is
    /// near 0 at places where the error is not: what the extrapolation changes by, and the third power of what the first order leaves out, which is the
    /// order the extrapolation has. Each is taken of the derivative and of the slope. What is no number is not resolved.
    pub(super) fn time(&self, param: usize) -> Option<f64> {
        let times = [0, 1, 2].map(|parts| self.times[parts][param]);
        let time = Self::extrapolated(times);
        if times == [0.0; 3] {
            return Some(0.0);
        }
        let (size, steepness) = (time.abs(), Self::extrapolated(self.slopes).abs());
        let of_the_time = (Self::left_out(times) / size).max(Self::change(times, size).powi(3));
        let of_the_slope = (Self::left_out(self.slopes) / steepness).max(Self::change(self.slopes, steepness).powi(3));
        let is_resolved = |error: f64| error <= Self::RESOLVED;
        (is_resolved(of_the_time) && is_resolved(of_the_slope)).then_some(time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The crossings of a level by a capacitor that charges towards 1 V.
    struct Charging;

    impl Charging {
        /// The motions of the crossing of `level`, by the level and by the final value, in a time constant that is `1 / rate` lengths of the step: `x` after
        /// `n` first-order parts of the width `w` is `1 - (1 + rate w / n)^-n`.
        fn motions(rate: f64, level: f64) -> RiseMotions {
            let looks = [1, 2, 3].map(|parts: i32| {
                let count = f64::from(parts);
                let width = count * ((1.0 - level).powf(-1.0 / count) - 1.0) / rate;
                let slope = rate * (1.0 + rate * width / count).powi(-parts - 1);
                (RiseLook { parts: Vec::new(), width, slope }, vec![1.0 / slope, -level / slope])
            });
            RiseMotions::new(1.0, looks)
        }
    }

    #[test]
    fn a_derivative_no_part_changes_is_given_as_it_is() {
        let looks = [(); 3].map(|()| (RiseLook { parts: Vec::new(), width: 0.25, slope: 4.0 }, vec![-0.5, 0.0]));
        let motions = RiseMotions::new(1.0, looks);
        assert_eq!((motions.at, motions.time(0), motions.time(1)), (0.25, Some(-0.5), Some(0.0)));
    }

    #[test]
    fn the_crossing_of_a_charge_is_right_or_refused() {
        // t = -ln(1 - L)/rate: dt/dL = 1/(rate (1 - L)), and by the final value -L times that
        for (rate, given) in [(1e-3, true), (1e-2, true), (0.03, true), (1.0, false), (3.0, false)] {
            let level = 1.0 - f64::exp(-0.7 * rate);
            let motions = Charging::motions(rate, level);
            for (param, right) in [1.0 / (rate * (1.0 - level)), -level / (rate * (1.0 - level))].into_iter().enumerate() {
                let time = motions.time(param);
                assert_eq!(time.is_some(), given, "{rate}: {time:?}");
                assert!(time.is_none_or(|time| (time / right - 1.0).abs() < RiseMotions::RESOLVED), "{rate}: {time:?} against {right}");
            }
            assert!(!given || (motions.at - 0.7).abs() < 1e-4, "{rate}: {}", motions.at);
        }
    }

    #[test]
    fn what_is_no_number_is_not_resolved() {
        let looks = [1.0, f64::NAN, 1.0].map(|time| (RiseLook { parts: Vec::new(), width: 0.5, slope: 1.0 }, vec![time]));
        assert_eq!(RiseMotions::new(1.0, looks).time(0), None);
    }
}
