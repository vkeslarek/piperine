//! The lines the bench prints: a `CASE` per case, `PRINT` for the figures that are not gated, `SERIES`, `GATE`, and the exit code.

use crate::baseline::BenchBaseline;
use piperine_parity::digital_cases::{BenchCase, BenchSeries};
use crate::gate::{BenchGate, BenchGates};
use crate::measure::BenchMeasurement;
use crate::results::BenchResults;
use crate::verilator::BenchTrend;

/// Prints the report of a run and decides its exit.
pub struct BenchReport<'a> {
    results: &'a BenchResults,
    baseline: &'a BenchBaseline,
    trend: &'a BenchTrend,
}

impl<'a> BenchReport<'a> {
    /// A report over a run, the baseline of record and the twins of the session.
    pub fn new(results: &'a BenchResults, baseline: &'a BenchBaseline, trend: &'a BenchTrend) -> BenchReport<'a> {
        BenchReport { results, baseline, trend }
    }

    /// The `CASE` line of a measurement: every figure beside its baseline, its factor and its Verilator twin.
    pub fn case_line(&self, measurement: &BenchMeasurement) -> String {
        let name = &measurement.name;
        let twin = self.trend.twins().ns_per_cycle_of(name);
        let ratio = self.trend.ratio(self.results, name);
        format!(
            "CASE {name} cycles={} compile_s={:.2} run_s={:.3} ns/cycle={:.0} ns/call={:.0} calls/cycle={} peak_mib={:.0} baseline_ns/cycle={} factor={} verilator_ns/cycle={} ratio={} probe={}",
            measurement.cycles,
            measurement.compile_seconds,
            measurement.run_seconds,
            measurement.ns_per_cycle(),
            measurement.ns_per_call(),
            measurement.calls_per_cycle,
            measurement.peak_mebibytes,
            self.baseline.ns_per_cycle_text(name),
            self.baseline.factor_text(name, measurement.ns_per_cycle()),
            twin.map_or("n/a".to_string(), |value| format!("{value:.1}")),
            ratio.map_or("n/a".to_string(), |value| format!("{value:.2}")),
            measurement.probe,
        )
    }

    /// The `SKIPPED` line of a case that did not run.
    pub fn skipped_line(case: &BenchCase, reason: &str) -> String {
        format!("CASE {} SKIPPED ({reason})", case.name)
    }

    /// The `PRINT` lines: the cost per call and per cycle beside the baseline (DP-P3.1, and `dpwm` DP-P3.2), and the ratio to Verilator (DP-P5.12).
    pub fn print_lines(&self) -> Vec<String> {
        self.results.all().flat_map(|measurement| self.print_lines_of(measurement)).collect()
    }

    /// The `PRINT` lines of one case.
    fn print_lines_of(&self, measurement: &BenchMeasurement) -> Vec<String> {
        let name = &measurement.name;
        let mut lines = vec![format!(
            "PRINT DP-P3.1 {name} ns/call={:.0} ns/cycle={:.0} baseline_ns/cycle={} factor={} (aim: not gated)",
            measurement.ns_per_call(),
            measurement.ns_per_cycle(),
            self.baseline.ns_per_cycle_text(name),
            self.baseline.factor_text(name, measurement.ns_per_cycle())
        )];
        if name == "dpwm" {
            lines.push(format!("PRINT DP-P3.2 dpwm ns/call={:.0} (aim: not gated)", measurement.ns_per_call()));
        }
        let ratio = self.trend.ratio(self.results, name).map_or("n/a".to_string(), |value| format!("{value:.2}"));
        lines.push(format!("PRINT DP-P5.12 {name} ratio_to_verilator={ratio} (aim 2..3)"));
        lines.push(BenchReport::phases_line(measurement));
        lines
    }

    /// The `PRINT` line of a case's setup and teardown, paid once per run and kept out of its cost per cycle.
    fn phases_line(measurement: &BenchMeasurement) -> String {
        format!(
            "PRINT run {} setup_ms={:.2} teardown_ms={:.2} (once per run, outside ns/cycle; not gated)",
            measurement.name,
            measurement.setup_seconds * 1e3,
            measurement.teardown_seconds * 1e3
        )
    }

    /// The `SERIES` lines of the three series.
    pub fn series_lines(&self) -> Vec<String> {
        BenchSeries::all().iter().map(|series| self.trend.series_line(self.results, series.name(), series.sizes())).collect()
    }

    /// Every declared gate, judged.
    pub fn gates(&self) -> Vec<BenchGate> {
        BenchGates::declared().iter().map(|declaration| declaration.judge(self.results, self.trend)).collect()
    }

    /// Whether the run exits non-zero: a gate failed and `DIGITAL_BENCH_GATE=1`. A printed figure never reaches this.
    pub fn exits_non_zero(gates: &[BenchGate], gate_variable_on: bool) -> bool {
        gate_variable_on && gates.iter().any(BenchGate::failed)
    }
}

#[cfg(test)]
mod tests {
    use super::BenchReport;
    use crate::baseline::BenchBaseline;
    use crate::gate::{BenchGate, BenchVerdict};
    use crate::measure::BenchMeasurement;
    use crate::results::BenchResults;
    use crate::verilator::{BenchTrend, VerilatorTwins};

