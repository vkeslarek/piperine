//! The gates of `front-end-scaling`: each a criterion, a case or a series, a rule and a verdict. The figures a gate judges
//! print on a `FIGURE` line before it; after the lines of a criterion one roll-up line with the case `all` says the worst.

use std::collections::BTreeMap;

use piperine_api::CompileStage;

use piperine_parity::marginal_cost::{MarginalCost, SeriesPoint};
use crate::measure::CompileMeasurement;
use crate::memory::MemoryLimit;

/// What a gate found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GateVerdict {
    /// The figure is inside the bound.
    Pass,
    /// The figure is outside the bound, or the case did not finish.
    Fail,
    /// The gate could not be judged, and says why; a skip is never a pass.
    Skipped(String),
}

impl GateVerdict {
    /// The word the `GATE` line ends with.
    pub fn text(&self) -> String {
        match self {
            GateVerdict::Pass => "PASS".to_string(),
            GateVerdict::Fail => "FAIL".to_string(),
            GateVerdict::Skipped(reason) => format!("SKIPPED ({reason})"),
        }
    }

    /// The verdict of a figure that must not exceed a bound.
    pub fn at_most(figure: f64, bound: f64) -> GateVerdict {
        if figure <= bound { GateVerdict::Pass } else { GateVerdict::Fail }
    }

    /// How bad a verdict is: a pass 0, a skip 1, a fail 2.
    fn severity(&self) -> u8 {
        match self {
            GateVerdict::Pass => 0,
            GateVerdict::Skipped(_) => 1,
            GateVerdict::Fail => 2,
        }
    }

    /// The worst of `verdicts`: a fail, else a skip, else a pass.
    pub fn worst(verdicts: &[GateVerdict]) -> GateVerdict {
        let mut worst = GateVerdict::Pass;
        for verdict in verdicts {
            if verdict.severity() > worst.severity() {
                worst = verdict.clone();
            }
        }
        worst
    }
}

/// One judged gate.
#[derive(Clone, Debug)]
pub struct CompileGate {
    /// The criterion, `FS-P5.1`.
    pub criterion: String,
    /// The case or the series, with what else says which gate of it: `flops cold`.
    pub case: String,
    /// The rule, as text.
    pub statement: String,
    /// The figures the verdict was judged on; `None` when there were none.
    pub figure: Option<String>,
    /// What was found.
    pub verdict: GateVerdict,
}

impl CompileGate {
    /// The `GATE` line.
    pub fn line(&self) -> String {
        format!("GATE {} {} {} {}", self.criterion, self.case, self.statement, self.verdict.text())
    }

    /// The `FIGURE` line that precedes the gate's line.
    pub fn figure_line(&self) -> Option<String> {
        self.figure.as_ref().map(|figure| format!("FIGURE {} {} {figure}", self.criterion, self.case))
    }

    /// Whether the gate failed.
    pub fn failed(&self) -> bool {
        self.verdict == GateVerdict::Fail
    }

    /// The roll-up of the gates of one criterion: the case `all`, the verdict of the worst.
    pub fn roll_up(criterion: &str, gates: &[CompileGate]) -> CompileGate {
        let verdicts: Vec<GateVerdict> = gates.iter().map(|gate| gate.verdict.clone()).collect();
        CompileGate { criterion: criterion.to_string(), case: "all".to_string(), statement: format!("worst of {}", gates.len()), figure: None, verdict: GateVerdict::worst(&verdicts) }
    }
}

/// What became of a case, as the gates read it.
#[derive(Clone, Debug)]
pub enum CaseResult {
    /// The case was measured.
    Measured(CompileMeasurement),
    /// The case was stopped over its budget.
    Skipped(String),
    /// The case did not finish: it was killed or it panicked.
    Failed(String),
}

/// Why a figure a gate needs is not there.
#[derive(Clone, Debug)]
pub enum Missing {
    /// The run did not select the case.
    Absent(String),
    /// The case was skipped over its budget.
    Skipped(String),
    /// The case did not finish.
    Failed(String),
}

