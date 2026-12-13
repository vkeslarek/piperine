//! The cases of the digital bench: the MSL of each design, its run length, its probe and what a clock
//! cycle costs in device calls. Shared by the timed target and the heap target of `piperine-api`, and by the
//! differential target of the fused evaluation.

use std::fmt::Write as _;

/// The clock every case runs on: 100 MHz, a 10 ns period, both edges an instant.
const CLOCK: &str = "module Osc(out clk: Bit = false) {\n    f: f64 = 100M where f > 0.0;\n}\n\
digital for Osc {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\n\n";

/// A 32-bit counter of rising edges: the data source of the pipeline and the chain.
const SOURCE: &str = "module Src(in clk: Bit, out q: Bit<u32> = 0) {}\n\
digital for Src {\n    on clk.rise() {\n        q <- q + 1;\n    }\n}\n\n";

/// The combinational step of the chain: a definition, so a discrete function.
const MIX: &str = "module Mix(in a: Bit<u32>, out y: Bit<u32>) {\n    y = (a ^ (a >> 3)) + 7;\n}\n\n";

/// A toggle flop: one reaction at each rising edge.
const TOGGLE: &str = "module T(in clk: Bit, out q: Bit = false) {}\ndigital for T {\n    on clk.rise() {\n        q <- !q;\n    }\n}\n\n";

/// What the last value of a case's probe must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeRule {
    /// The probe counts the clock cycles: after `n` cycles it holds `n`.
    Cycles,
    /// The value is only printed (it must still be an integer).
    Printed,
}

/// One case: a design, its run length, and what one clock cycle costs in device calls. Every `on <event>`
/// head is a discrete function of its instance (it computes the event's bit), evaluated at both clock
/// edges, so a module clocked by `clk.rise()` costs two function calls and one reaction call per cycle.
#[derive(Clone, Debug)]
pub struct BenchCase {
    /// The name the report and `DIGITAL_BENCH` use.
    pub name: String,
    /// The MSL of the design.
    pub source: String,
    /// The top module.
    pub top: &'static str,
    /// Clock cycles simulated by default.
    pub cycles: u64,
    /// Reaction calls per cycle (rising and falling edge together; the oscillator's two included).
    pub reactions_per_cycle: u64,
    /// Discrete-function evaluations per cycle.
    pub functions_per_cycle: u64,
    /// The probe whose last value is checked.
    pub probe: &'static str,
    /// What the probe must hold at the end.
    pub rule: ProbeRule,
    /// The elements the cost scales with (flops, stages, definitions); 0 when the case is not a series.
    pub elements: u64,
    /// Whether the case runs only under `DIGITAL_BENCH_HEAVY=1`.
    pub heavy: bool,
    /// Whether the case is a million elements, which the compile bench runs only under `COMPILE_BENCH_MILLION=1`.
    pub million: bool,
}

impl BenchCase {
    /// The device calls of one clock cycle, reactions and functions together.
    pub fn calls_per_cycle(&self) -> u64 {
        self.reactions_per_cycle + self.functions_per_cycle
    }

    /// The value the probe must hold after `cycles` cycles, `None` when it is only printed.
    fn expected_probe(&self, cycles: u64) -> Option<i128> {
        match self.rule {
            ProbeRule::Cycles => Some(i128::from(cycles)),
            ProbeRule::Printed => None,
        }
    }

    /// Fails, naming the case, when `probe` after `cycles` cycles is not what the case's rule demands.
    pub fn assert_probe(&self, cycles: u64, probe: i128) {
        if let Some(expected) = self.expected_probe(cycles) {
            assert_eq!(probe, expected, "{}: probe `{}` after {cycles} cycles", self.name, self.probe);
        }
    }

    /// A case of the table, with no series and not heavy.
    fn single(name: &str, source: String, cycles: u64, calls: (u64, u64), probe: &'static str, rule: ProbeRule) -> BenchCase {
        BenchCase {
            name: name.into(),
            source,
            top: "Top",
            cycles,
            reactions_per_cycle: calls.0,
            functions_per_cycle: calls.1,
            probe,
            rule,
            elements: 0,
            heavy: false,
            million: false,
        }
    }
}