    /// Builds the gates and measurements the tests of this file read.
    struct Fixture;

    impl Fixture {
        /// A gate with a verdict.
        fn gate(verdict: BenchVerdict) -> BenchGate {
            BenchGate { criterion: "DP-P2.1".into(), case: "flops10000".into(), statement: "ns/flop <= 1.5 * flops100".into(), verdict }
        }

        /// A measurement of a case.
        fn measurement(name: &str) -> BenchMeasurement {
            BenchMeasurement { name: name.into(), cycles: 1_000, compile_seconds: 0.5, run_seconds: 0.01, setup_seconds: 0.002, teardown_seconds: 0.003, probe: 1_000, peak_mebibytes: 50.0, calls_per_cycle: 7, elements: 0 }
        }
    }

    #[test]
    fn a_report_prints_each_figure_its_gate_and_its_verdict() {
        let mut results = BenchResults::default();
        results.measured(Fixture::measurement("counter64"));
        let baseline = BenchBaseline::parse("counter64\t20000\t2857\n");
        let trend = BenchTrend::over(VerilatorTwins::parse("counter64 1 1 1 5\n"));
        let report = BenchReport::new(&results, &baseline, &trend);
        let case = report.case_line(results.measurement("counter64").expect("measured"));
        assert!(case.starts_with("CASE counter64 cycles=1000 "), "{case}");
        assert!(case.contains("baseline_ns/cycle=20000 factor=2.00 verilator_ns/cycle=5.0 ratio=2000.00 probe=1000"), "{case}");
        assert!(report.print_lines().iter().any(|line| line.starts_with("PRINT DP-P3.1 counter64 ")));
        assert_eq!(Fixture::gate(BenchVerdict::Fail).line(), "GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 FAIL");
        assert_eq!(report.gates().len(), 19, "every gated criterion of the spec has one line");
    }

    #[test]
    fn a_report_prints_the_setup_and_the_teardown_of_a_case_beside_its_cost_per_cycle() {
        let mut results = BenchResults::default();
        results.measured(Fixture::measurement("counter64"));
        let baseline = BenchBaseline::parse("counter64\t20000\t2857\n");
        let trend = BenchTrend::over(VerilatorTwins::parse("counter64 1 1 1 5\n"));
        let report = BenchReport::new(&results, &baseline, &trend);
        let lines = report.print_lines();
        assert!(lines.contains(&"PRINT run counter64 setup_ms=2.00 teardown_ms=3.00 (once per run, outside ns/cycle; not gated)".to_string()), "{lines:?}");
        assert!(report.case_line(results.measurement("counter64").expect("measured")).contains(" run_s=0.010 ns/cycle=10000 "), "the cost per cycle is the cycle window's");
    }

    #[test]
    fn a_failed_gate_exits_non_zero_only_under_the_gate_variable() {
        let gates = [Fixture::gate(BenchVerdict::Fail), Fixture::gate(BenchVerdict::Pass)];
        assert!(BenchReport::exits_non_zero(&gates, true));
        assert!(!BenchReport::exits_non_zero(&gates, false));
    }

    #[test]
    fn a_case_over_budget_is_skipped_and_not_passed() {
        let mut results = BenchResults::default();
        results.skipped("flops100000", "budget: estimated 900 s".into());
        let skipped = Fixture::gate(BenchVerdict::Skipped(results.reason_missing(&["flops100000"])));
        assert_eq!(skipped.line(), "GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 SKIPPED (budget: estimated 900 s)");
        assert!(!BenchReport::exits_non_zero(&[skipped], true), "a skip is not a failure and is never a pass");
    }

    #[test]
    fn a_printed_figure_never_reaches_the_exit_code() {
        let mut results = BenchResults::default();
        results.measured(Fixture::measurement("dpwm"));
        let baseline = BenchBaseline::default();
        let trend = BenchTrend::over(VerilatorTwins::parse(""));
        let report = BenchReport::new(&results, &baseline, &trend);
        assert!(report.print_lines().iter().all(|line| line.starts_with("PRINT ")));
        assert!(!BenchReport::exits_non_zero(&[], true));
    }
}
