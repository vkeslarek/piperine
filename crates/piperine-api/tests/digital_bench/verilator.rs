//! The Verilator twins of the cases, run once per session, and the trend of a series against them.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use crate::gate::BenchVerdict;
use crate::results::BenchResults;

/// The Verilator twins' timing of one session: ns per cycle of each case, by name.
#[derive(Clone, Debug, Default)]
pub struct VerilatorTwins {
    ns_per_cycle: BTreeMap<String, f64>,
    /// Why there are no figures: no `verilator` on `PATH`, or the script failed.
    absent: Option<String>,
}

impl VerilatorTwins {
    /// Whether an executable named `verilator` is on `PATH`.
    fn on_path() -> bool {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path).any(|directory| directory.join("verilator").is_file())
    }

    /// The directory the twins are built in: stable across sessions, so `run.sh` rebuilds only a changed twin.
    fn directory() -> PathBuf {
        std::env::var_os("DIGITAL_BENCH_VERILATOR_DIR").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("piperine-digital-bench-verilator"))
    }

    /// The script that builds and times the twins.
    fn script() -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.specs/features/digital-performance/verilator/run.sh"))
    }

    /// Builds and times the twins of `names` (the cases without a twin are ignored by the script); absent when `verilator` is not on `PATH`.
    pub fn of_session(names: &[String]) -> VerilatorTwins {
        if !VerilatorTwins::on_path() {
            return VerilatorTwins::missing("no verilator");
        }
        let directory = VerilatorTwins::directory();
        std::fs::create_dir_all(&directory).expect("the twins' directory");
        let output = Command::new("sh").arg(VerilatorTwins::script()).arg(&directory).arg(names.join(",")).output();
        match output {
            Ok(done) if done.status.success() => VerilatorTwins::parse(&String::from_utf8_lossy(&done.stdout)),
            Ok(done) => VerilatorTwins::missing(&format!("run.sh failed: {}", String::from_utf8_lossy(&done.stderr).lines().last().unwrap_or(""))),
            Err(error) => VerilatorTwins::missing(&format!("run.sh did not start: {error}")),
        }
    }

    /// Twins that have no figures, for a reason.
    fn missing(reason: &str) -> VerilatorTwins {
        VerilatorTwins { ns_per_cycle: BTreeMap::new(), absent: Some(reason.to_string()) }
    }

    /// The twins a `run.sh` table holds: `name cycles run_s cycles/s ns/cycle`, a case that failed to build has `FAILED` in place of its figures.
    pub fn parse(table: &str) -> VerilatorTwins {
        let ns_per_cycle = table.lines().filter_map(VerilatorTwins::row).collect();
        VerilatorTwins { ns_per_cycle, absent: None }
    }

    /// The name and ns/cycle of a table line, `None` for the header or a failed case.
    fn row(line: &str) -> Option<(String, f64)> {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let value = fields.get(4)?.parse().ok()?;
        Some((fields[0].to_string(), value))
    }

    /// Nanoseconds per cycle of a case's twin.
    pub fn ns_per_cycle_of(&self, name: &str) -> Option<f64> {
        self.ns_per_cycle.get(name).copied()
    }

    /// Why a case has no twin figure: the whole session's reason, or that this case has none.
    pub fn reason_absent(&self, name: &str) -> String {
        self.absent.clone().unwrap_or_else(|| format!("no twin figure for {name}"))
    }
}

/// One series: our cost per cycle and Verilator's per size, the ratio between them, the slope of each.
pub struct BenchTrend {
    twins: VerilatorTwins,
}

impl BenchTrend {
    /// The ratio at which a series is held: at each size, at most this times the ratio at 100.
    pub const BOUND: f64 = 1.5;

    /// A trend over the twins of the session.
    pub fn over(twins: VerilatorTwins) -> BenchTrend {
        BenchTrend { twins }
    }

    /// The twins the trend reads.
    pub fn twins(&self) -> &VerilatorTwins {
        &self.twins
    }

    /// Our ns per cycle over Verilator's for a case, when both exist.
    pub fn ratio(&self, results: &BenchResults, name: &str) -> Option<f64> {
        Some(results.measurement(name)?.ns_per_cycle() / self.twins.ns_per_cycle_of(name)?)
    }

    /// The statement of the trend gate at `size`: the two ratios and the bound.
    pub fn statement(&self, results: &BenchResults, series: &str, size: usize) -> String {
        match (self.ratio(results, &format!("{series}{size}")), self.ratio(results, &format!("{series}100"))) {
            (Some(at_size), Some(at_base)) => format!("ratio(N)/ratio(100) = {:.2} <= {:.1}", at_size / at_base, BenchTrend::BOUND),
            _ => format!("ratio(N)/ratio(100) <= {:.1}", BenchTrend::BOUND),
        }
    }