impl Missing {
    /// The verdict of a gate that lacks its figure: a case that failed fails the gate; any other lack skips it.
    pub fn verdict(&self) -> GateVerdict {
        match self {
            Missing::Absent(reason) | Missing::Skipped(reason) => GateVerdict::Skipped(reason.clone()),
            Missing::Failed(_) => GateVerdict::Fail,
        }
    }

    /// The words the gate's statement carries for a case that is not there.
    pub fn reason(&self) -> &str {
        match self {
            Missing::Absent(reason) | Missing::Skipped(reason) | Missing::Failed(reason) => reason,
        }
    }
}

/// What every case of a run became, by name.
#[derive(Clone, Debug, Default)]
pub struct CaseResults {
    by_name: BTreeMap<String, CaseResult>,
}

impl CaseResults {
    /// Notes what became of `case`.
    pub fn record(&mut self, case: &str, result: CaseResult) {
        self.by_name.insert(case.to_string(), result);
    }

    /// The measurement of `case`, or why there is none.
    pub fn measured(&self, case: &str) -> Result<&CompileMeasurement, Missing> {
        match self.by_name.get(case) {
            Some(CaseResult::Measured(measurement)) => Ok(measurement),
            // the reason leads, so the line reads `SKIPPED (budget: ..., <case>)` as FS-P1 AC 5 words it
            Some(CaseResult::Skipped(reason)) => Err(Missing::Skipped(format!("{reason}, {case}"))),
            Some(CaseResult::Failed(reason)) => Err(Missing::Failed(format!("{case}: {reason}"))),
            None => Err(Missing::Absent(format!("no {case} in this run"))),
        }
    }

    /// The point `read` takes of each of `sizes` of `series`, in order.
    fn points(&self, series: &str, sizes: [usize; 3], read: &dyn Fn(&CompileMeasurement) -> f64) -> Result<[SeriesPoint; 3], Missing> {
        let point = |size: usize| self.measured(&format!("{series}{size}")).map(|measurement| SeriesPoint { size: size as f64, seconds: read(measurement) });
        Ok([point(sizes[0])?, point(sizes[1])?, point(sizes[2])?])
    }
}

/// The series of the compile bench, and the two FS-P6 judges at a million.
pub struct GateSeries;

