//! What a timed run measures: the compile, the run (its cycle window, its setup and its teardown), the probe and the
//! memory, and the derived costs.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::fusion::FusionRunReport;
use piperine_parity::digital_cases::BenchCase;
use piperine_parity::digital_session::{BenchRunTime, BenchSession, DroppedRecords};
use piperine_plan::FusionModeRequest;

/// The process's resident memory, whose peak the bench resets before a case and reads after it.
pub struct PeakMemory;

impl PeakMemory {
    /// Restarts the peak (`VmHWM`) from the current resident size; a no-op where the kernel refuses.
    pub fn reset() {
        let _ = std::fs::write("/proc/self/clear_refs", "5");
    }

    /// The peak resident memory in MiB since the last reset (`VmHWM`), 0 when it cannot be read.
    pub fn mebibytes() -> f64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let kibibytes = status.lines().find_map(|line| line.strip_prefix("VmHWM:")).and_then(|value| value.trim().trim_end_matches("kB").trim().parse::<f64>().ok());
        kibibytes.map_or(0.0, |value| value / 1024.0)
    }
}

/// What one timed run measured.
#[derive(Clone, Debug)]
pub struct BenchMeasurement {
    /// The case's name.
    pub name: String,
    /// Clock cycles simulated.
    pub cycles: u64,
    /// Seconds of `Session::open` (the first one of the case: the compile, or the cache hit).
    pub compile_seconds: f64,
    /// Seconds of the run's cycle window (from the start's step to the last step), the best of the runs made.
    pub run_seconds: f64,
    /// Seconds of the best run's setup, up to the start's step: paid once per run.
    pub setup_seconds: f64,
    /// Seconds of the best run's teardown, after the last step: paid once per run.
    pub teardown_seconds: f64,
    /// The last value of the probe.
    pub probe: i128,
    /// Peak resident memory of the process over the first open and run, in MiB.
    pub peak_mebibytes: f64,
    /// Device calls per cycle of the case.
    pub calls_per_cycle: u64,
    /// The elements the cost scales with; 0 when the case is not a series.
    pub elements: u64,
    /// What the case's session said of its fusion; `None` for a case that was not run (a twin of the baseline).
    pub fusion: Option<FusionRunReport>,
}

impl BenchMeasurement {
    /// Nanoseconds of wall per clock cycle.
    pub fn ns_per_cycle(&self) -> f64 {
        self.run_seconds * 1e9 / self.cycles as f64
    }

    /// Nanoseconds of wall per device call: a cycle's wall shared over its calls.
    pub fn ns_per_call(&self) -> f64 {
        self.ns_per_cycle() / self.calls_per_cycle as f64
    }

    /// Nanoseconds per cycle and element (a flop update, a stage, a definition); the cycle's cost when the case has none.
    pub fn ns_per_element(&self) -> f64 {
        self.ns_per_cycle() / self.elements.max(1) as f64
    }
}

/// Runs a case through the host library and measures it.
pub struct BenchRun;

impl BenchRun {
    /// A run this long, in seconds, is not repeated: the best of three is for the cases that finish quickly.
    const REPEAT_LIMIT_SECONDS: f64 = 10.0;

    /// Runs `cycles` clock cycles of `case`, checks the probe, and repeats the run twice more when it was quick; the best run is kept.
    /// `compile_seconds` is the first open of the case, which the budget's probe made before the cache held its library.
    pub fn measure(case: &BenchCase, cycles: u64, compile_seconds: f64) -> BenchMeasurement {
        BenchRun::measure_in(case, cycles, compile_seconds, FusionModeRequest::Chosen)
    }

    /// As `measure`, every fused domain in the mode `mode` asks for; a forced mode's measurement is named
    /// `<case>@full` or `<case>@tracked`.
    pub fn measure_in(case: &BenchCase, cycles: u64, compile_seconds: f64, mode: FusionModeRequest) -> BenchMeasurement {
        PeakMemory::reset();
        let mut session = BenchSession::open_in(case, cycles, mode);
        let (table, first) = session.run(Rc::new(RefCell::new(DroppedRecords)));
        let probe = session.probe_value(&table);
        let peak_mebibytes = PeakMemory::mebibytes();
        let fusion = Some(session.fusion_report().clone());
        BenchRun::assert_probe(case, cycles, probe);
        let best = if first.whole < BenchRun::REPEAT_LIMIT_SECONDS { BenchRun::best_of_three(case, cycles, mode, first) } else { first };
        BenchMeasurement {
            name: BenchRun::name_in(&case.name, mode),
            cycles,
            compile_seconds,
            run_seconds: best.steps,
            setup_seconds: best.setup,
            teardown_seconds: best.teardown,
            probe,
            peak_mebibytes,
            calls_per_cycle: case.calls_per_cycle(),
            elements: case.elements,
            fusion,
        }
    }

