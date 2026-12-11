//! The marginal cost: what a size adds per element over the size before it, and the ratio of two decades of it. The
//! compile bench of `piperine-api` and the scale spike of `source_execution` judge their series by it.

/// One point of a series: a size and the seconds a stage or an open took at it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesPoint {
    /// The elements.
    pub size: f64,
    /// The seconds.
    pub seconds: f64,
}

/// The time added per element between two sizes, and the ratio of that between two decades. The lower decade is the
/// base of the ratio: when it added less time than the measure resolves, the base is what the measure resolves, and the
/// figure says so; a ratio is never infinite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarginalCost {
    low: SeriesPoint,
    mid: SeriesPoint,
    high: SeriesPoint,
    relative_resolution: f64,
}

impl MarginalCost {
    /// The seconds below which a stage of the compile bench at the largest size passes whatever its slope.
    pub const FLOOR_SECONDS: f64 = 0.1;

    /// The seconds the clock resolves: a nanosecond. The time a lower decade added is resolved to at least this, so a
    /// base is never zero.
    pub const CLOCK_SECONDS: f64 = 1e-9;

    /// The part of an open's time that two opens of the same case differ by, run to run, on the machine of record
    /// alone: a lower decade of a cold or a warm open that added less than this part of the open at its upper size is
    /// under what the bench resolves. The worst spread of the cold opens of the six series at 1 000 and 10 000 over the
    /// runs of record (12.8 %, `pipeline1000`), rounded up to the next 5 % (`front-end-scaling` `gains.md`, § The FS-P6
    /// amendment).
    pub const OPEN_RELATIVE_RESOLUTION: f64 = 0.15;

    /// The marginal costs over three sizes in ascending order: the decade from `low` to `mid`, then `mid` to `high`;
    /// the lower decade resolved to the clock alone.
    pub fn over(low: SeriesPoint, mid: SeriesPoint, high: SeriesPoint) -> MarginalCost {
        MarginalCost { low, mid, high, relative_resolution: 0.0 }
    }