impl GateSeries {
    /// The six series.
    pub const ALL: [&'static str; 6] = ["flops", "pipeline", "chain", "grid", "genflops", "aliasflops"];
    /// The two FS-P6 judges at a million elements. `genflops1000000` is a case of the bench, judged by
    /// `fusion-widening` (`GAPS.md` V20: the array of carriers fusion leaves out, bound one device per flop).
    pub const MILLION: [&'static str; 2] = ["flops", "grid"];
    /// The resident bytes per element FS-P6.5 allows at the end of a million open: the worst of the measured opens of
    /// `flops1000000` and `grid1000000`, rounded up to the next 512 bytes (`front-end-scaling` `gains.md`, § The FS-P6
    /// amendment).
    pub const RESIDENT_BYTES_PER_ELEMENT: f64 = 7168.0;
    /// The sizes of the marginal gates up to a hundred thousand.
    pub const DECADES: [usize; 3] = [1_000, 10_000, 100_000];
    /// The sizes of the marginal gates of the million.
    pub const UPPER_DECADES: [usize; 3] = [10_000, 100_000, 1_000_000];
}

/// The seconds a gate reads of a measurement.
type Reading = Box<dyn Fn(&CompileMeasurement) -> f64>;

/// Every gate of a run, judged over its results.
pub struct CompileGates<'a> {
    results: &'a CaseResults,
    memory: MemoryLimit,
}

impl<'a> CompileGates<'a> {
    /// The gates over `results`, the memory gate judged against `memory`.
    pub fn new(results: &'a CaseResults, memory: MemoryLimit) -> CompileGates<'a> {
        CompileGates { results, memory }
    }

    /// Every gate, criterion by criterion, each criterion's gates followed by its roll-up.
    pub fn all(&self) -> Vec<CompileGate> {
        let criteria = [
            ("FS-P2.1", self.stage_ratios("FS-P2.1", &[CompileStage::Load, CompileStage::Check, CompileStage::Elaborate])),
            ("FS-P3.1", self.stage_ratios("FS-P3.1", &[CompileStage::Plan, CompileStage::Print, CompileStage::Bind])),
            ("FS-P4.6", self.build_bounds()),
            ("FS-P5.1", self.open_ratios("FS-P5.1", &GateSeries::ALL, GateSeries::DECADES)),
            ("FS-P5.2", self.cold_bounds()),
            ("FS-P5.3", self.hundred_thousand_bounds()),
            ("FS-P6.1", self.million_bounds()),
            ("FS-P6.2", self.memory_gates()),
            ("FS-P6.3", self.open_ratios("FS-P6.3", &GateSeries::MILLION, GateSeries::UPPER_DECADES)),
            ("FS-P6.4", self.transients()),
            ("FS-P6.5", self.resident_bounds()),
            ("FS-NN.3", self.alias_ratio()),
        ];
        let mut gates = Vec::new();
        for (criterion, mut own) in criteria {
            let roll_up = CompileGate::roll_up(criterion, &own);
            own.push(roll_up);
            gates.extend(own);
        }
        gates
    }

    /// The gate over three sizes of a series whose seconds `read` takes: the marginal cost of the upper decade at most `bound`
    /// times the lower one; `floor` lets a figure under 0.1 s at the largest size pass; the lower decade is resolved to
    /// `resolution` of the time at its upper size (0: the clock alone).
    fn ratio_gate(&self, criterion: &str, label: String, spec: (&str, [usize; 3]), read: &dyn Fn(&CompileMeasurement) -> f64, (bound, floor, resolution): (f64, bool, f64)) -> CompileGate {
        let sizes = spec.1;
        let statement = format!("marginal({},{}) <= {bound} * marginal({},{})", sizes[1], sizes[2], sizes[0], sizes[1]);
        match self.results.points(spec.0, sizes, read) {
            Ok([low, mid, high]) => {
                let marginal = MarginalCost::over(low, mid, high).resolved_to(resolution);
                let figure = marginal.figure();
                let verdict = if marginal.holds(bound, floor) { GateVerdict::Pass } else { GateVerdict::Fail };
                CompileGate { criterion: criterion.to_string(), case: label, statement, figure: Some(figure), verdict }
            }
            Err(missing) => CompileGate { criterion: criterion.to_string(), case: label, statement, figure: Some(missing.reason().to_string()), verdict: missing.verdict() },
        }
    }

    /// The gate of one figure of one case that must not exceed `bound` seconds.
    fn bound_gate(&self, criterion: &str, (label, case): (String, String), (read, bound): (&dyn Fn(&CompileMeasurement) -> f64, f64)) -> CompileGate {
        let statement = format!("<= {bound} s");
        match self.results.measured(&case) {
            Ok(measurement) => {
                let seconds = read(measurement);
                CompileGate { criterion: criterion.to_string(), case: label, statement, figure: Some(format!("seconds={seconds:.3}")), verdict: GateVerdict::at_most(seconds, bound) }
            }
            Err(missing) => CompileGate { criterion: criterion.to_string(), case: label, statement, figure: Some(missing.reason().to_string()), verdict: missing.verdict() },
        }
    }

    /// The marginal-cost gates of each stage of `stages` for each series: at most 2.0, a stage under 0.1 s at 100 000 passes.
    fn stage_ratios(&self, criterion: &str, stages: &[CompileStage]) -> Vec<CompileGate> {
        let mut gates = Vec::new();
        for series in GateSeries::ALL {
            for &stage in stages {
                let read = move |measurement: &CompileMeasurement| measurement.stage(stage);
                gates.push(self.ratio_gate(criterion, format!("{series} {}", stage.name()), (series, GateSeries::DECADES), &read, (2.0, true, 0.0)));
            }
        }
        gates
    }

    /// The marginal-cost gates of the cold and of the warm open of each series in `series`: at most 1.5, the lower decade
    /// resolved to [`MarginalCost::OPEN_RELATIVE_RESOLUTION`] of the open at its upper size.
    fn open_ratios(&self, criterion: &str, series: &[&str], sizes: [usize; 3]) -> Vec<CompileGate> {
        let readings: [(&str, Reading); 2] = [("cold", Box::new(|measurement| measurement.cold_seconds)), ("warm", Box::new(|measurement| measurement.warm_seconds))];
        let mut gates = Vec::new();
        for name in series {
            for (which, read) in &readings {
                gates.push(self.ratio_gate(criterion, format!("{name} {which}"), (name, sizes), read.as_ref(), (1.5, false, MarginalCost::OPEN_RELATIVE_RESOLUTION)));
            }
        }
        gates
    }

    /// FS-P4.6: the build stage of a cold open at 100 000 at most 8 s, for each series.
    fn build_bounds(&self) -> Vec<CompileGate> {
        let read = |measurement: &CompileMeasurement| measurement.stage(CompileStage::Build);
        GateSeries::ALL.iter().map(|series| self.bound_gate("FS-P4.6", (format!("{series} build"), format!("{series}100000")), (&read, 8.0))).collect()
    }

    /// FS-P5.2: the cold open at 10 000 at most 5 s, for each series.
    fn cold_bounds(&self) -> Vec<CompileGate> {
        let read = |measurement: &CompileMeasurement| measurement.cold_seconds;
        GateSeries::ALL.iter().map(|series| self.bound_gate("FS-P5.2", (format!("{series}10000 cold"), format!("{series}10000")), (&read, 5.0))).collect()
    }

    /// FS-P5.3: the cold open at 100 000 at most 30 s and the warm one at most 20 s, for each series.
    fn hundred_thousand_bounds(&self) -> Vec<CompileGate> {
        let cold = |measurement: &CompileMeasurement| measurement.cold_seconds;
        let warm = |measurement: &CompileMeasurement| measurement.warm_seconds;
        let mut gates = Vec::new();
        for series in GateSeries::ALL {
            gates.push(self.bound_gate("FS-P5.3", (format!("{series}100000 cold"), format!("{series}100000")), (&cold, 30.0)));
            gates.push(self.bound_gate("FS-P5.3", (format!("{series}100000 warm"), format!("{series}100000")), (&warm, 20.0)));
        }
        gates
    }

    /// FS-P6.1: the cold open of a million at most 300 s and the warm one at most 200 s, for the two series.
    fn million_bounds(&self) -> Vec<CompileGate> {
        let cold = |measurement: &CompileMeasurement| measurement.cold_seconds;
        let warm = |measurement: &CompileMeasurement| measurement.warm_seconds;
        let mut gates = Vec::new();
        for series in GateSeries::MILLION {
            gates.push(self.bound_gate("FS-P6.1", (format!("{series}1000000 cold"), format!("{series}1000000")), (&cold, 300.0)));
            gates.push(self.bound_gate("FS-P6.1", (format!("{series}1000000 warm"), format!("{series}1000000")), (&warm, 200.0)));
        }
        gates
    }

    /// FS-P6.2: each million case completes in a control group whose memory limit is at most 16 GiB; the limit and the peak print.
    /// Outside such a group the gate is skipped.
    fn memory_gates(&self) -> Vec<CompileGate> {
        let statement = format!("completes within a memory limit of {} GiB", MemoryLimit::GATE_BYTES >> 30);
        GateSeries::MILLION
            .iter()
            .map(|series| {
                let case = format!("{series}1000000");
                // `peak_bytes` is the whole group's (both cases share the one control group); `peak_kb` is this case's own process
                let own = self.results.measured(&case).map_or("none".to_string(), |measurement| measurement.peak_kibibytes.to_string());
                let figure = format!("limit_bytes={} peak_bytes={} peak_kb={own}", self.memory.limit_bytes.map_or("none".to_string(), |v| v.to_string()), self.memory.peak_bytes.map_or("none".to_string(), |v| v.to_string()));
                let verdict = match (self.memory.limit_bytes, self.memory.is_gate_group(), self.results.measured(&case)) {
                    (None, ..) => GateVerdict::Skipped("no memory limit".to_string()),
                    (Some(_), false, _) => GateVerdict::Skipped(format!("the memory limit is over {} GiB", MemoryLimit::GATE_BYTES >> 30)),
                    (Some(_), true, Ok(_)) => GateVerdict::Pass,
                    (Some(_), true, Err(missing)) => missing.verdict(),
                };
                CompileGate { criterion: "FS-P6.2".to_string(), case, statement: statement.clone(), figure: Some(figure), verdict }
            })
            .collect()
    }

    /// FS-P6.4: after a million-element open a transient of ten cycles completes and its probe equals the cycle count.
    fn transients(&self) -> Vec<CompileGate> {
        GateSeries::MILLION
            .iter()
            .map(|series| {
                let case = format!("{series}1000000");
                let statement = "probe = 10 after 10 cycles".to_string();
                let (figure, verdict) = match self.results.measured(&case) {
                    Ok(measurement) => match measurement.probe {
                        Some(probe) => (format!("probe={probe}"), if probe == 10 { GateVerdict::Pass } else { GateVerdict::Fail }),
                        None => ("no transient ran".to_string(), GateVerdict::Skipped("no transient ran".to_string())),
                    },
                    Err(missing) => (missing.reason().to_string(), missing.verdict()),
                };
                CompileGate { criterion: "FS-P6.4".to_string(), case, statement, figure: Some(figure), verdict }
            })
            .collect()
    }

    /// FS-P6.5: the resident bytes of the process at the end of the open of a million case, per element, at most
    /// [`GateSeries::RESIDENT_BYTES_PER_ELEMENT`].
    fn resident_bounds(&self) -> Vec<CompileGate> {
        GateSeries::MILLION
            .iter()
            .map(|series| {
                let case = format!("{series}1000000");
                let statement = format!("resident bytes per element <= {}", GateSeries::RESIDENT_BYTES_PER_ELEMENT);
                let (figure, verdict) = match self.results.measured(&case) {
                    Ok(measurement) => {
                        let per_element = measurement.resident_kibibytes as f64 * 1024.0 / measurement.size.max(1) as f64;
                        (format!("bytes_per_element={per_element:.0}"), GateVerdict::at_most(per_element, GateSeries::RESIDENT_BYTES_PER_ELEMENT))
                    }
                    Err(missing) => (missing.reason().to_string(), missing.verdict()),
                };
                CompileGate { criterion: "FS-P6.5".to_string(), case, statement, figure: Some(figure), verdict }
            })
            .collect()
    }

    /// FS-NN.3: the front end (load, check, elaborate) of `aliasflops` adds per element between 10 000 and 100 000 at most 1.5
    /// times what it adds for `flops`.
    fn alias_ratio(&self) -> Vec<CompileGate> {
        let statement = "front_end_marginal(10000,100000) <= 1.5 * flops".to_string();
        let marginal = |series: &str| {
            let front_end = |measurement: &CompileMeasurement| measurement.stage(CompileStage::Load) + measurement.stage(CompileStage::Check) + measurement.stage(CompileStage::Elaborate);
            let low = self.results.measured(&format!("{series}10000")).map(|measurement| SeriesPoint { size: 10_000.0, seconds: front_end(measurement) })?;
            let high = self.results.measured(&format!("{series}100000")).map(|measurement| SeriesPoint { size: 100_000.0, seconds: front_end(measurement) })?;
            Ok::<f64, Missing>(MarginalCost::between(low, high))
        };
        let (figure, verdict) = match (marginal("aliasflops"), marginal("flops")) {
            (Ok(aliased), Ok(direct)) => (format!("aliasflops={aliased:.3e} flops={direct:.3e}"), GateVerdict::at_most(aliased, 1.5 * direct)),
            (Err(missing), _) | (_, Err(missing)) => (missing.reason().to_string(), missing.verdict()),
        };
        vec![CompileGate { criterion: "FS-NN.3".to_string(), case: "aliasflops".to_string(), statement, figure: Some(figure), verdict }]
    }

    /// The stage gates (FS-P2.1 and FS-P3.1) of the stages up to `last`, the only ones an open that stopped after `last` can judge.
    pub fn stage_gates_until(gates: Vec<CompileGate>, last: CompileStage) -> Vec<CompileGate> {
        let judged = |gate: &CompileGate| {
            let stage = gate.case.rsplit(' ').next().and_then(|word| CompileStage::ALL.into_iter().find(|stage| stage.name() == word));
            matches!(gate.criterion.as_str(), "FS-P2.1" | "FS-P3.1") && stage.is_some_and(|stage| stage as usize <= last as usize)
        };
        gates.into_iter().filter(judged).collect()
    }

    /// Whether the target exits non-zero: a failed gate under the gate flag.
    pub fn exits_non_zero(gates: &[CompileGate], gate_on: bool) -> bool {
        gate_on && gates.iter().any(CompileGate::failed)
    }
}

#[cfg(test)]
mod tests {
    use piperine_api::CompileStage;