/// The kind of design a series scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesKind {
    /// Independent toggle flops on one clock.
    Flops,
    /// Registered stages with one combinational definition each.
    Pipeline,
    /// A combinational chain of definitions.
    Chain,
    /// Rows of one module of a thousand toggle flops on the shared clock: the size is the rows times a thousand.
    Grid,
    /// Toggle flops placed by one `for` loop over an array signal: one source line however many flops.
    Generated,
    /// The toggle flops of `Flops`, each placed through an `alias` of the leaf module (`alias Toggle = T;`).
    Aliased,
    /// Leaf modules each defined once and placed once, each adding its own step to a counter: the cost of a module
    /// definition. Measured only: no gate judges it.
    Definitions,
    /// A resistor ladder driven by a voltage source, a series and a shunt resistor per section: the cost of an analog
    /// element. Measured only: no gate judges it.
    Ladder,
}

/// The series the compile bench opens, and the sizes of each.
pub struct CompileSeries;

impl CompileSeries {
    /// The series, in the order the report lists them.
    pub fn all() -> Vec<BenchSeries> {
        [SeriesKind::Flops, SeriesKind::Pipeline, SeriesKind::Chain, SeriesKind::Grid, SeriesKind::Generated, SeriesKind::Aliased].into_iter().map(|kind| BenchSeries { kind }).collect()
    }

    /// The two series the bench measures and no gate judges: a module definition per element, and an analog ladder.
    pub fn measured_only() -> Vec<BenchSeries> {
        [SeriesKind::Definitions, SeriesKind::Ladder].into_iter().map(|kind| BenchSeries { kind }).collect()
    }

    /// Every case of every series at every compile size, series by series, ascending, the measured-only series last,
    /// each as an id: a case's source is not built until it is asked for, since the largest are tens of megabytes.
    pub fn ids() -> Vec<CompileCaseId> {
        CompileSeries::all().into_iter().chain(CompileSeries::measured_only()).flat_map(|series| series.compile_sizes().iter().map(move |&size| CompileCaseId { series, size })).collect()
    }

    /// The case named `name`, with its source built; `None` for a name no id has.
    pub fn named(name: &str) -> Option<BenchCase> {
        CompileSeries::ids().into_iter().find(|id| id.name() == name).map(|id| id.case())
    }
}

/// A series and a size of the compile bench: what names a case before its source is built.
#[derive(Clone, Copy, Debug)]
pub struct CompileCaseId {
    /// The series.
    pub series: BenchSeries,
    /// The elements.
    pub size: usize,
}

impl CompileCaseId {
    /// The name of the case: the series' then the size.
    pub fn name(&self) -> String {
        format!("{}{}", self.series.name(), self.size)
    }

    /// Whether the case is heavy (a hundred thousand elements or more).
    pub fn heavy(&self) -> bool {
        self.series.is_heavy(self.size)
    }

    /// Whether the case is a million elements.
    pub fn million(&self) -> bool {
        self.series.is_million(self.size)
    }

    /// Whether the case is measured only: it runs when it or its series is named, and no gate judges it.
    pub fn measured_only(&self) -> bool {
        self.series.is_measured_only()
    }

    /// The case, its source built.
    pub fn case(&self) -> BenchCase {
        self.series.case(self.size)
    }
}

/// One scaling series: the same design at growing sizes.
#[derive(Clone, Copy, Debug)]
pub struct BenchSeries {
    /// The kind of design.
    pub kind: SeriesKind,
}

impl BenchSeries {
    /// The size from which a case is heavy.
    pub const HEAVY_SIZE: usize = 100_000;

    /// The size from which a case is a million.
    pub const MILLION_SIZE: usize = 1_000_000;

    /// The flops one row of a `Grid` case holds.
    pub const ROW_SIZE: usize = 1_000;

