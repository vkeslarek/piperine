//! Scope: the memory and allocation gates of the digital bench (`digital-performance`), under the counting allocator
//! of `piperine-heap-fixtures`. The allocator is the whole process's, so these gates are a target of their own: it
//! shares the cases of `digital_bench` and times nothing. `GATE DP-P1.2` and `GATE DP-P1.3` are the peak live bytes of
//! two run lengths of one case, `GATE DP-P3.3` the heap allocations per device call over 10 000 cycles after 1 000
//! warm-up cycles, with a sink that drops records. The long runs of the first two (2 000 000 and 20 000 000 cycles of
//! `counter64`, 1 000 and 10 000 of `flops1000`) are behind `DIGITAL_BENCH_LONG=1`; without it the same gates print
//! `SKIPPED` and the figure of shorter runs is printed beside them. `DIGITAL_BENCH_GATE=1` makes a `FAIL` fail the target.
//!
//! Run it in release, by name (`test = false`, registered in `suite_hygiene.rs`), alone on the machine:
//!
//! ```sh
//! cargo test --release -p piperine-api --test digital_bench_heap -- --nocapture
//! ```
#![cfg(unix)]

use std::cell::RefCell;
use std::rc::Rc;

use piperine_parity::digital_cases::{BenchCase, BenchCases, BenchSelection};
use piperine_heap_fixtures::HeapCounter;
use piperine_parity::digital_session::{BenchSession, DroppedRecords};

/// The counting allocator of the target: one for the process.
#[global_allocator]
static HEAP: HeapCounter = HeapCounter::new();

/// What a heap gate found.
#[derive(Clone, Debug, PartialEq, Eq)]
enum HeapVerdict {
    /// Inside the bound.
    Pass,
    /// Outside the bound.
    Fail,
    /// Not judged, with the reason; never a pass.
    Skipped(&'static str),
}

impl HeapVerdict {
    /// The verdict of a figure that must stay below a bound.
    fn below(figure: f64, bound: f64) -> HeapVerdict {
        if figure <= bound { HeapVerdict::Pass } else { HeapVerdict::Fail }
    }

    /// The word a `GATE` line ends with.
    fn text(&self) -> String {
        match self {
            HeapVerdict::Pass => "PASS".into(),
            HeapVerdict::Fail => "FAIL".into(),
            HeapVerdict::Skipped(reason) => format!("SKIPPED ({reason})"),
        }
    }
}

/// The measurements of the target, each printed as it is made.
struct HeapGates {
    long_runs: bool,
    failed: bool,
    /// `DIGITAL_BENCH` selects the cases the gates run for; `DIGITAL_BENCH_CYCLES` replaces the base cycles of a case.
    selection: BenchSelection,
}

impl HeapGates {
    /// A bound on the growth of the peak between two run lengths.
    const PEAK_GROWTH_MEBIBYTES: f64 = 16.0;
    /// The bound on heap allocations per device call (DP-P3.3).
    const ALLOCATIONS_PER_CALL: f64 = 0.01;
    /// Cycles measured after the warm-up (DP-P3.3).
    const MEASURED_CYCLES: u64 = 10_000;
    /// Warm-up cycles (DP-P3.3).
    const WARM_UP_CYCLES: u64 = 1_000;

    /// The gates of this process's environment.
    fn from_environment() -> HeapGates {
        HeapGates { long_runs: std::env::var("DIGITAL_BENCH_LONG").is_ok_and(|text| text == "1"), failed: false, selection: BenchSelection::from_environment() }
    }

    /// Prints a `GATE` line and notes a failure.
    fn gate(&mut self, criterion: &str, case: &str, statement: &str, verdict: &HeapVerdict) {
        println!("GATE {criterion} {case} {statement} {}", verdict.text());
        self.failed |= *verdict == HeapVerdict::Fail;
    }

    /// The peak live bytes of the host while a case runs `cycles` cycles; the probe is checked.
    fn peak_of(case: &BenchCase, cycles: u64) -> usize {
        let mut session = BenchSession::open(case, cycles);
        let base = HEAP.begin();
        let (table, _) = session.run(Rc::new(RefCell::new(DroppedRecords)));
        let peak = HEAP.peak_since(base);
        HeapGates::assert_probe(case, cycles, session.probe_value(&table));
        peak
    }

    /// Fails the target, naming the case, when the probe is wrong.
    fn assert_probe(case: &BenchCase, cycles: u64, probe: i128) {
        if let Some(expected) = case.expected_probe(cycles) {
            assert_eq!(probe, expected, "{}: probe `{}` after {cycles} cycles", case.name, case.probe);
        }
    }

    /// The heap allocations the host makes while a case runs `cycles` cycles.
    fn allocations_of(case: &BenchCase, cycles: u64) -> usize {
        let mut session = BenchSession::open(case, cycles);
        let mark = HEAP.mark();
        let (table, _) = session.run(Rc::new(RefCell::new(DroppedRecords)));
        let made = HEAP.allocations_since(mark);
        HeapGates::assert_probe(case, cycles, session.probe_value(&table));
        made
    }