    use piperine_parity::digital_cases::{CompileCaseId, CompileSeries};

    use super::{CaseResult, CaseResults, CompileGate, CompileGates, GateVerdict};
    use crate::measure::CompileMeasurement;
    use crate::memory::MemoryLimit;
    use crate::report::CompileLine;
    use crate::selection::CompileSelection;

    /// The results the tests of this file judge.
    struct Results;

    impl Results {
        /// A measurement of `series` at `size` whose cold open takes `cold` and whose stages take `stage` each.
        fn measurement(series: &str, size: u64, cold: f64, stage: f64) -> CompileMeasurement {
            CompileMeasurement {
                case: format!("{series}{size}"),
                size,
                cold_seconds: cold,
                warm_seconds: cold / 2.0,
                stage_seconds: [stage; 8],
                source_bytes: 0,
                table_bytes: 0,
                peak_kibibytes: 0,
                resident_kibibytes: 1_000,
                probe: Some(10),
            }
        }

        /// `flops` at 1 000, 10 000 and 100 000 whose cold open is `fixed + each * n`.
        fn linear(fixed: f64, each: f64) -> CaseResults {
            let mut results = CaseResults::default();
            for size in [1_000u64, 10_000, 100_000] {
                let seconds = fixed + each * size as f64;
                results.record(&format!("flops{size}"), CaseResult::Measured(Results::measurement("flops", size, seconds, 0.0)));
            }
            results
        }