    /// The three series.
    pub fn all() -> [BenchSeries; 3] {
        [BenchSeries { kind: SeriesKind::Flops }, BenchSeries { kind: SeriesKind::Pipeline }, BenchSeries { kind: SeriesKind::Chain }]
    }

    /// The name a case of this series starts with.
    pub fn name(&self) -> &'static str {
        match self.kind {
            SeriesKind::Flops => "flops",
            SeriesKind::Pipeline => "pipeline",
            SeriesKind::Chain => "chain",
            SeriesKind::Grid => "grid",
            SeriesKind::Generated => "genflops",
            SeriesKind::Aliased => "aliasflops",
            SeriesKind::Definitions => "modules",
            SeriesKind::Ladder => "ladder",
        }
    }

    /// Whether the series is measured only (`Definitions`, `Ladder`).
    pub fn is_measured_only(&self) -> bool {
        matches!(self.kind, SeriesKind::Definitions | SeriesKind::Ladder)
    }

    /// The sizes of the series of the digital bench, ascending; the series the compile bench adds (`Grid`, `Generated`)
    /// have none here: they are `compile_sizes` alone.
    pub fn sizes(&self) -> &'static [usize] {
        match self.kind {
            SeriesKind::Flops => &[100, 1_000, 10_000, 100_000],
            SeriesKind::Pipeline | SeriesKind::Chain => &[10, 100, 1_000, 10_000, 100_000],
            SeriesKind::Grid | SeriesKind::Generated | SeriesKind::Aliased | SeriesKind::Definitions | SeriesKind::Ladder => &[],
        }
    }

    /// The sizes of the series the compile bench opens, ascending: a thousand to a hundred thousand, and a million for
    /// the three series that reach it (`flops`, `grid`, `genflops`); a thousand and ten thousand for the measured-only
    /// series.
    pub fn compile_sizes(&self) -> &'static [usize] {
        match self.kind {
            SeriesKind::Flops | SeriesKind::Grid | SeriesKind::Generated => &[1_000, 10_000, 100_000, 1_000_000],
            SeriesKind::Pipeline | SeriesKind::Chain | SeriesKind::Aliased => &[1_000, 10_000, 100_000],
            SeriesKind::Definitions | SeriesKind::Ladder => &[1_000, 10_000],
        }
    }

    /// Whether a size is a million case.
    pub fn is_million(&self, size: usize) -> bool {
        size >= BenchSeries::MILLION_SIZE
    }

    /// Whether a size is a heavy case.
    pub fn is_heavy(&self, size: usize) -> bool {
        size >= BenchSeries::HEAVY_SIZE
    }

    /// The default cycles of a size: fewer as the design grows, so a run stays inside the budget.
    pub fn cycles_for(&self, size: usize) -> u64 {
        match (self.kind, size) {
            (SeriesKind::Flops, 100) => 20_000,
            (SeriesKind::Flops, 1_000) => 1_000,
            (SeriesKind::Pipeline | SeriesKind::Chain, 10) => 50_000,
            (SeriesKind::Pipeline | SeriesKind::Chain, 100) => 5_000,
            (SeriesKind::Pipeline | SeriesKind::Chain, 1_000) => 500,
            (SeriesKind::Grid | SeriesKind::Generated | SeriesKind::Aliased | SeriesKind::Definitions | SeriesKind::Ladder, _) => 10,
            (_, 10_000) => 20,
            _ => 3,
        }
    }

    /// The case of one size.
    pub fn case(&self, size: usize) -> BenchCase {
        let n = size as u64;
        let (source, calls, probe) = match self.kind {
            SeriesKind::Flops => (BenchCases::flops_source(size), (3 + n, 4 + 2 * n), "n"),
            SeriesKind::Pipeline => (BenchCases::pipeline_source(size, false), (3 + n, 4 + 3 * n), "s0"),
            SeriesKind::Chain => (BenchCases::chain_source(size), (3, 4 + n), "c0"),
            SeriesKind::Grid => (BenchCases::grid_source(size / BenchSeries::ROW_SIZE), (3 + n, 4 + 2 * n), "n"),
            SeriesKind::Generated => (BenchCases::generated_source(size), (3 + n, 4 + 2 * n), "n"),
            SeriesKind::Aliased => (BenchCases::aliased_source(size), (3 + n, 4 + 2 * n), "n"),
            SeriesKind::Definitions => (BenchCases::definitions_source(size), (3 + n, 4 + 2 * n), "n"),
            SeriesKind::Ladder => (BenchCases::ladder_source(size), (3, 4), "n"),
        };
        BenchCase {
            name: format!("{}{size}", self.name()),
            elements: n,
            heavy: self.is_heavy(size),
            million: self.is_million(size),
            ..BenchCase::single("", source, self.cycles_for(size), calls, probe, ProbeRule::Cycles)
        }
    }
}

