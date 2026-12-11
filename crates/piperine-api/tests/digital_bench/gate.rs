//! The gates of spec.md: each a criterion, a case, a figure and a bound, with a verdict that is a pass, a fail or a skip with its reason.

use piperine_plan::FusionModeRequest;

use crate::measure::BenchRun;
use crate::results::BenchResults;
use crate::verilator::BenchTrend;

/// What a gate found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BenchVerdict {
    /// The figure is inside the bound.
    Pass,
    /// The figure is outside the bound.
    Fail,
    /// The gate could not be judged, and says why; a skip is never a pass.
    Skipped(String),
}

impl BenchVerdict {
    /// The word the `GATE` line ends with.
    pub fn text(&self) -> String {
        match self {
            BenchVerdict::Pass => "PASS".to_string(),
            BenchVerdict::Fail => "FAIL".to_string(),
            BenchVerdict::Skipped(reason) => format!("SKIPPED ({reason})"),
        }
    }

    /// The verdict of a figure against a bound it must not exceed.
    pub fn at_most(figure: f64, bound: f64) -> BenchVerdict {
        if figure <= bound { BenchVerdict::Pass } else { BenchVerdict::Fail }
    }
}

/// One judged gate, printed as a `GATE` line.
#[derive(Clone, Debug)]
pub struct BenchGate {
    /// The criterion, `DP-P2.1`.
    pub criterion: String,
    /// The case (or series) it judges.
    pub case: String,
    /// The figure and the bound, as text.
    pub statement: String,
    /// What was found.
    pub verdict: BenchVerdict,
}

impl BenchGate {
    /// The `GATE` line.
    pub fn line(&self) -> String {
        format!("GATE {} {} {} {}", self.criterion, self.case, self.statement, self.verdict.text())
    }

    /// Whether the gate failed.
    pub fn failed(&self) -> bool {
        self.verdict == BenchVerdict::Fail
    }

    /// The roll-up of a run: `GATE DP all worst of <n>: <f> FAIL, <p> PASS, <s> SKIPPED <verdict>`, the verdict of the
    /// worst gate (a fail, else a skip, else a pass) and the count of each, so one line speaks for every gate the run
    /// printed.
    pub fn roll_up(gates: &[BenchGate]) -> BenchGate {
        let failed = gates.iter().filter(|gate| gate.failed()).count();
        let passed = gates.iter().filter(|gate| gate.verdict == BenchVerdict::Pass).count();
        let skipped = gates.len() - failed - passed;
        let verdict = match gates.iter().find(|gate| gate.failed()) {
            Some(_) => BenchVerdict::Fail,
            None => gates.iter().find_map(|gate| if let BenchVerdict::Skipped(reason) = &gate.verdict { Some(BenchVerdict::Skipped(reason.clone())) } else { None }).unwrap_or(BenchVerdict::Pass),
        };
        BenchGate { criterion: "DP".into(), case: "all".into(), statement: format!("worst of {}: {failed} FAIL, {passed} PASS, {skipped} SKIPPED", gates.len()), verdict }
    }
}

/// What a ratio gate compares.
#[derive(Clone, Copy, Debug)]
pub enum Per {
    /// Nanoseconds per cycle and element (a flop update, a stage).
    Element,
    /// Nanoseconds per cycle.
    Cycle,
}