    /// The same costs, the lower decade resolved to `relative_resolution` of the time at its upper size as well: what
    /// a lower decade added under that part of `T(mid)` is noise of the measure, not a cost.
    pub fn resolved_to(self, relative_resolution: f64) -> MarginalCost {
        MarginalCost { relative_resolution, ..self }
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

    /// The seconds under which what the lower decade added is not resolved: the clock's, or the relative resolution of
    /// the time at its upper size, whichever is larger.
    pub fn resolution_seconds(&self) -> f64 {
        MarginalCost::CLOCK_SECONDS.max(self.relative_resolution * self.mid.seconds)
    }

    /// Whether the lower decade added at least the time the measure resolves.
    pub fn base_is_resolved(&self) -> bool {
        self.mid.seconds - self.low.seconds >= self.resolution_seconds()
    }

    /// The base of the ratio: the lower decade's marginal cost, or, when that decade added less than the resolution, the
    /// resolution spread over the decade.
    pub fn base(&self) -> f64 {
        self.lower().max(self.resolution_seconds() / (self.mid.size - self.low.size))
    }

    /// The ratio of the upper decade's marginal cost to the base; 0 when the upper decade added nothing. Always finite.
    pub fn ratio(&self) -> f64 {
        let upper = self.upper();
        if upper <= 0.0 { 0.0 } else { upper / self.base() }
    }

    /// The figures a gate prints: the three points, the two marginal costs, the base when it is the resolution (with
    /// what the lower decade added and the resolution it is under), and the ratio.
    pub fn figure(&self) -> String {
        let points = format!("T({})={:.3} T({})={:.3} T({})={:.3}", self.low.size, self.low.seconds, self.mid.size, self.mid.seconds, self.high.size, self.high.seconds);
        let base = if self.base_is_resolved() {
            String::new()
        } else {
            format!(" base={:.3e} (the lower decade added {:.3e} s, under the resolution of {:.3e} s)", self.base(), self.mid.seconds - self.low.seconds, self.resolution_seconds())
        };
        format!("{points} marginal_lower={:.3e} marginal_upper={:.3e}{base} ratio={:.2}", self.lower(), self.upper(), self.ratio())
    }

    /// Whether the upper decade costs at most `bound` times the lower one per element. A stage whose time at the
    /// largest size is under [`MarginalCost::FLOOR_SECONDS`] holds whatever its slope when `under_floor_passes`.
    pub fn holds(&self, bound: f64, under_floor_passes: bool) -> bool {
        self.holds_over_floor(bound, if under_floor_passes { MarginalCost::FLOOR_SECONDS } else { 0.0 })
    }

    /// Whether the upper decade costs at most `bound` times the lower one per element, or the largest size took under
    /// `floor` seconds (a floor of 0 holds no stage).
    pub fn holds_over_floor(&self, bound: f64, floor: f64) -> bool {
        self.high.seconds < floor || self.ratio() <= bound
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
        // a lower decade that added nothing is a base of the clock's nanosecond over the decade: a stated, finite ratio
        // that fails; at the relative resolution of an open it is a base of 15 % of T(10000) and still fails
        let flat_then_steep = Series::over(|n| if n <= 10_000.0 { 1.0 } else { 1.0 + (n - 10_000.0) * 1e-3 });
        assert!(flat_then_steep.ratio().is_finite());
        assert!(!flat_then_steep.base_is_resolved());
        assert!((flat_then_steep.ratio() - 1e-3 / (1e-9 / 9_000.0)).abs() / flat_then_steep.ratio() < 1e-9, "ratio {}", flat_then_steep.ratio());
        assert!(!flat_then_steep.holds(1.5, false));
        let open = flat_then_steep.resolved_to(MarginalCost::OPEN_RELATIVE_RESOLUTION);
        assert!((open.ratio() - 1e-3 / (0.15 / 9_000.0)).abs() < 1e-9, "ratio {}", open.ratio());
        assert!(!open.holds(1.5, false));
        let shrinking = Series::over(|n| 100.0 - n * 1e-4);
        assert_eq!(shrinking.ratio(), 0.0, "a cost that shrinks holds");
    }

    #[test]
    fn a_base_under_the_resolution_is_the_resolution_and_the_figure_says_so() {
        // FS-P5.1 grid cold of T38's run: the cold open shrank by 4 ms from 1 000 to 10 000 (the flat build of rustc),
        // a negative lower marginal; at the open's resolution the base is 15 % of T(10000) over the decade
        let point = |size: f64, seconds: f64| SeriesPoint { size, seconds };
        let grid = MarginalCost::over(point(1_000.0, 2.092), point(10_000.0, 2.088), point(100_000.0, 3.206)).resolved_to(MarginalCost::OPEN_RELATIVE_RESOLUTION);
        assert!(!grid.base_is_resolved());
        let base = 0.15 * 2.088 / 9_000.0;
        assert!((grid.base() - base).abs() < 1e-15, "base {}", grid.base());
        assert!((grid.ratio() - (3.206 - 2.088) / 90_000.0 / base).abs() < 1e-9, "ratio {}", grid.ratio());
        assert!(grid.holds(1.5, false), "ratio {}", grid.ratio());
        let figure = grid.figure();
        assert!(figure.contains("base=3.480e-5 (the lower decade added -4.000e-3 s, under the resolution of 3.132e-1 s) ratio=0.36"), "{figure}");
        // a resolved base is the lower marginal itself and the figure names no base
        let linear = Series::over(|n| 2.0 + 1e-4 * n).resolved_to(MarginalCost::OPEN_RELATIVE_RESOLUTION);
        assert!(linear.base_is_resolved());
        assert_eq!(linear.base(), linear.lower());
        assert!(!linear.figure().contains("base="), "{}", linear.figure());
    }
}