/// What the environment selects: `DIGITAL_BENCH` (comma-separated name prefixes), `DIGITAL_BENCH_CYCLES`
/// and `DIGITAL_BENCH_HEAVY`.
#[derive(Clone, Debug, Default)]
pub struct BenchSelection {
    /// The name prefixes; empty selects every case.
    pub prefixes: Vec<String>,
    /// A cycle count that replaces every case's own.
    pub cycles: Option<u64>,
    /// Whether the 100 000 cases are admitted.
    pub heavy: bool,
}

impl BenchSelection {
    /// The selection of this process's environment.
    pub fn from_environment() -> BenchSelection {
        let prefixes = std::env::var("DIGITAL_BENCH").map(|text| text.split(',').filter(|part| !part.is_empty()).map(String::from).collect()).unwrap_or_default();
        let cycles = std::env::var("DIGITAL_BENCH_CYCLES").ok().map(|text| text.parse::<u64>().expect("DIGITAL_BENCH_CYCLES is a count"));
        let heavy = std::env::var("DIGITAL_BENCH_HEAVY").is_ok_and(|text| text == "1");
        BenchSelection { prefixes, cycles, heavy }
    }

    /// Whether the selection admits a case: its name starts with a prefix, and it is not heavy unless heavy runs are on.
    pub fn admits(&self, case: &BenchCase) -> bool {
        let named = self.prefixes.is_empty() || self.prefixes.iter().any(|prefix| case.name.starts_with(prefix.as_str()));
        named && (self.heavy || !case.heavy)
    }

    /// The cycles a case runs: the override, or its own.
    pub fn cycles_of(&self, case: &BenchCase) -> u64 {
        self.cycles.unwrap_or(case.cycles)
    }
}

/// The table of cases.
pub struct BenchCases;

impl BenchCases {
    /// Every case, in the order the report lists them: the single designs, then the series.
    pub fn all() -> Vec<BenchCase> {
        let mut cases = vec![BenchCases::counter(), BenchCases::fsm(), BenchCases::dpwm(), BenchCases::sparse(10_000), BenchCases::pipeline_require(100)];
        for series in BenchSeries::all() {
            cases.extend(series.sizes().iter().map(|&size| series.case(size)));
        }
        cases
    }

    /// The cases a selection admits.
    pub fn selected(selection: &BenchSelection) -> Vec<BenchCase> {
        BenchCases::all().into_iter().filter(|case| selection.admits(case)).collect()
    }

    /// The case of a name.
    pub fn named(name: &str) -> Option<BenchCase> {
        BenchCases::all().into_iter().find(|case| case.name == name)
    }

    /// A 64-bit counter at one clock.
    fn counter() -> BenchCase {
        BenchCase::single("counter64", BenchCases::counter_source(0), 200_000, (3, 4), "q", ProbeRule::Cycles)
    }

    /// The counter design, with `dormant` toggle flops on a clock that never moves.
    fn counter_source(dormant: usize) -> String {
        let mut source = format!(
            "{CLOCK}{TOGGLE}module Ctr(in clk: Bit, out q: Bit<u64> = 0) {{}}\n\
             digital for Ctr {{\n    on clk.rise() {{\n        q <- q + 1;\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal still: Bit = false;\n    pub signal q: Bit<u64>;\n    let osc = Osc(clk);\n    let ctr = Ctr(clk, q);\n"
        );
        for index in 0..dormant {
            let _ = writeln!(source, "    signal d{index}: Bit;\n    let t{index} = T(still, d{index});");
        }
        source.push_str("}\n");
        source
    }