        /// The gates of `results` with no memory limit.
        fn gates(results: &CaseResults) -> Vec<CompileGate> {
            CompileGates::new(results, MemoryLimit::none()).all()
        }

        /// The gates of the criterion `criterion` of the series `flops`.
        fn of<'a>(gates: &'a [CompileGate], criterion: &str, case: &str) -> Vec<&'a CompileGate> {
            gates.iter().filter(|gate| gate.criterion == criterion && gate.case == case).collect()
        }
    }

    #[test]
    fn a_pair_of_sizes_prints_one_gate_line_per_criterion() {
        // FS-P5.1 over flops: one cold gate, one warm gate and one roll-up, each a single GATE line; the cold gate's FIGURE line precedes it
        let gates = Results::gates(&Results::linear(0.5, 0.00001));
        let cold = Results::of(&gates, "FS-P5.1", "flops cold");
        assert_eq!(cold.len(), 1, "one cold gate for flops");
        assert_eq!(Results::of(&gates, "FS-P5.1", "flops warm").len(), 1);
        assert_eq!(Results::of(&gates, "FS-P5.1", "all").len(), 1, "one roll-up for the criterion");
        let line = cold[0].line();
        assert_eq!(line, "GATE FS-P5.1 flops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS");
        assert!(cold[0].figure_line().expect("a figure").starts_with("FIGURE FS-P5.1 flops cold T(1000)="), "{:?}", cold[0].figure_line());
        assert_eq!(Results::of(&gates, "FS-P5.1", "all")[0].verdict, GateVerdict::Skipped("no pipeline1000 in this run".to_string()), "the roll-up is the worst: the series that were not run skip");
    }

