//! `Seconds`: the one writing of a time for a person, shared by the solvers, the host and the device libraries. It is
//! text of a report and no part of the contract.

/// A time of a run as a person writes it: at most seven figures, in the largest unit that keeps it at one or more
/// (`6.832768 us`, `100 us`, `0 s`); a value no run lasts, far above or below, is written with its exponent.
pub struct Seconds(pub f64);

impl std::fmt::Display for Seconds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const UNITS: [(f64, &str); 6] = [(1.0, "s"), (1e-3, "ms"), (1e-6, "us"), (1e-9, "ns"), (1e-12, "ps"), (1e-15, "fs")];
        if self.0 == 0.0 {
            return f.write_str("0 s");
        }
        let size = self.0.abs();
        if !(1e-18..1e9).contains(&size) {
            return write!(f, "{:e} s", self.0);
        }
        // a value a rounding away from its unit is the unit's
        let (scale, unit) = UNITS.into_iter().find(|(scale, _)| self.0.abs() >= scale * (1.0 - 5e-7)).unwrap_or(UNITS[5]);
        let value = self.0 / scale;
        let decimals = (6 - value.abs().log10().floor() as i32).clamp(0, 6) as usize;
        let text = format!("{value:.decimals$}");
        let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
        write!(f, "{text} {unit}")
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
    }
}