    /// The `counter64` design plus `dormant` flops whose clock never moves: the cost of what does not change.
    fn sparse(dormant: usize) -> BenchCase {
        let name = format!("sparse{dormant}");
        BenchCase { elements: dormant as u64, ..BenchCase::single(&name, BenchCases::counter_source(dormant), 2_000, (3, 4), "q", ProbeRule::Cycles) }
    }

    /// A four-state sequencer with an enum state, a tick counter and two decoded outputs (definitions).
    fn fsm() -> BenchCase {
        let source = format!(
            "{CLOCK}#[derive(Repr, PartialEq)]\npub enum Phase {{\n    Idle,\n    Charge,\n    Hold,\n    Dump,\n}}\n\n\
             module Fsm(in clk: Bit, out charge: Bit, out dump: Bit, out phase: Bit<Phase> = Phase::Idle, out laps: Bit<u32> = 0) {{\n\
             \x20   signal ticks: Bit<u8> = 0;\n    charge = phase == Phase::Charge;\n    dump = phase == Phase::Dump;\n}}\n\
             digital for Fsm {{\n    on clk.rise() {{\n        let was = phase;\n        let t = ticks + 1;\n\
             \x20       let next = match was {{\n            Phase::Idle => Phase::Charge,\n            Phase::Charge => if t == 20 {{ Phase::Hold }} else {{ Phase::Charge }},\n\
             \x20           Phase::Hold => if t == 10 {{ Phase::Dump }} else {{ Phase::Hold }},\n            Phase::Dump => if t == 20 {{ Phase::Charge }} else {{ Phase::Dump }},\n        }};\n\
             \x20       phase <- next;\n        ticks <- if next != was {{ 0 }} else {{ t }};\n        if was == Phase::Dump && next == Phase::Charge {{\n            laps <- laps + 1;\n        }}\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal charge: Bit;\n    signal dump: Bit;\n    signal phase: Bit<Phase>;\n    pub signal laps: Bit<u32>;\n\
             \x20   let osc = Osc(clk);\n    let fsm = Fsm(clk, charge, dump, phase, laps);\n}}\n"
        );
        // the decodes `charge` and `dump` run only when `phase` moves: 3 changes per 50 cycles, not counted
        BenchCase::single("fsm", source, 200_000, (3, 4), "laps", ProbeRule::Printed)
    }

    /// The buck's DPWM alone, its source verbatim (its own `Osc`, set to 100 MHz like every case), with a fixed duty word.
    fn dpwm() -> BenchCase {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/buck/src/dpwm.msl");
        let dpwm = std::fs::read_to_string(path).expect("the buck's dpwm.msl");
        let dpwm = dpwm.replace(
            "use crate::spec::{DEAD_COUNTS, N_PERIOD, SAMPLE_COUNT};",
            "const N_PERIOD: u9 = 400;\nconst DEAD_COUNTS: u9 = 4;\nconst SAMPLE_COUNT: u9 = 0;",
        );
        let source = format!(
            "{dpwm}\n{SOURCE}module Top() {{\n    signal clk: Bit;\n    signal run: Bit = true;\n    signal duty: Bit<u12> = 1000;\n    signal oc: Bit = false;\n    signal sink_oc: Bit = false;\n\
             \x20   signal hs: Bit;\n    signal ls: Bit;\n    signal sample: Bit;\n    signal cut: Bit;\n    pub signal n: Bit<u32>;\n\
             \x20   let osc = Osc(clk) {{ f: 100M }};\n    let pwm = Dpwm(clk, run, duty, oc, sink_oc, hs, ls, sample, cut);\n    let src = Src(clk, n);\n}}\n"
        );
        // reactions: Osc twice, Dpwm, its `Never` monitor, the counter; functions: the four edge events at
        // both edges (`sample` and `hs & ls` move a few times per 400 counts, not counted)
        BenchCase::single("dpwm", source, 200_000, (5, 8), "n", ProbeRule::Cycles)
    }