    #[test]
    fn a_failed_gate_fails_the_target_under_the_gate_flag() {
        // the quadratic cold open fails FS-P5.1; under COMPILE_BENCH_GATE=1 the target exits non-zero, without it it does not
        let mut results = CaseResults::default();
        for size in [1_000u64, 10_000, 100_000] {
            let seconds = 1e-6 * (size * size) as f64;
            results.record(&format!("flops{size}"), CaseResult::Measured(Results::measurement("flops", size, seconds, 0.0)));
        }
        let gates = Results::gates(&results);
        assert!(Results::of(&gates, "FS-P5.1", "flops cold")[0].failed());
        assert!(CompileGates::exits_non_zero(&gates, true));
        assert!(!CompileGates::exits_non_zero(&gates, false));
        assert!(!CompileGates::exits_non_zero(&Results::gates(&Results::linear(0.5, 0.00001)), true), "a skip is no failure");
    }

    #[test]
    fn a_case_over_its_budget_skips_the_gates_that_need_it_and_is_never_passed() {
        // FS-P1 AC 5: a case the budget stopped prints `SKIPPED (budget: ...)` for every gate that needs it
        let mut results = CaseResults::default();
        results.record("flops1000", CaseResult::Measured(Results::measurement("flops", 1_000, 0.1, 0.0)));
        results.record("flops10000", CaseResult::Skipped("budget: over 600 s".to_string()));
        results.record("flops100000", CaseResult::Measured(Results::measurement("flops", 100_000, 10.0, 0.0)));
        let gates = Results::gates(&results);
        let cold = Results::of(&gates, "FS-P5.1", "flops cold");
        assert_eq!(cold[0].verdict, GateVerdict::Skipped("budget: over 600 s, flops10000".to_string()));
        assert!(cold[0].line().ends_with("SKIPPED (budget: over 600 s, flops10000)"), "{}", cold[0].line());
        assert!(!cold[0].failed(), "a skip is not a failure");
        assert_eq!(Results::of(&gates, "FS-P5.1", "all")[0].verdict.severity(), 1, "the roll-up is a skip, never a pass");
        assert!(!CompileGates::exits_non_zero(&gates, true), "a skip does not fail the target");
    }

