//! `Seconds`: the one writing of a time for a person and the one count of the tick nearest a time, shared by the
//! solvers, the host and the device libraries. Neither is part of the contract.

/// A time of a run as a person writes it: at most seven figures, in the largest unit that keeps it at one or more
/// (`6.832768 us`, `100 us`, `0 s`); a value no run lasts, far above or below, is written with its exponent.
pub struct Seconds(pub f64);

impl Seconds {
    /// The figures a time alone is written with.
    const FIGURES: i32 = 7;
    /// The figures that tell any two numbers of 64 bits apart.
    const EVERY_FIGURE: i32 = 17;
    /// The tick of the finest time resolution, in seconds: two times closer than it are one time of a run.
    const FINEST_TICK: f64 = 1e-15;

    /// The tick of `seconds_per_tick` nearest this time, a half-tick tie toward the later tick (§15 T2), of the number
    /// the time is and not of its quotient rounded to a number: where the tick is a whole part of a second, what the
    /// rounding of the product left out is counted too. A count outside the tick range is the end of the range. The one
    /// rule of the host's times and of the timers of a design the discrete side holds alone.
    pub fn nearest_tick(&self, seconds_per_tick: f64) -> i64 {
        let per_second = (1.0 / seconds_per_tick).round();
        let whole = 1.0 / per_second == seconds_per_tick;
        let count = if whole { self.0 * per_second } else { self.0 / seconds_per_tick };
        let below = count.floor();
        // past the tick range the rest says nothing
        if count.is_nan() || count.abs() >= i64::MAX as f64 {
            return below as i64;
        }
        let rest = if whole { self.0.mul_add(per_second, -count) } else { 0.0 };
        (below as i64).saturating_add((count - below + rest + 0.5).floor() as i64)
    }

    /// The times `one` and `other` for a text that sets them against each other: with as many figures over seven as it
    /// takes for two that differ to read differently (`1 ms` and `1.0000000004 ms`). Two closer than the finest tick are
    /// one time, and both read as `one` does.
    pub fn apart(one: f64, other: f64) -> [String; 2] {
        if (one - other).abs() < Self::FINEST_TICK {
            return [Seconds(one).to_string(), Seconds(one).to_string()];
        }
        (Self::FIGURES..=Self::EVERY_FIGURE)
            .map(|figures| [one, other].map(|time| Seconds(time).written(figures)))
            .find(|[first, second]| first != second)
            .unwrap_or_else(|| [one, other].map(|time| format!("{time:e} s")))
    }

    /// The time with at most `figures` figures.
    fn written(&self, figures: i32) -> String {
        const UNITS: [(f64, &str); 6] = [(1.0, "s"), (1e-3, "ms"), (1e-6, "us"), (1e-9, "ns"), (1e-12, "ps"), (1e-15, "fs")];
        if self.0 == 0.0 {
            return "0 s".to_string();
        }
        let size = self.0.abs();
        if !(1e-18..1e9).contains(&size) {
            return format!("{:e} s", self.0);
        }
        // a value a rounding away from its unit is the unit's
        let (scale, unit) = UNITS.into_iter().find(|(scale, _)| self.0.abs() >= scale * (1.0 - 0.5 * 10f64.powi(1 - figures))).unwrap_or(UNITS[5]);
        let value = self.0 / scale;
        let decimals = (figures - 1 - value.abs().log10().floor() as i32).clamp(0, figures - 1) as usize;
        let text = format!("{value:.decimals$}");
        let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
        format!("{text} {unit}")
    }
}

impl std::fmt::Display for Seconds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.written(Self::FIGURES))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_as_a_person_does() {
        let cases = [(6.832_768_197_000_001e-6, "6.832768 us"), (100e-6, "100 us"), (1e-3, "1 ms"), (0.999_999_999_9e-3, "1 ms"), (2.5, "2.5 s"), (0.0, "0 s"), (3e-18, "0.003 fs"), (-1e-9, "-1 ns"), (1e300, "1e300 s"), (f64::INFINITY, "inf s")];
        for (seconds, want) in cases {
            assert_eq!(Seconds(seconds).to_string(), want);
        }
        // two times a text compares never read alike when they differ by a tick or more
        assert_eq!(Seconds::apart(1e-3, 2e-6), ["1 ms", "2 us"]);
        assert_eq!(Seconds::apart(1e-3, 1.000_000_000_4e-3), ["1 ms", "1.0000000004 ms"]);
        assert_eq!(Seconds::apart(0.999_999_999_9e-9, 1e-9), ["1 ns", "1 ns"]);
        // a rounding is not a second time
        assert_eq!(Seconds::apart(1e-6, 1.000_000_000_000_000_2e-6), ["1 us", "1 us"]);
        for time in [10.0, 7.3e5] {
            let [one, next] = Seconds::apart(time, f64::from_bits(time.to_bits() + 1));
            assert_ne!(one, next);
        }
    }
}