    /// The pipeline with a `require` in each stage's own reaction (`AckWithin` is refused today, GAPS L58).
    fn pipeline_require(stages: usize) -> BenchCase {
        let n = stages as u64;
        BenchCase {
            name: format!("pipeline{stages}_require"),
            elements: n,
            ..BenchCase::single("", BenchCases::pipeline_source(stages, true), 5_000, (3 + n, 4 + 3 * n), "s0", ProbeRule::Cycles)
        }
    }

    /// `n` independent toggle flops on one clock, beside a counter that serves as the probe.
    fn flops_source(n: usize) -> String {
        let mut source = format!("{CLOCK}{TOGGLE}{SOURCE}module Top() {{\n    signal clk: Bit;\n    pub signal n: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n");
        for index in 0..n {
            let _ = writeln!(source, "    signal q{index}: Bit;\n    let t{index} = T(clk, q{index});");
        }
        source.push_str("}\n");
        source
    }

    /// `n` registered stages with one combinational definition each, fed by a counter; a stage may hold a `require`.
    fn pipeline_source(n: usize, with_require: bool) -> String {
        let check = if with_require { "        require(\"fits\", x != 4294967295);\n" } else { "" };
        let mut source = format!(
            "{CLOCK}{SOURCE}module Stage(in clk: Bit, in d: Bit<u32>, out q: Bit<u32> = 0) {{\n    signal x: Bit<u32>;\n    x = (d ^ (d >> 3)) + 7;\n}}\n\
             digital for Stage {{\n    on clk.rise() {{\n        q <- x;\n{check}    }}\n}}\n\nmodule Top() {{\n    signal clk: Bit;\n"
        );
        for index in 0..=n {
            let _ = writeln!(source, "    {}signal s{index}: Bit<u32>;", if index == 0 { "pub " } else { "" });
        }
        source.push_str("    let osc = Osc(clk);\n    let src = Src(clk, s0);\n");
        for index in 1..=n {
            let _ = writeln!(source, "    let st{index} = Stage(clk, s{}, s{index});", index - 1);
        }
        source.push_str("}\n");
        source
    }

    /// `n` toggle flops, each placed through the alias `Toggle` of the leaf module `T`, beside the counter that serves as the probe.
    fn aliased_source(n: usize) -> String {
        let mut source = format!("{CLOCK}{TOGGLE}alias Toggle = T;\n\n{SOURCE}module Top() {{\n    signal clk: Bit;\n    pub signal n: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n");
        for index in 0..n {
            let _ = writeln!(source, "    signal q{index}: Bit;\n    let t{index} = Toggle(clk, q{index});");
        }
        source.push_str("}\n");
        source
    }

    /// `rows` rows of a module of a thousand toggle flops on the one clock, beside the counter that serves as the probe.
    fn grid_source(rows: usize) -> String {
        let mut source = format!("{CLOCK}{TOGGLE}{SOURCE}module Row(in clk: Bit) {{\n");
        for index in 0..BenchSeries::ROW_SIZE {
            let _ = writeln!(source, "    signal q{index}: Bit;\n    let t{index} = T(clk, q{index});");
        }
        source.push_str("}\n\nmodule Top() {\n    signal clk: Bit;\n    pub signal n: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n");
        for row in 0..rows {
            let _ = writeln!(source, "    let row{row} = Row(clk);");
        }
        source.push_str("}\n");
        source
    }

    /// `n` toggle flops placed by one `for` loop over an array signal, beside the counter that serves as the probe.
    fn generated_source(n: usize) -> String {
        format!(
            "{CLOCK}{TOGGLE}{SOURCE}module Top() {{\n    signal clk: Bit;\n    pub signal n: Bit<u32>;\n    signal q: [Bit; {n}];\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n    for k in 0..{n} {{\n        let t = T(clk, q[k]);\n    }}\n}}\n"
        )
    }