    #[test]
    fn outside_a_limited_group_the_memory_gate_is_skipped() {
        // FS-P6.2: no memory limit skips the gate with that reason; a limit of 16 GiB passes a case that completed; a case that did not fails
        let mut results = CaseResults::default();
        results.record("flops1000000", CaseResult::Measured(CompileMeasurement { peak_kibibytes: 1234, ..Results::measurement("flops", 1_000_000, 100.0, 1.0) }));
        results.record("grid1000000", CaseResult::Failed("killed by signal 9 after 90 s".to_string()));
        let unlimited = CompileGates::new(&results, MemoryLimit::none()).all();
        let skipped = Results::of(&unlimited, "FS-P6.2", "flops1000000");
        assert_eq!(skipped[0].verdict, GateVerdict::Skipped("no memory limit".to_string()));
        assert!(skipped[0].line().ends_with("SKIPPED (no memory limit)"), "{}", skipped[0].line());
        let limited = MemoryLimit { limit_bytes: Some(MemoryLimit::GATE_BYTES), peak_bytes: Some(4_000_000_000) };
        let judged = CompileGates::new(&results, limited).all();
        assert_eq!(Results::of(&judged, "FS-P6.2", "flops1000000")[0].verdict, GateVerdict::Pass);
        assert_eq!(Results::of(&judged, "FS-P6.2", "grid1000000")[0].verdict, GateVerdict::Fail, "a case killed for memory is a failure with its size");
        assert!(Results::of(&judged, "FS-P6.2", "flops1000000")[0].figure.as_deref().is_some_and(|figure| figure.contains("peak_bytes=4000000000")), "the peak prints");
        assert!(Results::of(&judged, "FS-P6.2", "flops1000000")[0].figure.as_deref().is_some_and(|figure| figure.ends_with("peak_kb=1234")), "the case's own peak prints beside the group's");
        assert!(Results::of(&judged, "FS-P6.2", "grid1000000")[0].figure.as_deref().is_some_and(|figure| figure.ends_with("peak_kb=none")), "a case with no measurement has no peak of its own");
    }

