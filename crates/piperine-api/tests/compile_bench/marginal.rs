//! The marginal cost: what a size adds per element over the size before it, and the ratio of two decades of it.

/// One point of a series: a size and the seconds a stage or an open took at it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesPoint {
    /// The elements.
    pub size: f64,
    /// The seconds.
    pub seconds: f64,
}

/// The time added per element between two sizes, and the ratio of that between two decades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarginalCost {
    low: SeriesPoint,
    mid: SeriesPoint,
    high: SeriesPoint,
}

impl MarginalCost {
    /// The seconds below which a stage at the largest size passes whatever its slope.
    pub const FLOOR_SECONDS: f64 = 0.1;

    /// The marginal costs over three sizes in ascending order: the decade from `low` to `mid`, then `mid` to `high`.
    pub fn over(low: SeriesPoint, mid: SeriesPoint, high: SeriesPoint) -> MarginalCost {
        MarginalCost { low, mid, high }
    }

    /// `m(a, b) = (T(b) - T(a)) / (b - a)`: the seconds added per element between two points.
    pub fn between(a: SeriesPoint, b: SeriesPoint) -> f64 {
        (b.seconds - a.seconds) / (b.size - a.size)
    }

    /// The marginal cost of the lower decade.
    pub fn lower(&self) -> f64 {
        MarginalCost::between(self.low, self.mid)
    }

    /// The marginal cost of the upper decade.
    pub fn upper(&self) -> f64 {
        MarginalCost::between(self.mid, self.high)
    }

    /// The ratio of the upper decade's marginal cost to the lower decade's; infinite when the lower decade added
    /// nothing and the upper added something.
    pub fn ratio(&self) -> f64 {
        let (upper, lower) = (self.upper(), self.lower());
        if upper <= 0.0 {
            0.0
        } else if lower <= 0.0 {
            f64::INFINITY
        } else {
            upper / lower
        }
    }

    /// Whether the upper decade costs at most `bound` times the lower one per element. A stage whose time at the
    /// largest size is under the floor holds whatever its slope.
    pub fn holds(&self, bound: f64, under_floor_passes: bool) -> bool {
        if under_floor_passes && self.high.seconds < MarginalCost::FLOOR_SECONDS {
            return true;
        }
        self.ratio() <= bound
    }
}

#[cfg(test)]
mod tests {
    use super::{MarginalCost, SeriesPoint};

    /// The three points of a series whose time is `time(size)`.
    struct Series;

    impl Series {
        fn over(time: impl Fn(f64) -> f64) -> MarginalCost {
            let point = |size: f64| SeriesPoint { size, seconds: time(size) };
            MarginalCost::over(point(1_000.0), point(10_000.0), point(100_000.0))
        }
    }

    #[test]
    fn a_linear_series_passes_and_a_quadratic_one_fails() {
        // T = a + b n passes for any a (the fixed cost cancels); T = c n^2 costs ten times more per element a decade up
        for fixed in [0.0, 0.5, 40.0] {
            let linear = Series::over(|n| fixed + 0.001 * n);
            assert!((linear.ratio() - 1.0).abs() < 1e-9, "a = {fixed}: ratio {}", linear.ratio());
            assert!(linear.holds(1.5, false), "a = {fixed}");
        }
        let quadratic = Series::over(|n| 1e-6 * n * n);
        assert!(quadratic.ratio() > 9.0, "ratio {}", quadratic.ratio());
        assert!(!quadratic.holds(2.0, false));
        assert!(!quadratic.holds(1.5, false));
    }

    #[test]
    fn a_stage_under_the_floor_passes() {
        // a stage that takes under 0.1 s at the largest size passes whatever its slope; the floor is for stages only
        let tiny = Series::over(|n| 1e-12 * n * n);
        assert!(tiny.ratio() > 9.0 && tiny.holds(2.0, true), "ratio {}", tiny.ratio());
        let large = Series::over(|n| 1e-6 * n * n);
        assert!(!large.holds(2.0, true), "ten seconds at the largest size is over the floor");
        assert!(!tiny.holds(2.0, false), "an open has no floor");
    }

    #[test]
    fn a_decade_that_added_nothing_is_not_a_ratio_to_hide_in() {
        let flat_then_steep = Series::over(|n| if n <= 10_000.0 { 1.0 } else { 1.0 + (n - 10_000.0) * 1e-3 });
        assert!(flat_then_steep.ratio().is_infinite());
        assert!(!flat_then_steep.holds(1.5, false));
        let shrinking = Series::over(|n| 100.0 - n * 1e-4);
        assert_eq!(shrinking.ratio(), 0.0, "a cost that shrinks holds");
    }
}