    /// `n` leaf modules `L0` to `L<n-1>`, each defined once and placed once, each adding its own step to its own
    /// counter at every rising edge, beside the counter that serves as the probe.
    fn definitions_source(n: usize) -> String {
        let mut source = format!("{CLOCK}{SOURCE}");
        for index in 0..n {
            let _ = writeln!(source, "module L{index}(in clk: Bit, out q: Bit<u32> = 0) {{}}\ndigital for L{index} {{\n    on clk.rise() {{\n        q <- q + {};\n    }}\n}}\n", index + 1);
        }
        source.push_str("module Top() {\n    signal clk: Bit;\n    pub signal n: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n");
        for index in 0..n {
            let _ = writeln!(source, "    signal q{index}: Bit<u32>;\n    let l{index} = L{index}(clk, q{index});");
        }
        source.push_str("}\n");
        source
    }

    /// A ladder of `resistors` resistors (half in series, half shunt to ground) driven by a 1 V source, beside the
    /// clock and the counter that serves as the probe.
    fn ladder_source(resistors: usize) -> String {
        let mut source = format!(
            "{CLOCK}{SOURCE}module Res(p: Electrical, n: Electrical) {{\n    r: f64 where r > 0.0;\n}}\nanalog for Res {{ i(p, n) +> v(p, n) / r; }}\n\n\
             module Vdc(p: Electrical, n: Electrical) {{\n    dc: f64 = 0.0;\n}}\nanalog for Vdc {{ v(p, n) +> dc * source_scale(); }}\n\n\
             module Top() {{\n    signal clk: Bit;\n    pub signal n: Bit<u32>;\n    signal a0: Electrical;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n    let v = Vdc {{ dc: 1.0 }}(a0, gnd);\n"
        );
        for section in 1..=resistors / 2 {
            let _ = writeln!(source, "    signal a{section}: Electrical;\n    let s{section} = Res {{ r: 1000.0 }}(a{}, a{section});\n    let h{section} = Res {{ r: 10000.0 }}(a{section}, gnd);", section - 1);
        }
        source.push_str("}\n");
        source
    }

    /// A combinational chain `depth` definitions deep, re-evaluated at every clock by its counter.
    fn chain_source(depth: usize) -> String {
        let mut source = format!("{CLOCK}{SOURCE}{MIX}module Top() {{\n    signal clk: Bit;\n");
        for index in 0..=depth {
            let _ = writeln!(source, "    {}signal c{index}: Bit<u32>;", if index == 0 { "pub " } else { "" });
        }
        source.push_str("    let osc = Osc(clk);\n    let src = Src(clk, c0);\n");
        for index in 1..=depth {
            let _ = writeln!(source, "    let m{index} = Mix(c{}, c{index});", index - 1);
        }
        source.push_str("}\n");
        source
    }
}

#[cfg(test)]
mod tests {
    use super::{BenchCases, BenchSeries, CompileSeries, SeriesKind};
    use piperine_api::{ApiProject, Failure};

    /// The reading of a case's source the tests share.
    struct CaseSource;

    impl CaseSource {
        /// Writes `source` as a project file and checks it as `piperine check` does; the failures of the check otherwise.
        fn checked(name: &str, source: &str) -> Result<(), Vec<Failure>> {
            let directory = tempfile::tempdir().expect("a temporary directory");
            let file = directory.path().join(format!("{name}.msl"));
            std::fs::write(&file, source).expect("the source is written");
            let project = ApiProject::file(&file).map_err(|failure| vec![failure])?;
            project.check().map(|_| ())
        }

        /// The number of non-overlapping occurrences of `needle` in `source`.
        fn count(source: &str, needle: &str) -> usize {
            source.matches(needle).count()
        }
    }