    #[test]
    fn the_measured_only_cases_print_and_gate_nothing() {
        // `modules` and `ladder` at 1 000 and 10 000: each prints its COMPILE line, no GATE or FIGURE line names it, and
        // an empty selection runs neither (they run when COMPILE_BENCH names them)
        let ids: Vec<CompileCaseId> = CompileSeries::ids().into_iter().filter(CompileCaseId::measured_only).collect();
        let names: Vec<String> = ids.iter().map(CompileCaseId::name).collect();
        assert_eq!(names, ["modules1000", "modules10000", "ladder1000", "ladder10000"]);
        let mut results = CaseResults::default();
        for id in &ids {
            let measurement = Results::measurement(id.series.name(), id.size as u64, 1.0, 0.1);
            assert!(CompileLine::text(&measurement).starts_with(&format!("COMPILE {} n={} ", id.name(), id.size)), "{}", CompileLine::text(&measurement));
            results.record(&id.name(), CaseResult::Measured(measurement));
        }
        for gate in Results::gates(&results) {
            let text = format!("{} {}", gate.line(), gate.figure_line().unwrap_or_default());
            assert!(!text.contains("modules") && !text.contains("ladder"), "{text}");
        }
        let everything = CompileSelection::from_text(None, (true, true), None, None);
        assert!(ids.iter().all(|id| !everything.admits(id)), "an empty selection runs no measured-only case");
        let named = CompileSelection::from_text(Some("modules,ladder10000"), (false, false), None, None);
        assert_eq!(ids.iter().filter(|id| named.admits(id)).map(CompileCaseId::name).collect::<Vec<_>>(), ["modules1000", "modules10000", "ladder10000"]);
    }

    #[test]
    fn the_stage_gates_have_a_floor_and_the_open_gates_have_none() {
        // the stage gates (FS-P2.1, FS-P3.1) let a stage under 0.1 s at 100 000 pass; the open gate has no floor
        let mut results = CaseResults::default();
        for size in [1_000u64, 10_000, 100_000] {
            let tiny = 1e-12 * (size * size) as f64;
            results.record(&format!("flops{size}"), CaseResult::Measured(Results::measurement("flops", size, tiny, tiny)));
        }
        let gates = Results::gates(&results);
        for stage in [CompileStage::Load, CompileStage::Check, CompileStage::Elaborate] {
            assert_eq!(Results::of(&gates, "FS-P2.1", &format!("flops {}", stage.name()))[0].verdict, GateVerdict::Pass, "{}", stage.name());
        }
        assert!(Results::of(&gates, "FS-P5.1", "flops cold")[0].failed(), "the open's own slope is judged whatever its size");
    }
}
