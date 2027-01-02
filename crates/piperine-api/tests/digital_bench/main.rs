//! Scope: an on-demand benchmark of digital-only designs, compiled (`digital-performance`),
//! not a correctness test: no analog unknown anywhere. Each case is MSL generated here, compiled once, then one
//! transient is timed; every case prints one `CASE` line (ns per cycle and per call beside the baseline of the
//! feature's first run, the Verilator twin of the same session, the ratio, peak memory), and the run ends with the
//! `PRINT`, `SERIES` and `GATE` lines of spec.md. The probe of a case is checked against the cycle count, so a case
//! that stopped early fails.
//!
//! Run it in release, by name (`test = false`, registered in `suite_hygiene.rs`), alone on the machine:
//!
//! ```sh
//! cargo test --release -p piperine-api --test digital_bench -- --nocapture
//! ```
//!
//! `DIGITAL_BENCH=<prefix,...>` selects cases by name prefix; `DIGITAL_BENCH_CYCLES=<n>` overrides the cycles;
//! `DIGITAL_BENCH_HEAVY=1` adds the 100 000 cases; `DIGITAL_BENCH_BUDGET_S` (default 600) is the wall a case may
//! take, above it the case prints `SKIPPED (budget: ...)`; `DIGITAL_BENCH_GATE=1` makes a `FAIL` gate fail the
//! target; `DIGITAL_BENCH_LONG=1` adds the capped 20 000 000-cycle run of `counter64`. The cases of
//! `DP-P6.4` (`fsm`, `pipeline100`, `flops1000`) also run with every domain forced `Full` and `Tracked`, as the cases
//! `<case>@full` and `<case>@tracked`; `DIGITAL_BENCH_MODES=1` does so for every selected case.
#![cfg(unix)]

mod baseline;
mod capped;
mod gate;
mod measure;
mod quiet_waits;
mod report;
mod results;
mod verilator;

use baseline::BenchBaseline;
use gate::{BenchGate, BenchGates};
use piperine_plan::FusionModeRequest;
use capped::BenchCappedRun;
use piperine_parity::digital_cases::{BenchCase, BenchCases, BenchSelection, BenchSeries};
use measure::{BenchBudget, BenchRun};
use report::BenchReport;
use results::BenchResults;
use verilator::{BenchTrend, VerilatorTwins};

/// One process of the bench: the selection, the twins, the cases in order, and the report.
struct BenchProcess;

impl BenchProcess {
    /// Measures every selected case, printing its line as soon as it is known.
    fn run_cases(selection: &BenchSelection, trend: &BenchTrend, baseline: &BenchBaseline) -> BenchResults {
        let budget = BenchBudget::from_environment();
        let mut results = BenchResults::default();
        for case in BenchCases::selected(selection) {
            BenchProcess::run_case(&case, selection, &budget, trend, baseline, &mut results);
        }
        results
    }

    /// Runs one case unless it is over the budget, and prints its line.
    fn run_case(case: &BenchCase, selection: &BenchSelection, budget: &BenchBudget, trend: &BenchTrend, baseline: &BenchBaseline, results: &mut BenchResults) {
        let cycles = selection.cycles_of(case);
        let estimate = budget.estimate(case, cycles);
        if let Some(reason) = budget.refusal(estimate.seconds) {
            println!("{}", BenchReport::skipped_line(case, &format!("{reason}, compile {:.1} s", estimate.compile_seconds)));
            results.skipped(&case.name, reason);
            return;
        }
        let measurement = BenchRun::measure(case, cycles, estimate.compile_seconds);
        results.measured(measurement.clone());
        println!("{}", BenchReport::new(results, baseline, trend).case_line(&measurement));
        if BenchGates::MODE_CASES.contains(&case.name.as_str()) || std::env::var("DIGITAL_BENCH_MODES").is_ok_and(|text| text == "1") {
            for mode in [FusionModeRequest::Full, FusionModeRequest::Tracked] {
                let forced = BenchRun::measure_in(case, cycles, estimate.compile_seconds, mode);
                results.measured(forced.clone());
                println!("{}", BenchReport::new(results, baseline, trend).case_line(&forced));
            }
        }
    }
}

#[test]
fn digital_throughput() {
    let selection = BenchSelection::from_environment();
    let names: Vec<String> = BenchCases::selected(&selection).into_iter().map(|case| case.name).collect();
    let trend = BenchTrend::over(VerilatorTwins::of_session(&names));
    let baseline = BenchBaseline::read();
    let results = BenchProcess::run_cases(&selection, &trend, &baseline);
    let report = BenchReport::new(&results, &baseline, &trend);
    report.print_lines().iter().chain(report.series_lines().iter()).for_each(|line| println!("{line}"));
    let mut gates = report.gates();
    if BenchCappedRun::is_asked() {
        gates.retain(|gate| gate.criterion != "DP-P1.1");
        gates.insert(0, BenchCappedRun::gate());
    }
    gates.iter().for_each(|gate| println!("{}", gate.line()));
    println!("{}", BenchGate::roll_up(&gates).line());
    let gate_on = std::env::var("DIGITAL_BENCH_GATE").is_ok_and(|text| text == "1");
    assert!(!BenchReport::exits_non_zero(&gates, gate_on), "a gate failed under DIGITAL_BENCH_GATE=1");
}

#[test]
fn every_case_names_its_probe_and_its_calls_per_cycle() {
    let cases = BenchCases::all();
    assert!(cases.iter().all(|case| !case.probe.is_empty() && case.calls_per_cycle() > 0), "a case without a probe or without calls");
    for series in BenchSeries::all() {
        let sizes = series.sizes();
        assert!(sizes.windows(2).all(|pair| pair[0] < pair[1]), "{}: sizes ascend", series.name());
        for &size in sizes {
            let case = BenchCases::named(&format!("{}{size}", series.name())).expect("a case per size");
            assert_eq!(case.heavy, size >= 100_000, "{}: only the 100 000 cases are heavy", case.name);
        }
    }
    assert_eq!(BenchCases::named("counter64").expect("counter64").cycles, 200_000);
}