    #[test]
    fn a_grid_case_holds_rows_of_a_thousand_flops_and_parses() {
        // GRID: R rows of a module `Row` of 1 000 T flops on the shared clock; the size is R x 1 000
        let series = BenchSeries { kind: SeriesKind::Grid };
        for rows in [1usize, 2] {
            let case = series.case(rows * BenchSeries::ROW_SIZE);
            assert_eq!(case.name, format!("grid{}", rows * 1000));
            assert_eq!(case.elements as usize, rows * 1000);
            assert_eq!(CaseSource::count(&case.source, "= T(clk, q"), 1000, "one row holds a thousand flops");
            assert_eq!(CaseSource::count(&case.source, "= Row(clk);"), rows, "the top places {rows} rows");
            if rows == 1 {
                CaseSource::checked(&case.name, &case.source).unwrap_or_else(|failures| panic!("{}: {failures:?}", case.name));
            }
        }
    }

    #[test]
    fn a_generated_case_places_its_flops_by_one_loop_and_parses() {
        // GENERATED: one `for k in 0..N` places a T flop on `q[k]` of an array signal
        let series = BenchSeries { kind: SeriesKind::Generated };
        let case = series.case(1_000);
        assert_eq!(case.name, "genflops1000");
        assert_eq!(case.elements, 1_000);
        assert_eq!(CaseSource::count(&case.source, "for k in 0..1000"), 1);
        assert_eq!(CaseSource::count(&case.source, "T(clk, q[k])"), 1);
        assert_eq!(CaseSource::count(&case.source, "signal q: [Bit; 1000];"), 1);
        CaseSource::checked(&case.name, &case.source).unwrap_or_else(|failures| panic!("{}: {failures:?}", case.name));
    }

    #[test]
    fn the_cases_of_digital_bench_are_what_they_were() {
        // the digital bench keeps its three series and its sizes: nothing of the compile bench enters its table
        let names: Vec<String> = BenchCases::all().into_iter().map(|case| case.name).collect();
        let mut expected: Vec<String> = ["counter64", "fsm", "dpwm", "sparse10000", "pipeline100_require"].iter().map(|name| name.to_string()).collect();
        for (series, sizes) in [("flops", vec![100, 1_000, 10_000, 100_000]), ("pipeline", vec![10, 100, 1_000, 10_000, 100_000]), ("chain", vec![10, 100, 1_000, 10_000, 100_000])] {
            expected.extend(sizes.into_iter().map(|size| format!("{series}{size}")));
        }
        assert_eq!(names, expected);
        assert_eq!(BenchSeries::all().len(), 3);
    }

    #[test]
    fn an_aliased_case_places_every_flop_through_an_alias_and_parses() {
        // ALIASED: the flops of `flops`, each placed through an `alias` of the leaf module
        let case = BenchSeries { kind: SeriesKind::Aliased }.case(1_000);
        assert_eq!(case.name, "aliasflops1000");
        assert_eq!(case.elements, 1_000);
        assert_eq!(CaseSource::count(&case.source, "alias Toggle = T;"), 1);
        assert_eq!(CaseSource::count(&case.source, "= Toggle(clk, q"), 1_000, "every flop is placed through the alias");
        assert_eq!(CaseSource::count(&case.source, "= T(clk"), 0, "no flop is placed by the module itself");
        CaseSource::checked(&case.name, &case.source).unwrap_or_else(|failures| panic!("{}: {failures:?}", case.name));
    }

    #[test]
    fn the_compile_series_are_six_and_their_sizes_reach_a_million() {
        // six series; a million for flops, grid and genflops; a hundred thousand for the other three
        let series = CompileSeries::all();
        let names: Vec<&str> = series.iter().map(|series| series.name()).collect();
        assert_eq!(names, ["flops", "pipeline", "chain", "grid", "genflops", "aliasflops"]);
        for series in &series {
            let million = matches!(series.kind, SeriesKind::Flops | SeriesKind::Grid | SeriesKind::Generated);
            assert_eq!(series.compile_sizes().first(), Some(&1_000), "{}", series.name());
            assert_eq!(series.compile_sizes().last().copied(), Some(if million { 1_000_000 } else { 100_000 }), "{}", series.name());
        }
    }
}
