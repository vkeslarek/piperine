//! Scope: an on-demand benchmark of the compile path, not a correctness test (`front-end-scaling`): each case of
//! the six series (`flops`, `pipeline`, `chain`, `grid`, `genflops`, `aliasflops`) is opened cold, against an empty
//! cache that already holds the ABI crate's build, then warm. Every case prints one `COMPILE` line with the seconds of
//! the open and of each of its stages, the bytes it generated and the memory it peaked at.
//!
//! Run it in release, by name (`test = false`, registered in `suite_hygiene.rs`), alone on the machine:
//!
//! ```sh
//! cargo test --release -p piperine-api --test compile_bench -- --nocapture
//! ```
//!
//! `COMPILE_BENCH=<name,...>` selects cases by name or by series; `COMPILE_BENCH_HEAVY=1` admits the 100 000 cases and
//! `COMPILE_BENCH_MILLION=1` the 1 000 000 ones; `COMPILE_BENCH_UNTIL=<stage>` stops each open after that stage (stage
//! gates only); `COMPILE_BENCH_BUDGET_S` (default 600) bounds a case, which then prints `SKIPPED (budget: ...)` and is
//! never counted as passed; `COMPILE_BENCH_GATE=1` makes a `FAIL` gate fail the target (the `FIGURE` and `GATE` lines of
//! `front-end-scaling` print after the cases, under any setting). Each case runs in a process of its own, so a case the budget stops or the kernel kills
//! takes nothing else with it.
#![cfg(unix)]

mod gate;
mod marginal;
mod measure;
mod memory;
mod outcome;
mod report;
mod selection;

use gate::{CaseResults, CompileGates};
use measure::{BaseCache, CompileRun};
use memory::MemoryLimit;
use outcome::{CaseOutcome, CaseProcess};
use piperine_parity::digital_cases::{BenchSeries, CompileSeries, SeriesKind};
use report::CompileLine;
use selection::CompileSelection;

/// The test the parent bench runs a case through: it reads the case from `COMPILE_BENCH_CASE`, measures it and prints its line.
#[test]
fn the_compile_bench_case() {
    let Some(name) = std::env::var_os("COMPILE_BENCH_CASE") else {
        println!("SKIP: the compile bench case runs under `the_compile_bench`, which names its case");
        return;
    };
    let name = name.to_string_lossy().into_owned();
    let case = CompileSeries::named(&name).unwrap_or_else(|| panic!("no case named {name}"));
    let selection = CompileSelection::from_environment();
    let measurement = CompileRun::measure(&case, selection.until, &BaseCache::directory());
    println!("{}", CompileLine::text(&measurement));
}

/// Runs every selected case in a process of its own and prints its line; fails when a case failed.
#[test]
fn the_compile_bench() {
    let selection = CompileSelection::from_environment();
    let cases = CompileSeries::ids().into_iter().filter(|id| selection.admits(id)).collect::<Vec<_>>();
    if cases.is_empty() {
        println!("SKIP: COMPILE_BENCH selects no case");
        return;
    }
    BaseCache::seed(&BenchSeries { kind: SeriesKind::Flops }.case(BenchSeries::ROW_SIZE));
    let outcomes: Vec<CaseOutcome> = cases.iter().map(|id| CaseProcess::new(&id.name(), selection.budget_seconds).run()).collect();
    let mut results = CaseResults::default();
    for outcome in &outcomes {
        println!("{}", outcome.line());
        results.record(outcome.case(), outcome.result());
    }
    let mut gates = CompileGates::new(&results, MemoryLimit::read()).all();
    if let Some(last) = selection.until {
        gates = CompileGates::stage_gates_until(gates, last);
    }
    for gate in &gates {
        gate.figure_line().iter().for_each(|figure| println!("{figure}"));
        println!("{}", gate.line());
    }
    let failed: Vec<&str> = outcomes.iter().filter(|outcome| outcome.failed()).map(CaseOutcome::case).collect();
    assert!(failed.is_empty(), "cases that failed: {failed:?}");
    let gate_on = std::env::var("COMPILE_BENCH_GATE").is_ok_and(|text| text == "1");
    assert!(!CompileGates::exits_non_zero(&gates, gate_on), "a gate failed under COMPILE_BENCH_GATE=1");
}