    /// The peak live bytes while a case runs `cycles` cycles with a table file and a record file named; the table file's last row is the probe.
    fn peak_with_files(case: &BenchCase, cycles: u64) -> usize {
        let mut session = BenchSession::open_with_files(case, cycles);
        let base = HEAP.begin();
        let (table, _) = session.run(Rc::new(RefCell::new(DroppedRecords)));
        let peak = HEAP.peak_since(base);
        assert!(table.rows.is_empty(), "{}: the rows went to the table file", case.name);
        let text = session.table_file_text().expect("a table file");
        let last = text.lines().last().expect("a row");
        let probe: i128 = last.split(',').nth(1).expect("the probe column").trim().parse().expect("an integer probe");
        HeapGates::assert_probe(case, cycles, probe);
        peak
    }

    /// DP-P1 with both files named: the peak of two run lengths, printed (no gate of the spec names it).
    fn peak_growth_with_files(&self, case: &BenchCase, lengths: (u64, u64)) {
        let (low, high) = lengths;
        let (peak_low, peak_high) = (HeapGates::peak_with_files(case, low), HeapGates::peak_with_files(case, high));
        let growth = peak_high.saturating_sub(peak_low) as f64 / (1024.0 * 1024.0);
        println!("PRINT DP-P1.files {} cycles={low}..{high} peak_low_bytes={peak_low} peak_high_bytes={peak_high} growth_mib={growth:.1}", case.name);
    }

    /// DP-P1.2 and DP-P1.3: the peak of a short and a long run of one case, and what it grows by.
    fn peak_growth(&mut self, criterion: &str, case: &BenchCase, lengths: (u64, u64), long_lengths: (u64, u64)) {
        let (low, high) = if self.long_runs { long_lengths } else { lengths };
        let (peak_low, peak_high) = (HeapGates::peak_of(case, low), HeapGates::peak_of(case, high));
        let growth = peak_high.saturating_sub(peak_low) as f64 / (1024.0 * 1024.0);
        let per_update = peak_high.saturating_sub(peak_low) as f64 / ((high - low) * case.elements.max(1)) as f64;
        println!("PRINT {criterion} {} cycles={low}..{high} peak_low_bytes={peak_low} peak_high_bytes={peak_high} bytes_per_cycle_and_element={per_update:.1}", case.name);
        let statement = format!("peak({high})-peak({low}) = {growth:.1} MiB <= {} MiB", HeapGates::PEAK_GROWTH_MEBIBYTES);
        let verdict = if self.long_runs { HeapVerdict::below(growth, HeapGates::PEAK_GROWTH_MEBIBYTES) } else { HeapVerdict::Skipped("long runs off: DIGITAL_BENCH_LONG=1") };
        self.gate(criterion, &case.name, &statement, &verdict);
    }

    /// DP-P3.3: allocations per device call over the measured cycles, after the warm-up.
    fn allocations_per_call(&mut self, case: &BenchCase) {
        let measured = HeapGates::MEASURED_CYCLES;
        let warm = HeapGates::allocations_of(case, HeapGates::WARM_UP_CYCLES);
        let total = HeapGates::allocations_of(case, HeapGates::WARM_UP_CYCLES + measured);
        let calls = (measured * case.calls_per_cycle()) as f64;
        let per_call = total.saturating_sub(warm) as f64 / calls;
        let statement = format!("allocations/call = {per_call:.4} < {}", HeapGates::ALLOCATIONS_PER_CALL);
        self.gate("DP-P3.3", &case.name, &statement, &HeapVerdict::below(per_call, HeapGates::ALLOCATIONS_PER_CALL));
    }

    /// The case of a name when the selection admits it, which the table must hold.
    fn case(&self, name: &str) -> Option<BenchCase> {
        let admitted = BenchCases::selected(&self.selection).into_iter().any(|case| case.name == name);
        admitted.then(|| BenchCases::named(name).unwrap_or_else(|| panic!("the bench has no case `{name}`")))
    }

    /// The base cycles of a case: its own, or the environment's. The run lengths of DP-P1 are fractions and multiples of it.
    fn base_cycles(&self, case: &BenchCase) -> u64 {
        self.selection.cycles_of(case)
    }
}

#[test]
fn digital_memory_and_allocations() {
    let _alone = HEAP.alone();
    let mut gates = HeapGates::from_environment();
    if let Some(counter) = gates.case("counter64") {
        println!("HEAPCASE counter64 compile_s={:.2}", BenchSession::open(&counter, 1).compile_seconds);
        let base = gates.base_cycles(&counter);
        gates.peak_growth("DP-P1.2", &counter, (base / 10, base), (base * 10, base * 100));
        gates.peak_growth_with_files(&counter, if gates.long_runs { (base * 10, base * 100) } else { (base / 10, base) });
        gates.allocations_per_call(&counter);
    }
    if let Some(flops) = gates.case("flops1000") {
        let base = gates.base_cycles(&flops);
        gates.peak_growth("DP-P1.3", &flops, (base / 10, base), (base, base * 10));
    }
    if let Some(dpwm) = gates.case("dpwm") {
        gates.allocations_per_call(&dpwm);
    }
    let gate_on = std::env::var("DIGITAL_BENCH_GATE").is_ok_and(|text| text == "1");
    assert!(!(gate_on && gates.failed), "a gate failed under DIGITAL_BENCH_GATE=1");
}

#[test]
fn the_verdict_of_a_figure_over_its_bound_is_a_fail() {
    assert_eq!(HeapVerdict::below(17.0, 16.0), HeapVerdict::Fail);
    assert_eq!(HeapVerdict::below(16.0, 16.0), HeapVerdict::Pass);
    assert_eq!(HeapVerdict::Skipped("long runs off").text(), "SKIPPED (long runs off)");
}
