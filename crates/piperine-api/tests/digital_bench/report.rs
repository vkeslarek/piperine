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
        lines.extend(self.fusion_lines(measurement));
        lines
    }

    /// The `FUSION` line of a case (its decision and how many members its domains hold), a `LEFT` line for each instance
    /// left out, a `MODE` line (how many domains ran in each mode, and the rule's reading of the first domain); for `pipeline100_require`, a `PRINT DP-P5.14` line with its ns/cycle beside `pipeline100`'s.
    fn fusion_lines(&self, measurement: &BenchMeasurement) -> Vec<String> {
        let Some(report) = &measurement.fusion else { return Vec::new() };
        let name = &measurement.name;
        let (domains, members, left) = (report.plan.domains.len(), report.plan.domains.iter().map(|domain| domain.members.len()).sum::<usize>(), report.plan.left.as_slice());
        let mut lines = vec![format!("FUSION {name} {} domains={domains} fused_members={members}", report.decision.text().replace('\n', " "))];
        lines.extend(left.iter().map(|(path, exclusion)| format!("LEFT {name} {path}: {}", exclusion.text())));
        if let Some(first) = report.plan.domains.first() {
            let tracked = report.modes.iter().filter(|mode| **mode == piperine_plan::FusionMode::Tracked).count();
            lines.push(format!("MODE {name} runs full={} tracked={tracked}; domain 1 {}", report.modes.len() - tracked, first.mode.text()));
        }
        if name == "pipeline100_require" {
            let beside = self.results.measurement("pipeline100").map_or("n/a".to_string(), |other| format!("{:.0}", other.ns_per_cycle()));
            lines.push(format!("PRINT DP-P5.14 {name} ns/cycle={:.0} pipeline100_ns/cycle={beside} (aim: not gated)", measurement.ns_per_cycle()));
        }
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
            BenchMeasurement { name: name.into(), cycles: 1_000, compile_seconds: 0.5, run_seconds: 0.01, setup_seconds: 0.002, teardown_seconds: 0.003, probe: 1_000, peak_mebibytes: 50.0, calls_per_cycle: 7, elements: 0, fusion: None }
        }

        /// A measurement of `name` whose session fused `members` in one domain and left out nothing.
        fn fused_measurement(name: &str, members: &[&str]) -> BenchMeasurement {
            let domain = piperine_plan::DomainReport { members: members.iter().map(|member| member.to_string()).collect(), closed: false, unstable: vec!["Top.clk".to_string()], mode: piperine_plan::DomainMode { mode: piperine_plan::FusionMode::Full, committed: 0, registers: 0 } };
            let plan = piperine_plan::FusionReport { domains: vec![domain], left: Vec::new() };
            BenchMeasurement { fusion: Some(piperine_api::fusion::FusionRunReport { decision: Default::default(), modes: Vec::new(), plan }), ..Fixture::measurement(name) }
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
        assert_eq!(report.gates().len(), 22, "every gated criterion of the spec has one line (DP-P5.14 has two, DP-P6.4 three)");
    }

    #[test]
    fn a_roll_up_line_speaks_for_every_gate_of_the_run() {
        let pass = Fixture::gate(BenchVerdict::Pass);
        let skip = Fixture::gate(BenchVerdict::Skipped("flops100 not selected".into()));
        let fail = Fixture::gate(BenchVerdict::Fail);
        assert_eq!(BenchGate::roll_up(&[pass.clone(), pass.clone()]).line(), "GATE DP all worst of 2: 0 FAIL, 2 PASS, 0 SKIPPED PASS");
        assert_eq!(BenchGate::roll_up(&[pass.clone(), skip.clone()]).line(), "GATE DP all worst of 2: 0 FAIL, 1 PASS, 1 SKIPPED SKIPPED (flops100 not selected)");
        assert_eq!(BenchGate::roll_up(&[skip, fail, pass]).line(), "GATE DP all worst of 3: 1 FAIL, 1 PASS, 1 SKIPPED FAIL");
    }

    #[test]
    fn the_mode_gate_holds_the_chosen_mode_to_the_faster_forced_one() {
        let mut results = BenchResults::default();
        // fsm: chosen 10000 ns/cycle, the faster forced 9500: inside 1.1; pipeline100: chosen 10000, tracked 5000: outside
        for (name, run_seconds) in [("fsm", 0.01), ("fsm@full", 0.0095), ("fsm@tracked", 0.02), ("pipeline100", 0.01), ("pipeline100@full", 0.01), ("pipeline100@tracked", 0.005)] {
            results.measured(BenchMeasurement { run_seconds, ..Fixture::measurement(name) });
        }
        let baseline = BenchBaseline::parse("");
        let trend = BenchTrend::over(VerilatorTwins::parse(""));
        let report = BenchReport::new(&results, &baseline, &trend);
        let lines: Vec<String> = report.gates().iter().filter(|gate| gate.criterion == "DP-P6.4").map(BenchGate::line).collect();
        assert_eq!(
            lines,
            [
                "GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS",
                "GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) FAIL",
                "GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (flops1000 not selected)",
            ]
        );
    }

    #[test]
    fn the_fused_gate_counts_the_fused_members_of_the_case_and_a_report_lists_them() {
        let mut results = BenchResults::default();
        results.measured(Fixture::fused_measurement("dpwm", &["Top.pwm", "Top.pwm.no_shoot_through", "Top.src"]));
        results.measured(Fixture::fused_measurement("pipeline100_require", &["Top.st1", "Top.st2"]));
        let baseline = BenchBaseline::parse("");
        let trend = BenchTrend::over(VerilatorTwins::parse(""));
        let report = BenchReport::new(&results, &baseline, &trend);
        let lines: Vec<String> = report.gates().iter().filter(|gate| gate.criterion == "DP-P5.14").map(BenchGate::line).collect();
        assert_eq!(lines, ["GATE DP-P5.14 dpwm fused Dpwm, Never PASS", "GATE DP-P5.14 pipeline100_require fused 100/100 FAIL"]);
        let printed = report.print_lines();
        assert!(printed.iter().any(|line| line.starts_with("FUSION dpwm ") && line.ends_with("domains=1 fused_members=3")), "{printed:?}");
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