    /// The best of `first` and two more runs, each on a fresh session (its compile is a cache hit): the one whose
    /// cycle window is the shortest, with its setup and teardown.
    fn best_of_three(case: &BenchCase, cycles: u64, mode: FusionModeRequest, first: BenchRunTime) -> BenchRunTime {
        let mut best = first;
        for _ in 0..2 {
            let mut session = BenchSession::open_in(case, cycles, mode);
            let (_, time) = session.run(Rc::new(RefCell::new(DroppedRecords)));
            if time.steps < best.steps {
                best = time;
            }
        }
        best
    }

    /// The name of the measurement of `case` in `mode`: the case's own for the chosen mode, else `<case>@<mode>`.
    pub fn name_in(case: &str, mode: FusionModeRequest) -> String {
        match mode {
            FusionModeRequest::Chosen => case.to_string(),
            FusionModeRequest::Full => format!("{case}@full"),
            FusionModeRequest::Tracked => format!("{case}@tracked"),
        }
    }

    /// Fails the target, naming the case, when the probe is not what the case's rule demands.
    fn assert_probe(case: &BenchCase, cycles: u64, probe: i128) {
        if let Some(expected) = case.expected_probe(cycles) {
            assert_eq!(probe, expected, "{}: probe `{}` after {cycles} cycles", case.name, case.probe);
        }
    }
}

/// What the probe runs of the budget found: the estimated seconds of the case and the seconds of its first open.
#[derive(Clone, Copy, Debug)]
pub struct BudgetEstimate {
    /// The estimated seconds of the whole run.
    pub seconds: f64,
    /// The seconds the first `Session::open` took: the front end, the compile and the bind.
    pub compile_seconds: f64,
}

/// The wall budget of a case: a probe run estimates the case, and a case over the budget is skipped.
pub struct BenchBudget {
    /// Seconds a case may take.
    pub seconds: f64,
}

impl BenchBudget {
    /// The budget of this process's environment: `DIGITAL_BENCH_BUDGET_S`, 600 by default.
    pub fn from_environment() -> BenchBudget {
        let seconds = std::env::var("DIGITAL_BENCH_BUDGET_S").ok().map(|text| text.parse::<f64>().expect("DIGITAL_BENCH_BUDGET_S is a number of seconds")).unwrap_or(600.0);
        BenchBudget { seconds }
    }

    /// The estimate of `cycles` cycles from two short probe runs (one cycle and three): the set-up the first holds, and the cost of a cycle the two differ by.
    /// The first probe is the first open of the case, so it also reports the compile.
    pub fn estimate(&self, case: &BenchCase, cycles: u64) -> BudgetEstimate {
        let (one, compile_seconds) = BenchBudget::probe_seconds(case, 1);
        let (three, _) = BenchBudget::probe_seconds(case, 3);
        let per_cycle = ((three - one) / 2.0).max(0.0);
        let setup = (one - per_cycle).max(0.0);
        BudgetEstimate { seconds: setup + per_cycle * cycles as f64, compile_seconds }
    }

    /// The seconds a run of `cycles` cycles takes, and the seconds its open took.
    fn probe_seconds(case: &BenchCase, cycles: u64) -> (f64, f64) {
        let mut session = BenchSession::open(case, cycles);
        let compile_seconds = session.compile_seconds;
        (session.run(Rc::new(RefCell::new(DroppedRecords))).1.whole, compile_seconds)
    }

    /// `Some(reason)` when the estimate is over the budget: the `SKIPPED` text.
    pub fn refusal(&self, estimated_seconds: f64) -> Option<String> {
        (estimated_seconds > self.seconds).then(|| format!("budget: estimated {estimated_seconds:.0} s"))
    }
}

#[cfg(test)]
mod tests {
    use super::{BenchBudget, BenchMeasurement};

    /// Builds the measurements the tests of this file read.
    struct Fixture;

    impl Fixture {
        /// A measurement of `run_seconds` over `cycles` cycles.
        fn measured(run_seconds: f64, cycles: u64) -> BenchMeasurement {
            BenchMeasurement { name: "case".into(), cycles, compile_seconds: 0.0, run_seconds, setup_seconds: 0.0, teardown_seconds: 0.0, probe: 0, peak_mebibytes: 0.0, calls_per_cycle: 10, elements: 4, fusion: None }
        }
    }

    #[test]
    fn the_costs_are_the_wall_shared_over_cycles_calls_and_elements() {
        let measurement = Fixture::measured(2.0, 1_000);
        assert_eq!(measurement.ns_per_cycle(), 2_000_000.0);
        assert_eq!(measurement.ns_per_call(), 200_000.0);
        assert_eq!(measurement.ns_per_element(), 500_000.0);
    }

    #[test]
    fn a_case_over_budget_is_refused_with_its_estimate() {
        let budget = BenchBudget { seconds: 600.0 };
        assert_eq!(budget.refusal(601.0).as_deref(), Some("budget: estimated 601 s"));
        assert_eq!(budget.refusal(600.0), None);
    }
}