/// How a gate is judged.
#[derive(Clone, Copy, Debug)]
pub enum GateRule {
    /// `numerator <= bound * denominator`, both from this run.
    Ratio { numerator: &'static str, denominator: &'static str, per: Per, bound: f64 },
    /// The ratio to Verilator at `size` over the ratio at 100, for a series.
    Trend { series: &'static str, size: usize },
    /// `count` of the case's fused members have a path that starts with `prefix`.
    Fused { case: &'static str, prefix: &'static str, count: usize },
    /// The case in its chosen mode costs at most `bound` times its faster forced mode, per cycle.
    Modes { case: &'static str, bound: f64 },
    /// Judged by another target, which prints its own line.
    Elsewhere(&'static str),
}

/// A gate as declared: its criterion, its case, its statement and its rule.
#[derive(Clone, Copy, Debug)]
pub struct GateDeclaration {
    /// The criterion, `DP-P2.1`.
    pub criterion: &'static str,
    /// The case or series.
    pub case: &'static str,
    /// The figure and its bound, as the `GATE` line writes them.
    pub statement: &'static str,
    /// How it is judged.
    pub rule: GateRule,
}

impl GateDeclaration {
    /// Judges the gate against a run and the Verilator twins of the same session.
    pub fn judge(&self, results: &BenchResults, trend: &BenchTrend) -> BenchGate {
        let verdict = match self.rule {
            GateRule::Ratio { numerator, denominator, per, bound } => GateDeclaration::ratio(results, numerator, denominator, per, bound),
            GateRule::Trend { series, size } => trend.verdict(results, series, size),
            GateRule::Fused { case, prefix, count } => GateDeclaration::fused(results, case, prefix, count),
            GateRule::Modes { case, bound } => GateDeclaration::modes(results, case, bound),
            GateRule::Elsewhere(target) => BenchVerdict::Skipped(format!("judged by {target}")),
        };
        let (case, statement) = match self.rule {
            GateRule::Trend { series, size } => (format!("{series}{size}"), trend.statement(results, series, size)),
            _ => (self.case.to_string(), self.statement.to_string()),
        };
        BenchGate { criterion: self.criterion.into(), case, statement, verdict }
    }

    /// The verdict of a case whose fusion report must list `count` members under `prefix` in its domains, skipped when the case did not run.
    fn fused(results: &BenchResults, case: &str, prefix: &str, count: usize) -> BenchVerdict {
        let Some(measurement) = results.measurement(case) else { return BenchVerdict::Skipped(results.reason_missing(&[case])) };
        let Some(plan) = measurement.fusion.as_ref().map(|report| &report.plan) else {
            return BenchVerdict::Skipped("the run fused nothing and reports no plan".to_string());
        };
        let fused = plan.domains.iter().flat_map(|domain| domain.members.iter()).filter(|member| member.starts_with(prefix)).count();
        if fused == count { BenchVerdict::Pass } else { BenchVerdict::Fail }
    }

    /// The verdict of the chosen mode of `case` against `bound` times the faster of its two forced modes, skipped when
    /// one of the three did not run.
    fn modes(results: &BenchResults, case: &str, bound: f64) -> BenchVerdict {
        let names = BenchGates::mode_names(case);
        let measured: Option<Vec<f64>> = names.iter().map(|name| results.measurement(name).map(|m| m.ns_per_cycle())).collect();
        let Some(measured) = measured else {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            return BenchVerdict::Skipped(results.reason_missing(&names));
        };
        BenchVerdict::at_most(measured[0], bound * measured[1].min(measured[2]))
    }

    /// The verdict of `numerator <= bound * denominator`, skipped when a case did not run.
    fn ratio(results: &BenchResults, numerator: &str, denominator: &str, per: Per, bound: f64) -> BenchVerdict {
        let (Some(top), Some(bottom)) = (results.measurement(numerator), results.measurement(denominator)) else {
            return BenchVerdict::Skipped(results.reason_missing(&[numerator, denominator]));
        };
        match per {
            Per::Element => BenchVerdict::at_most(top.ns_per_element(), bound * bottom.ns_per_element()),
            Per::Cycle => BenchVerdict::at_most(top.ns_per_cycle(), bound * bottom.ns_per_cycle()),
        }
    }
}

/// The gates of spec.md.
pub struct BenchGates;

impl BenchGates {
    /// Every gated criterion, in the order of the spec.
    pub fn declared() -> Vec<GateDeclaration> {
        let mut gates = vec![
            GateDeclaration { criterion: "DP-P1.1", case: "counter64", statement: "20000000 cycles under ulimit -v 2 GiB completes", rule: GateRule::Elsewhere("the capped run (DIGITAL_BENCH_LONG=1)") },
            GateDeclaration { criterion: "DP-P1.2", case: "counter64", statement: "peak(20M) - peak(2M) <= 16 MiB", rule: GateRule::Elsewhere("digital_bench_heap") },
            GateDeclaration { criterion: "DP-P1.3", case: "flops1000", statement: "peak(10000) - peak(1000) <= 16 MiB", rule: GateRule::Elsewhere("digital_bench_heap") },
            GateDeclaration { criterion: "DP-P2.1", case: "flops10000", statement: "ns/flop <= 1.5 * flops100", rule: GateRule::Ratio { numerator: "flops10000", denominator: "flops100", per: Per::Element, bound: 1.5 } },
            GateDeclaration { criterion: "DP-P2.2", case: "pipeline1000", statement: "ns/stage <= 1.5 * pipeline100", rule: GateRule::Ratio { numerator: "pipeline1000", denominator: "pipeline100", per: Per::Element, bound: 1.5 } },
            GateDeclaration { criterion: "DP-P2.3", case: "flops100000", statement: "ns/flop <= 1.5 * flops100", rule: GateRule::Ratio { numerator: "flops100000", denominator: "flops100", per: Per::Element, bound: 1.5 } },
            GateDeclaration { criterion: "DP-P3.3", case: "counter64,dpwm", statement: "allocations per device call < 0.01", rule: GateRule::Elsewhere("digital_bench_heap") },
            GateDeclaration { criterion: "DP-P4.1", case: "sparse10000", statement: "ns/cycle <= 1.2 * counter64", rule: GateRule::Ratio { numerator: "sparse10000", denominator: "counter64", per: Per::Cycle, bound: 1.2 } },
        ];
        gates.extend(BenchGates::trends());
        gates.push(GateDeclaration { criterion: "DP-P5.14", case: "dpwm", statement: "fused Dpwm, Never", rule: GateRule::Fused { case: "dpwm", prefix: "Top.pwm", count: 2 } });
        gates.push(GateDeclaration { criterion: "DP-P5.14", case: "pipeline100_require", statement: "fused 100/100", rule: GateRule::Fused { case: "pipeline100_require", prefix: "Top.st", count: 100 } });
        for case in BenchGates::MODE_CASES {
            gates.push(GateDeclaration { criterion: "DP-P6.4", case, statement: "chosen ns/cycle <= 1.1 * min(full, tracked)", rule: GateRule::Modes { case, bound: 1.1 } });
        }
        gates
    }

    /// The cases the bench also runs in both forced modes, for `DP-P6.4`.
    pub const MODE_CASES: [&'static str; 3] = ["fsm", "pipeline100", "flops1000"];

    /// The names of the three measurements of `case`: chosen, full, tracked.
    pub fn mode_names(case: &str) -> [String; 3] {
        [FusionModeRequest::Chosen, FusionModeRequest::Full, FusionModeRequest::Tracked].map(|mode| BenchRun::name_in(case, mode))
    }

    /// The trend gates of the three series at 1 000, 10 000 and 100 000.
    fn trends() -> Vec<GateDeclaration> {
        let mut gates = Vec::new();
        for series in ["flops", "pipeline", "chain"] {
            for size in [1_000, 10_000, 100_000] {
                gates.push(GateDeclaration { criterion: "DP-P5.11", case: series, statement: "ratio(N)/ratio(100) <= 1.5", rule: GateRule::Trend { series, size } });
            }
        }
        gates
    }
}