    /// The verdict of the trend gate at `size`: skipped, with the reason, when a figure is missing.
    pub fn verdict(&self, results: &BenchResults, series: &str, size: usize) -> BenchVerdict {
        let (large, base) = (format!("{series}{size}"), format!("{series}100"));
        match (self.ratio(results, &large), self.ratio(results, &base)) {
            (Some(at_size), Some(at_base)) => BenchVerdict::at_most(at_size / at_base, BenchTrend::BOUND),
            _ => BenchVerdict::Skipped(self.reason_missing(results, &[&large, &base])),
        }
    }

    /// Why a ratio is missing: our case did not run, or its twin has no figure.
    fn reason_missing(&self, results: &BenchResults, names: &[&str]) -> String {
        match names.iter().find(|name| results.measurement(name).is_none()) {
            Some(_) => results.reason_missing(names),
            None => self.twins.reason_absent(names.iter().find(|name| self.twins.ns_per_cycle_of(name).is_none()).unwrap_or(&"")),
        }
    }

    /// The `SERIES` line: the log-log slope of each side over the sizes that have a figure.
    pub fn series_line(&self, results: &BenchResults, series: &str, sizes: &[usize]) -> String {
        let ours: Vec<(f64, f64)> = sizes.iter().filter_map(|&size| Some((size as f64, results.measurement(&format!("{series}{size}"))?.ns_per_cycle()))).collect();
        let theirs: Vec<(f64, f64)> = sizes.iter().filter_map(|&size| Some((size as f64, self.twins.ns_per_cycle_of(&format!("{series}{size}"))?))).collect();
        format!("SERIES {series} slope_ours={} slope_verilator={}", BenchTrend::slope_text(&ours), BenchTrend::slope_text(&theirs))
    }

    /// The slope as text, `n/a` below two points.
    fn slope_text(points: &[(f64, f64)]) -> String {
        BenchTrend::slope(points).map_or("n/a".to_string(), |slope| format!("{slope:.3}"))
    }

    /// The least-squares slope of `log10(y)` against `log10(x)`; `None` below two points or at one `x`.
    pub fn slope(points: &[(f64, f64)]) -> Option<f64> {
        if points.len() < 2 {
            return None;
        }
        let logs: Vec<(f64, f64)> = points.iter().map(|&(x, y)| (x.log10(), y.log10())).collect();
        let count = logs.len() as f64;
        let (mean_x, mean_y) = (logs.iter().map(|p| p.0).sum::<f64>() / count, logs.iter().map(|p| p.1).sum::<f64>() / count);
        let spread: f64 = logs.iter().map(|p| (p.0 - mean_x).powi(2)).sum();
        (spread > 0.0).then(|| logs.iter().map(|p| (p.0 - mean_x) * (p.1 - mean_y)).sum::<f64>() / spread)
    }
}

#[cfg(test)]
mod tests {
    use super::{BenchTrend, VerilatorTwins};
    use crate::gate::BenchVerdict;
    use crate::measure::BenchMeasurement;
    use crate::results::BenchResults;

    /// Fills the results the tests of this file read.
    struct Fixture;

    impl Fixture {
        /// Adds a result with `name` at `ns_per_cycle`.
        fn add(results: &mut BenchResults, name: &str, ns_per_cycle: f64) {
            results.measured(BenchMeasurement { name: name.into(), cycles: 1_000, compile_seconds: 0.0, run_seconds: ns_per_cycle * 1_000.0 / 1e9, setup_seconds: 0.0, teardown_seconds: 0.0, probe: 0, peak_mebibytes: 0.0, calls_per_cycle: 1, elements: 1, fusion: None });
        }
    }

    #[test]
    fn without_verilator_the_trend_lines_are_skipped_and_not_passed() {
        let mut results = BenchResults::default();
        Fixture::add(&mut results, "chain100", 100.0);
        Fixture::add(&mut results, "chain1000", 1_000.0);
        let trend = BenchTrend::over(VerilatorTwins::missing("no verilator"));
        let verdict = trend.verdict(&results, "chain", 1_000);
        assert_eq!(verdict, BenchVerdict::Skipped("no verilator".into()));
        assert!(!matches!(verdict, BenchVerdict::Pass));
    }

    #[test]
    fn the_slope_of_a_linear_series_is_one() {
        let points = [(100.0, 5.0), (1_000.0, 50.0), (10_000.0, 500.0)];
        let slope = BenchTrend::slope(&points).expect("three points");
        assert!((slope - 1.0).abs() < 1e-9, "slope {slope}");
        assert_eq!(BenchTrend::slope(&points[..1]), None);
    }

    #[test]
    fn a_ratio_past_one_and_a_half_times_the_ratio_at_100_fails() {
        let mut results = BenchResults::default();
        for (name, ns) in [("flops100", 100.0), ("flops1000", 1_600.0), ("flops10000", 1_400.0)] {
            Fixture::add(&mut results, name, ns);
        }
        let trend = BenchTrend::over(VerilatorTwins::parse("flops100 1 1 1 10\nflops1000 1 1 1 100\nflops10000 1 1 1 1000\n"));
        assert_eq!(trend.verdict(&results, "flops", 1_000), BenchVerdict::Fail);
        assert_eq!(trend.verdict(&results, "flops", 10_000), BenchVerdict::Pass);
    }
}
