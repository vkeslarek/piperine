//! The walkthroughs of the mixed gallery (Appendix F), on the designs of the gallery's own harnesses.
//!
//! The operating points, the sweeps and the failures run the harnesses of `piperine-api` (`tests/fixtures/gallery_runs/`), whose designs the gallery's runs
//! already build. The instants run a harness of this file: a further `digital` block of each model of the gallery writes a record when a carrier of it
//! changes, so a run says at which tick and in which microstep each thing took place, and `Watch` writes one at every time point.

use std::path::Path;

use piperine_api::{Failure, Project, Record, RecordField, RequestAnalysis, RequestGrid, RequestOverrides, Session, TableCell};
use piperine_language_fixtures::gallery::GalleryText;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::ToleranceContract;
use piperine_parity::sinks::{Ignore, Kept};

/// The harness of the instants of F.1.
const CONVERTERS: &str = r#"// Three converters on one input that leaves 0.7 V at 22 ns. A second block of each model writes a record of what it did, so a run tells each instant.
module Input(p: Electrical) { signal level: Bit<f64> = 0.7; }
digital for Input { on init() { level <- 0.3 after 22n; } }
analog for Input { v(p) +> level + ac_stim(1.0); }
// A clock and a start that change at microstep 0: the clock at `first` and each 5 ns after, the start as `up` and `down` say.
module Clock(out clk: Bit, out start: Bit) {
    high: bool = false;
    first: f64 = 5n;
    up: f64 = 2n;
    down: f64 = 7n;
    signal level: Bit = high;
    signal request: Bit = high;
    clk = level;
    start = request;
}
digital for Clock {
    on init() { level <- !high after first; request <- true after up; request <- false after down; }
    on level.rise() || level.fall() { level <- !level after 5n; }
}
digital for Comparator {
    on up { emit("rise", v: v(inp, inn)); }
    on dn { emit("fall", v: v(inp, inn)); }
    on q.changed() { emit("cmp", q: q); }
}
digital for SampleHold { on held.changed() { emit("held", v: held); } }
digital for SarLogic {
    on code.changed() || done.changed() || busy.changed() || bit.changed() { emit("search", code: code, bit: bit, busy: busy, done: done); }
}
module Watch(a: Electrical) {}
digital for Watch { on settle() { emit("point", v: v(a)); } }
module Gallery() {
    signal vin: Electrical;
    signal clk_a: Bit;
    signal clk_b: Bit;
    signal clk_c: Bit;
    signal start_a: Bit;
    signal start_b: Bit;
    signal start_c: Bit;
    signal code_a: Bit<u8>;
    signal code_b: Bit<u8>;
    signal code_c: Bit<u8>;
    signal done_a: Bit;
    signal done_b: Bit;
    signal done_c: Bit;
    let source = Input(vin);
    let clock = Clock(clk_a, start_a);
    let adc = SarAdc(vin, clk_a, start_a, code_a, done_a);
    let early = Clock(clk_b, start_b) { high: true, first: 6n, down: 1.0 };
    let begun = SarAdc(vin, clk_b, start_b, code_b, done_b);
    let held = Clock(clk_c, start_c) { first: 8n, down: 1.0 };
    let again = SarAdc(vin, clk_c, start_c, code_c, done_c);
    let watch = Watch(vin);
}
"#;

/// The harness of the instants of F.2.
const DETECTORS: &str = r#"// The loop beside five detectors on edges of their own. A second block of each model writes a record of what it did.
analog for Capacitor { i(p, n) +> c * ddt(p, n); }
analog for Resistor { i(p, n) +> v(p, n) / r; }
// An input whose changes are commits, so each edge is heard at microstep 0: two pulses and the level at time 0.
module Edges(out level: Bit) {
    high: bool = false;
    first: f64 = 1.1n;
    low: f64 = 1.2n;
    second: f64 = 1.0;
    signal held: Bit = high;
    level = held;
}
digital for Edges { on init() { held <- true after first; held <- false after low; held <- true after second; } }
digital for Pfd { on up.changed() || dn.changed() { emit("detector", up: up, dn: dn); } }
digital for Vco { on clk.changed() { emit("clock", clk: clk); } }
digital<N> for Divider<N> { on cnt.changed() || q.changed() { emit("divider", cnt: cnt, q: q); } }
module Watch(a: Electrical) {}
digital for Watch { on settle() { emit("point", v: v(a)); } }
module Gallery() {
    signal reference: Bit;
    signal clk: Bit;
    let edge = Edges(reference) { first: 4n, low: 1.0 };
    let pll = Pll(reference, clk);
    let watch = Watch(load);
    signal load: Electrical;
    let resistor = Resistor(load, gnd) { r: 1k };
    let pump = ChargePump(lead_up, lead_dn, load);
    signal lead_ref: Bit;
    signal lead_div: Bit;
    signal lead_up: Bit;
    signal lead_dn: Bit;
    let lead_first = Edges(lead_ref) {  };
    let lead_second = Edges(lead_div) { first: 1.3n, low: 1.0 };
    let lead = Pfd(lead_ref, lead_div, lead_up, lead_dn);
    signal both_ref: Bit;
    signal both_div: Bit;
    signal both_up: Bit;
    signal both_dn: Bit;
    let both_first = Edges(both_ref) {  };
    let both_second = Edges(both_div) { first: 1.1n };
    let both = Pfd(both_ref, both_div, both_up, both_dn);
    signal tick_ref: Bit;
    signal tick_div: Bit;
    signal tick_up: Bit;
    signal tick_dn: Bit;
    let tick_first = Edges(tick_ref) { second: 1.35n };
    let tick_second = Edges(tick_div) { first: 1.3n, low: 1.0 };
    let tick = Pfd(tick_ref, tick_div, tick_up, tick_dn);
    signal lost_ref: Bit;
    signal lost_div: Bit;
    signal lost_up: Bit;
    signal lost_dn: Bit;
    let lost_first = Edges(lost_ref) { second: 1.32n };
    let lost_second = Edges(lost_div) { first: 1.3n, low: 1.0 };
    let lost = Pfd(lost_ref, lost_div, lost_up, lost_dn);
    signal begun_ref: Bit;
    signal begun_div: Bit;
    signal begun_up: Bit;
    signal begun_dn: Bit;
    let begun_first = Edges(begun_ref) { high: true, first: 1.0, low: 2n, second: 3n };
    let begun_second = Edges(begun_div) { first: 1.0 };
    let begun = Pfd(begun_ref, begun_div, begun_up, begun_dn);
}
"#;

/// The harness of the instants of F.3.
const ARRAYS: &str = r#"// The array with two word lines that rise and fall, a second array on a line the test drives, and behavioural cells between a writer and 0 V.
analog for Capacitor { i(p, n) +> c * ddt(p, n); }
module Stimulus(out wl: [Bit; 2], out pre: Bit = false, out sense: Bit = true) {
    signal row: Bit = false;
    wl[0] = row;
    wl[1] = false;
}
digital for Stimulus {
    on init() {
        row <- true after 1n;
        sense <- false after 2n;
        row <- false after 4n;
        pre <- true after 5n;
        pre <- false after 6n;
        row <- true after 7n;
        sense <- true after 8n;
    }
}
digital for BehavioralCell { on bit.changed() { emit("stored", bit: bit); } }
digital for SenseAmp { on q.changed() { emit("sensed", q: q); } }
module Watch(a: Electrical) {}
digital for Watch { on settle() { emit("point", v: v(a)); } }
module Source(p: Electrical) { level: f64 = 1.0; }
analog for Source { v(p) +> level + ac_stim(1.0); }
// A writer: `level` behind `r`.
module Writer(p: Electrical) { level: f64 = 0.9; r: f64 = 1k; }
analog for Writer { i(p) +> (v(p) - level) / r; }
module Gallery() {
    signal wl: [Bit; 2];
    signal fixed: [Bit; 2];
    signal pre: Bit;
    signal sense: Bit;
    signal q: [Bit; 2];
    signal line: [Electrical; 1];
    signal written: [Electrical; 1];
    signal low: Electrical;
    signal amp: Bit;
    fixed[0] = true;
    fixed[1] = false;
    let stimulus = Stimulus(wl, pre, sense);
    let dram = Dram::<2, 2>(wl, pre, sense, q);
    let source = Source(line[0]);
    let driven = MemoryBank::<_, 2, 1>(fixed, line) { cell: Dram1T1C { cs: 30f } };
    let writer = Writer(written[0]);
    let behavioral = MemoryBank::<_, 2, 1>(wl, written) { cell: BehavioralCell {} };
    let reference = Writer(low) { level: 0.5 };
    let eager = SenseAmp(line[0], low, sense, amp);
    let watch = Watch(low);
}
"#;

/// The ticks of the `ttol` a `cross` that writes none has, 1 ps.
const TTOL_TICKS: i64 = 1_000;

/// The table and the records of one run.
pub(crate) struct WalkthroughRun {
    /// The names of the columns.
    columns: Vec<String>,
    /// The rows of the table.
    rows: Vec<Vec<TableCell>>,
    /// Every record, in the order the run delivered them.
    records: Vec<Record>,
}

impl WalkthroughRun {
    /// The program of `section`: its fence, the models of its row, then `harness`.
    fn program(section: &str, harness: &str) -> String {
        let fence = GalleryText::galleries().into_iter().find(|gallery| gallery.section == section).unwrap_or_else(|| panic!("a fence of {section}"));
        format!("{}\n{harness}", GalleryText::assemble(&fence.block.text, GalleryText::fixtures_of(section)))
    }

    /// The program of `section` with the harness `name` that the gallery's own runs use.
    fn gallery_program(section: &str, name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-api/tests/fixtures/gallery_runs").join(format!("{name}.msl"));
        WalkthroughRun::program(section, &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))
    }

    /// A session over `program` for `analysis`, the rest of the request in `request`, `print` shown.
    fn session(program: &str, analysis: &str, print: &[&str], request: RequestOverrides) -> Result<Session, Failure> {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("gallery.msl");
        std::fs::write(&file, program).expect("write the program");
        let print = print.iter().map(|signal| signal.to_string()).collect();
        let request = RequestOverrides { analysis: Some(analysis.into()), top: Some("Gallery".into()), print, ..request };
        let project = Project::file(&file)?;
        Session::open(&project, &project.request(None, &request)?, &CompileCache::shared().settings())
    }

    /// The run of `WalkthroughRun::session`.
    fn of(program: &str, analysis: &str, print: &[&str], request: RequestOverrides) -> Result<WalkthroughRun, Failure> {
        let mut session = WalkthroughRun::session(program, analysis, print, request)?;
        let mut kept = Kept::default();
        let table = session.run(&mut kept)?;
        Ok(WalkthroughRun { columns: table.columns.clone(), rows: table.rows.to_vec(), records: kept.0 })
    }

    /// The transient of `program` to `stop` seconds, one row for each time point.
    pub(crate) fn transient(program: &str, stop: f64, print: &[&str]) -> WalkthroughRun {
        WalkthroughRun::of(program, "transient", print, RequestOverrides { stop: Some(stop), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The request of a `dc` run that moves `param` over `from`, `from + step` and on to `to`.
    fn sweep(param: &str, [from, to, step]: [f64; 3]) -> RequestOverrides {
        RequestOverrides { sweep: Some(param.into()), from: Some(from), to: Some(to), step: Some(step), ..RequestOverrides::default() }
    }

    /// The request of a small-signal run at the two frequencies `from` and `to`, whose noise is read at `output` when one is given.
    fn frequencies(from: f64, to: f64, output: Option<&str>) -> RequestOverrides {
        RequestOverrides { from: Some(from), to: Some(to), points: Some(2), output: output.map(str::to_string), ..RequestOverrides::default() }
    }

    /// Every analysis with an operating point that holds nothing fails `program` as singular; the texts of the failures.
    fn singular_outside_a_transient(program: &str, param: &str, output: &str) -> Vec<String> {
        let requests = [
            ("op", RequestOverrides::default()),
            ("dc", WalkthroughRun::sweep(param, [1e-12, 2e-12, 1e-12])),
            ("ac", WalkthroughRun::frequencies(1.0, 1e3, None)),
            ("noise", WalkthroughRun::frequencies(1.0, 1e3, Some(output))),
        ];
        requests.into_iter().map(|(analysis, request)| WalkthroughRun::singular(program, analysis, request)).collect()
    }

    /// The text of the failure of `program` in `analysis`, whose code is `E0503`.
    fn singular(program: &str, analysis: &str, request: RequestOverrides) -> String {
        WalkthroughRun::singular_text(analysis, WalkthroughRun::of(program, analysis, &[], request).err())
    }

    /// The text of the `failure` that `analysis` gave, whose code is `E0503`.
    fn singular_text(analysis: &str, failure: Option<Failure>) -> String {
        let failure = failure.unwrap_or_else(|| panic!("`{analysis}` has a solution"));
        assert_eq!(failure.code().map(|code| code.as_str()), Some("E0503"), "`{analysis}`: {failure}");
        failure.to_string()
    }

    /// The tick of one femtosecond at `time` seconds.
    fn tick(time: f64) -> i64 {
        (time * 1e15).round() as i64
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        let TableCell::Real(value) = cell else { panic!("{cell:?} is no real") };
        *value
    }

    /// The cells of an operating point, in the order they were asked for.
    fn values(&self) -> Vec<TableCell> {
        self.rows.iter().map(|row| row[1].clone()).collect()
    }

    /// The column `name`, or `Gallery.<name>`.
    fn column(&self, name: &str) -> usize {
        let full = format!("Gallery.{name}");
        self.columns.iter().position(|column| column == name || *column == full).unwrap_or_else(|| panic!("no column `{name}` in {:?}", self.columns))
    }

    /// The first column and the real `signal` holds, in every row.
    fn series(&self, signal: &str) -> Vec<(f64, f64)> {
        let column = self.column(signal);
        self.rows.iter().map(|row| (WalkthroughRun::real(&row[0]), WalkthroughRun::real(&row[column]))).collect()
    }

    /// What `signal` holds at the time point `tick`, and at the one after it with its time.
    fn around(&self, signal: &str, tick: i64) -> (f64, (f64, f64)) {
        let series = self.series(signal);
        let landed: Vec<usize> = (0..series.len()).filter(|index| WalkthroughRun::tick(series[*index].0) == tick).collect();
        let [index] = landed[..] else { panic!("{} time points at tick {tick}", landed.len()) };
        (series[index].1, series[index + 1])
    }

    /// Whether the voltage `found` is `expected`, under the bound of a transient.
    fn holds(expected: f64, found: f64) -> bool {
        ToleranceContract::TRAN_VOLTAGE.holds(expected, found)
    }

    /// `signal` follows `expected`, a function of the time in seconds, at every time point after tick `after` up to tick `until`.
    fn follows(&self, signal: &str, (after, until): (i64, i64), expected: impl Fn(f64) -> f64) {
        let within: Vec<(f64, f64)> = self.series(signal).into_iter().filter(|(time, _)| (after + 1..=until).contains(&WalkthroughRun::tick(*time))).collect();
        assert!(within.len() > 1, "`{signal}` has {} time points from tick {after} to {until}", within.len());
        for (time, value) in within {
            assert!(WalkthroughRun::holds(expected(time), value), "`{signal}` at {time:e} s is {value}, expected {}", expected(time));
        }
    }

    /// The records `stream` of the instance `Gallery.<instance>`: the tick, the microstep, and the fields as text.
    pub(crate) fn records(&self, instance: &str, stream: &str) -> Vec<(i64, u32, String)> {
        let path = format!("Gallery.{instance}");
        let of_instance = self.records.iter().filter(|record| record.instance == path && record.stream == stream);
        of_instance.map(|record| (WalkthroughRun::tick(record.time.expect("a time")), record.microstep, WalkthroughRun::fields(record))).collect()
    }

    /// The fields of `record`, `name=value` with a space between.
    fn fields(record: &Record) -> String {
        let shown = record.fields.iter().map(|(name, value)| match value {
            RecordField::Real(value) => format!("{name}={value}"),
            RecordField::Bool(value) => format!("{name}={value}"),
            RecordField::Integer(value) => format!("{name}={value}"),
            other => panic!("field `{name}` holds {other:?}"),
        });
        shown.collect::<Vec<_>>().join(" ")
    }

    /// Whether the run has a time point on the tick `tick`: `on settle()` runs at time points alone.
    fn lands_on(&self, tick: i64) -> bool {
        self.records("watch", "point").iter().any(|(at, _, _)| *at == tick)
    }
}

/// The binary search of `SarLogic`, by its definition.
struct BinarySearch;

impl BinarySearch {
    /// The period of the clocks, in ticks.
    const PERIOD: i64 = 10_000_000;

    /// The records of one conversion whose first edge is at tick `first` and whose code is `result`. The trial of bit `b` is the bits of the result above
    /// `b`, and `b` set; each edge judges one bit and tries the next, and the ninth ends the search.
    fn records(first: i64, result: u32) -> Vec<(i64, u32, String)> {
        let trial = |bit: u32| (result >> (bit + 1) << (bit + 1)) | 1 << bit;
        let mut found: Vec<(i64, u32, String)> = (0..8u32).map(|edge| (first + i64::from(edge) * BinarySearch::PERIOD, 1, format!("code={} bit={} busy=true done=false", trial(7 - edge), 7 - edge))).collect();
        found.push((first + 8 * BinarySearch::PERIOD, 1, format!("code={result} bit=0 busy=false done=true")));
        found
    }

    /// The record of the initial values, at `(0, 0)`.
    fn initial() -> (i64, u32, String) {
        (0, 0, "code=128 bit=7 busy=false done=false".to_string())
    }
}

#[test]
fn converter_operating_point_holds_the_first_trial_at_half_the_reference() {
    // `code` holds 0x80 = 128 from (0, 0), so v(src) = vref · 128 / 256 = 0.5 V; no load draws a flow, so `core` and `vdac` stand there too. `held` is 0.0,
    // so v(vh, vdac) = -0.5 V and the comparator commits the false it has.
    let program = WalkthroughRun::gallery_program("F.1", "f1");
    let print = ["code", "done", "adc.cmp", "adc.vh", "adc.dac.src", "adc.dac.core", "adc.vdac"];
    let found = WalkthroughRun::of(&program, "op", &print, RequestOverrides::default()).unwrap_or_else(|failure| panic!("{failure}")).values();
    assert_eq!(found[..3], [TableCell::Integer(128), TableCell::Bool(false), TableCell::Bool(false)]);
    for (cell, (name, expected)) in found[3..].iter().zip([("vh", 0.0), ("src", 0.5), ("core", 0.5), ("vdac", 0.5)]) {
        assert!(ToleranceContract::DC_VOLTAGE.holds(expected, WalkthroughRun::real(cell)), "`{name}` holds {cell:?}, expected {expected}");
    }
}

#[test]
fn converter_dc_sweep_solves_each_point_and_runs_its_reactions() {
    // v(vdac) = vref / 2 at each point. At vref = -1 V the held 0 V is above the converter's -0.5 V, so `up` fires at that point and `cmp` is true there.
    let program = WalkthroughRun::gallery_program("F.1", "f1");
    let run = WalkthroughRun::of(&program, "dc", &["adc.vdac", "adc.cmp"], WalkthroughRun::sweep("adc.dac.vref", [1.0, -1.0, -2.0])).unwrap_or_else(|failure| panic!("{failure}"));
    let levels: Vec<&TableCell> = run.rows.iter().map(|row| &row[2]).collect();
    assert_eq!(levels, [&TableCell::Bool(false), &TableCell::Bool(true)]);
    for (vref, vdac) in run.series("adc.vdac") {
        assert!(ToleranceContract::DC_VOLTAGE.holds(vref / 2.0, vdac), "at vref = {vref} V, `vdac` is {vdac}");
    }
}

#[test]
fn converter_no_small_signal_passes_the_held_sample() {
    // `held` and `code` are constant in a sweep, so the unit signal at `vin` reaches neither `vh` nor the converter.
    let program = WalkthroughRun::program("F.1", CONVERTERS);
    let run = WalkthroughRun::of(&program, "ac", &["vin", "adc.vh", "adc.dac.src", "adc.vdac"], WalkthroughRun::frequencies(1.0, 1e9, None)).unwrap_or_else(|failure| panic!("{failure}"));
    for (signal, expected) in [("vin", 1.0), ("adc.vh", 0.0), ("adc.dac.src", 0.0), ("adc.vdac", 0.0)] {
        for (frequency, magnitude) in run.series(&format!("mag(Gallery.{signal})")) {
            assert!(ToleranceContract::AC_MAGNITUDE.holds(expected, magnitude), "`{signal}` at {frequency} Hz is {magnitude}, expected {expected}");
        }
    }
}

#[test]
fn converter_and_array_have_no_noise() {
    // The resistances are contributions and no model has a `noise` instance: a resistor with thermal noise would give 4·k·T·r.
    for (section, name, output) in [("F.1", "f1", "adc.vdac"), ("F.3", "f3", "dram.bl[0]")] {
        let run = WalkthroughRun::of(&WalkthroughRun::gallery_program(section, name), "noise", &[], WalkthroughRun::frequencies(1.0, 1e9, Some(output))).unwrap_or_else(|failure| panic!("{failure}"));
        let densities: Vec<f64> = run.series("onoise").into_iter().map(|(_, density)| density).collect();
        assert_eq!(densities, [0.0, 0.0], "{section}");
    }
}

#[test]
fn converter_one_conversion_microstep_by_microstep() {
    // `start` rises at tick 2 ns, `clk` at 5 ns and each 10 ns after: nine edges search floor(256 · 0.7) = 179. The sample is taken once: the input leaves
    // 0.7 V at 22 ns and the search does not see it.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.1", CONVERTERS), 90e-9, &["adc.vh", "adc.vdac", "adc.dac.src", "adc.dac.core"]);
    assert_eq!(run.records("adc.sh", "held"), [(0, 0, "v=0".to_string()), (2_000_000, 1, "v=0.7".to_string())]);
    let mut expected = vec![BinarySearch::initial()];
    expected.extend(BinarySearch::records(5_000_000, 179));
    assert_eq!(run.records("adc.logic", "search"), expected);
    // `vh` is a source with no state: the row of 2 ns holds the old sample and the next one the new
    let (before, (first, after)) = run.around("adc.vh", 2_000_000);
    assert!(WalkthroughRun::holds(0.0, before) && WalkthroughRun::holds(0.7, after), "`vh` goes from {before} to {after}");
    // that step reads the jump, so the crossing is not located: it fires at its end, at microstep 0 (§15.2 rule 4), and `cmp` follows one microstep later
    let comparator = run.records("adc.comp", "cmp");
    assert_eq!(comparator[..2], [(0, 0, "q=false".to_string()), (WalkthroughRun::tick(first), 1, "q=true".to_string())]);
    assert_eq!(run.records("adc.comp", "rise")[0].0, WalkthroughRun::tick(first));
    assert_eq!(run.records("adc.comp", "rise")[0].1, 0);
    // at (0, 0) `dn` fires through its `init()` arm, and commits the false `cmp` has
    let first_fall = &run.records("adc.comp", "fall")[0];
    assert_eq!((first_fall.0, first_fall.1), (0, 0));
    // no load on `vdac`: no drop over `rsw`
    for (core, output) in run.series("adc.dac.core").iter().zip(run.series("adc.vdac")) {
        assert!(WalkthroughRun::holds(core.1, output.1), "`core` and `vdac` differ at {:e} s: {core:?}, {output:?}", core.0);
    }
}

#[test]
fn converter_settles_and_its_crossing_is_located() {
    // At 15 ns `code` goes from 128 to 192: `src` steps from 0.5 to 0.75 V while `core` keeps its charge and follows 0.75 - 0.25·exp(-t / 50 ps), with
    // rout · cpar = 1 kΩ · 50 fF. 1 mV is the relative tolerance of a step at this level.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.1", CONVERTERS), 16e-9, &["adc.dac.src", "adc.dac.core"]);
    let (before, (_, after)) = run.around("adc.dac.src", 15_000_000);
    assert!(WalkthroughRun::holds(0.5, before) && WalkthroughRun::holds(0.75, after), "`src` goes from {before} to {after}");
    let settling = |time: f64| 0.75 - 0.25 * (-(time - 15e-9) / 50e-12).exp();
    run.follows("adc.dac.core", (15_000_000, 16_000_000), settling);
    // it passes the held 0.7 V at 50 ps · ln(0.25 / 0.05) = 80.47 ps, with a slope of 1 mV/ps: the same 1 mV is 1 ps
    let crossing = 15e-9 + 50e-12 * 5f64.ln();
    let falls = run.records("adc.comp", "fall");
    assert_eq!(falls.len(), 2, "one of the operating point and one of the crossing: {falls:?}");
    assert!((falls[1].0 - WalkthroughRun::tick(crossing)).abs() <= TTOL_TICKS, "the crossing is at tick {}, expected {crossing:e} s", falls[1].0);
    assert_eq!(run.records("adc.comp", "cmp").last(), Some(&(falls[1].0, 1, "q=false".to_string())));
}

#[test]
fn converter_with_a_start_high_at_zero_or_after_done() {
    // `begun`: `clk` and `start` are high at 0 and neither rose, so the search begins at the first rise of `clk`, 11 ns, on the held 0.0: every bit is cleared.
    // `again`: `start` rises at 2 ns and stays. The edge after `done`, 98 ns, begins the same search on the same sample, which 0.3 V at the input since 22 ns
    // did not change; the edge that ends a search begins none.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.1", CONVERTERS), 180e-9, &["adc.vh"]);
    let begun: Vec<(i64, u32, String)> = [vec![BinarySearch::initial()], BinarySearch::records(11_000_000, 0)].concat();
    assert_eq!(run.records("begun.logic", "search")[..10], begun);
    assert_eq!(run.records("begun.sh", "held"), [(0, 0, "v=0".to_string())]);
    let again: Vec<(i64, u32, String)> = [vec![BinarySearch::initial()], BinarySearch::records(8_000_000, 179), BinarySearch::records(98_000_000, 179)].concat();
    assert_eq!(run.records("again.logic", "search"), again);
    assert_eq!(run.records("again.sh", "held").len(), 2, "the initial value and one sample");
}

#[test]
fn converter_time_points_of_a_conversion() {
    // The rise of `start`, the nine edges of the search and each located crossing; not the fall of `start` (7 ns), a falling edge of `clk`, or a rising edge
    // whose guards are false (95 ns, after `done` with `start` low).
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.1", CONVERTERS), 97e-9, &["adc.vh"]);
    let rises = (0..9).map(|edge| 5_000_000 + edge * BinarySearch::PERIOD);
    for tick in std::iter::once(2_000_000).chain(rises.clone()) {
        assert!(run.lands_on(tick), "no time point on tick {tick}");
    }
    for tick in std::iter::once(7_000_000).chain(rises.map(|rise| rise + BinarySearch::PERIOD / 2)).chain([95_000_000]) {
        assert!(!run.lands_on(tick), "a time point on tick {tick}");
    }
    for (tick, _, _) in run.records("adc.comp", "cmp") {
        assert!(run.lands_on(tick), "the comparator changed at tick {tick}, which is no time point");
    }
}

#[test]
fn loop_start() {
    // `clk` rises at (0, 1) and the divider counts that edge at (0, 2). A reference high at 0 has not risen: `up` waits for the rise of 3 ns. Until the first
    // edge of `fdiv`, at 2.75 ns, no flow enters the filter: both held nodes stay at 0 V when the holds are released.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.2", DETECTORS), 3.1e-9, &["pll.vc", "pll.mid"]);
    assert_eq!(run.records("pll.vco", "clock")[..2], [(0, 0, "clk=false".to_string()), (0, 1, "clk=true".to_string())]);
    assert_eq!(run.records("pll.div", "divider")[..2], [(0, 0, "cnt=0 q=false".to_string()), (0, 2, "cnt=1 q=false".to_string())]);
    assert_eq!(run.records("begun", "detector"), [(0, 0, "up=false dn=false".to_string()), (3_000_000, 1, "up=true dn=false".to_string())]);
    for signal in ["pll.vc", "pll.mid"] {
        run.follows(signal, (-1, 2_749_000), |_| 0.0);
    }
}

#[test]
fn loop_detector_edge_by_edge() {
    // `treset` is 50 ps. Every reference rises at 1.1 ns; `fdiv` follows at 1.3 ns, and in `both` it rises in the same microstep.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.2", DETECTORS), 2e-9, &["load"]);
    let detector = |tick: i64, microstep: u32, up: bool, dn: bool| (tick, microstep, format!("up={up} dn={dn}"));
    let lead = [detector(0, 0, false, false), detector(1_100_000, 1, true, false), detector(1_300_000, 1, true, true), detector(1_350_000, 0, false, false)];
    assert_eq!(run.records("lead", "detector"), lead);
    let both = [detector(0, 0, false, false), detector(1_100_000, 1, true, true), detector(1_150_000, 0, false, false)];
    assert_eq!(run.records("both", "detector"), both);
    // a second rise of the reference on the reset tick counts: `up` falls at microstep 0 and rises at microstep 1
    assert_eq!(run.records("tick", "detector"), [&lead[..], &[detector(1_350_000, 1, true, false)]].concat());
    // one at 1.32 ns, with the reset due, is lost
    assert_eq!(run.records("lost", "detector"), lead);
    // the pump of `lead` on 1 kΩ: icp · r = 100 µA · 1 kΩ = 0.1 V while `up` alone is high, and icp - icp = 0 while both are
    let (before, (_, after)) = run.around("load", 1_100_000);
    assert!(WalkthroughRun::holds(0.0, before) && WalkthroughRun::holds(0.1, after), "`load` goes from {before} to {after}");
    run.follows("load", (1_100_000, 1_300_000), |_| 0.1);
    run.follows("load", (1_300_000, 2_000_000), |_| 0.0);
}

#[test]
fn loop_time_points_and_frequency() {
    // At `vc` = 0 the oscillator runs at f0 = 1 GHz: after the edge at 0 its phase passes -0.25 at 0.75 ns and each 1 ns after, and the divider's output moves
    // at every fourth edge: 125 MHz.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.2", DETECTORS), 7e-9, &["pll.vc"]);
    let clock = run.records("pll.vco", "clock");
    let rises: Vec<i64> = clock.iter().filter(|(_, _, fields)| fields == "clk=true").map(|(tick, _, _)| *tick).collect();
    for (found, expected) in rises.iter().zip([0, 750_000, 1_750_000, 2_750_000]) {
        assert!((found - expected).abs() <= TTOL_TICKS, "the oscillator rises at tick {found}, expected {expected} within 1 ps");
    }
    let divider = run.records("pll.div", "divider");
    let counts: Vec<&str> = divider[1..].iter().map(|(_, _, fields)| fields.as_str()).collect();
    assert_eq!(counts, ["cnt=1 q=false", "cnt=2 q=false", "cnt=3 q=false", "cnt=0 q=true", "cnt=1 q=true", "cnt=2 q=true", "cnt=3 q=true", "cnt=0 q=false"]);
    assert_eq!(divider[1..].iter().map(|(tick, microstep, _)| (*tick, *microstep)).collect::<Vec<_>>(), rises.iter().map(|tick| (*tick, 2)).collect::<Vec<_>>());
    // time points: the edges the detectors hear, their resets, and every edge of the oscillator, also one that only moves the counter
    for tick in [1_100_000, 1_300_000, 1_350_000, 4_000_000, 4_050_000].into_iter().chain(clock.iter().map(|(tick, _, _)| *tick)) {
        assert!(run.lands_on(tick), "no time point on tick {tick}");
    }
    // the wrap of the phase, half a cycle after 1 ns
    assert!(run.records("watch", "point").iter().any(|(tick, _, _)| (tick - 1_500_000).abs() <= TTOL_TICKS), "no time point at the wrap of 1.5 ns");
    // not the fall of a reference, which nothing hears, nor the reset of `both`, whose outputs no `analog` reads
    for tick in [1_200_000, 1_150_000] {
        assert!(!run.lands_on(tick), "a time point on tick {tick}");
    }
}

#[test]
fn loop_every_analysis_without_holds_is_singular_at_the_filter() {
    // The four analyses from the initial values, and those with a small signal at the last instant of a transient, which releases the holds (§16.4.2).
    let program = WalkthroughRun::gallery_program("F.2", "f2");
    let mut texts = WalkthroughRun::singular_outside_a_transient(&program, "pll.c2", "pll.vc");
    let request = RequestOverrides { stop: Some(1e-9), ..RequestOverrides::default() };
    let mut session = WalkthroughRun::session(&program, "transient", &["pll.vc"], request).unwrap_or_else(|failure| panic!("{failure}"));
    session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
    let there = [("ac", RequestAnalysis::Ac { from: 1.0, to: 1e3, grid: RequestGrid::Points(2) }), ("noise", RequestAnalysis::Noise { output: "pll.vc".into(), input: None, from: 1.0, to: 1e3, grid: RequestGrid::Points(2) })];
    for (analysis, request) in there {
        texts.push(WalkthroughRun::singular_text(analysis, session.analyze_here(request, &["pll.vc".to_string()], &mut Ignore).err()));
    }
    for text in texts {
        assert!(text.contains("Gallery.pll.vc") && text.contains("Gallery.pll.mid"), "the failure names `vc` and `mid`: {text}");
    }
}

#[test]
fn array_operating_point_with_the_switches_on_and_off() {
    // With no flow through an open cell each bit line stands at `vref`, 0.5 V, through `ron` (the gallery's harness) or `roff` (this file's); each storage node
    // at 0 V through its leak.
    for program in [WalkthroughRun::gallery_program("F.3", "f3"), WalkthroughRun::program("F.3", ARRAYS)] {
        let print = ["dram.bl[0]", "dram.bl[1]", "dram.bank.cells[0][0].sn", "dram.bank.cells[1][1].sn"];
        let found = WalkthroughRun::of(&program, "op", &print, RequestOverrides::default()).unwrap_or_else(|failure| panic!("{failure}")).values();
        for (cell, (name, expected)) in found.iter().zip(print.into_iter().zip([0.5, 0.5, 0.0, 0.0])) {
            assert!(ToleranceContract::DC_VOLTAGE.holds(expected, WalkthroughRun::real(cell)), "`{name}` holds {cell:?}, expected {expected}");
        }
    }
}

#[test]
fn array_dc_sweep_solves_through_the_open_switch() {
    // The precharge is off: each bit line reaches `vref` through `roff` alone and follows `vpre`.
    let run = WalkthroughRun::of(&WalkthroughRun::program("F.3", ARRAYS), "dc", &["dram.bl[0]", "dram.bank.cells[0][0].sn"], WalkthroughRun::sweep("dram.vpre", [0.25, 0.75, 0.25])).unwrap_or_else(|failure| panic!("{failure}"));
    let lines = run.series("dram.bl[0]");
    assert_eq!(lines.len(), 3);
    for ((vpre, line), (_, storage)) in lines.into_iter().zip(run.series("dram.bank.cells[0][0].sn")) {
        assert!(ToleranceContract::DC_VOLTAGE.holds(vpre, line) && ToleranceContract::DC_VOLTAGE.holds(0.0, storage), "at vpre = {vpre} V the bit line holds {line} and the cell {storage}");
    }
}

#[test]
fn array_small_signal_of_a_cell_is_that_of_its_word_line() {
    // Two cells on a bit line with a unit signal. The word line of the first is high at the operating point: ron and cs make 1 / (1 + j·f / f0), which at
    // f0 = 1 / (2π · 5 kΩ · 30 fF) is 1/√2 at -45°. That of the second is low: no signal.
    let pole = 1.0 / (std::f64::consts::TAU * 5e3 * 30e-15);
    let program = WalkthroughRun::program("F.3", ARRAYS);
    let run = WalkthroughRun::of(&program, "ac", &["driven.cells[0][0].sn", "driven.cells[1][0].sn"], WalkthroughRun::frequencies(pole / 1e6, pole, None)).unwrap_or_else(|failure| panic!("{failure}"));
    let columns = [("mag", 0, 1.0, std::f64::consts::FRAC_1_SQRT_2), ("phase", 0, 0.0, -45.0), ("mag", 1, 0.0, 0.0)];
    for (quantity, row, low, high) in columns {
        // the phase column is in degrees, the bound of a phase in radians
        let holds = |expected: f64, value: f64| match quantity {
            "phase" => ToleranceContract::AC_PHASE.holds(expected.to_radians(), value.to_radians()),
            _ => ToleranceContract::AC_MAGNITUDE.holds(expected, value),
        };
        let found: Vec<f64> = run.series(&format!("{quantity}(Gallery.driven.cells[{row}][0].sn)")).into_iter().map(|(_, value)| value).collect();
        assert!(holds(low, found[0]) && holds(high, found[1]), "{quantity} of cell {row}: {found:?}, expected {low} and {high}");
    }
}

#[test]
fn array_charge_is_shared_kept_and_shared_again() {
    // The word line is high from 1 to 4 ns and from 7 ns. Sharing keeps cs·v(sn) + cbl·v(bl), with cs / (cs + cbl) = 3/13, and closes the difference with
    // ron · cs · cbl / (cs + cbl) = 5 kΩ · 3000/130 fF = 115.4 ps. 0.5 mV is the relative tolerance of a step at this level.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.3", ARRAYS), 9e-9, &["dram.bl[0]", "dram.bank.cells[0][0].sn"]);
    let (line, cell) = ("dram.bl[0]", "dram.bank.cells[0][0].sn");
    let constant = 5e3 * 30e-15 * 100e-15 / 130e-15;
    let sharing = |since: f64, stored: f64| move |time: f64| (0.5 - stored) * (1.0 - (-(time - since) / constant).exp());
    let (first, second) = (sharing(1e-9, 0.0), sharing(7e-9, 0.5 * 10.0 / 13.0));
    let shared = 0.5 * 10.0 / 13.0;
    run.follows(line, (0, 1_000_000), |_| 0.5);
    run.follows(line, (1_000_000, 4_000_000), |time| 0.5 - first(time) * 3.0 / 13.0);
    run.follows(cell, (1_000_000, 4_000_000), |time| first(time) * 10.0 / 13.0);
    // the word line falls: the cell keeps the shared level, not its 0 V, also while the precharge (ron · cbl = 10 ps) takes the line back to 0.5 V
    run.follows(cell, (4_000_000, 7_000_000), |_| shared);
    run.follows(line, (4_000_000, 5_000_000), |_| shared);
    run.follows(line, (5_000_000, 7_000_000), |time| 0.5 - (0.5 - shared) * (-(time - 5e-9) / 10e-12).exp());
    // the second read shares the level the first one left
    run.follows(line, (7_000_000, 9_000_000), |time| 0.5 - second(time) * 3.0 / 13.0);
    run.follows(cell, (7_000_000, 9_000_000), |time| shared + second(time) * 10.0 / 13.0);
}

#[test]
fn array_sense_amplifier_reads_at_a_rise() {
    // `sense` is high at 0, falls at 2 ns and rises at 8 ns. `eager` stands 0.5 V above its reference all along: it stays false until that rise, whose commit
    // applies at (8 ns, 1). The amplifier of the array reads the shared line, under its reference: false.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.3", ARRAYS), 9e-9, &["dram.bl[0]"]);
    assert_eq!(run.records("eager", "sensed"), [(0, 0, "q=false".to_string()), (8_000_000, 1, "q=true".to_string())]);
    assert_eq!(run.records("dram.sa[0]", "sensed"), [(0, 0, "q=false".to_string())]);
    // time points: the changes of the word line and of the precharge, and the rise the reaction probes at; not the fall of `sense`
    for tick in [1_000_000, 4_000_000, 5_000_000, 6_000_000, 7_000_000, 8_000_000] {
        assert!(run.lands_on(tick), "no time point on tick {tick}");
    }
    assert!(!run.lands_on(2_000_000), "a time point at the fall of `sense`");
}

#[test]
fn array_behavioral_cell_drives_and_stores() {
    // A writer of 0.9 V behind 1 kΩ and the cell's 2 kΩ. Word line low: 0.9 V. High with `bit` false: 0.9 · 2/3 = 0.6 V, above vdd / 2, so the fall at 4 ns
    // stores true. High again: (0.9/1k + 1/2k) / (1/1k + 1/2k) = 14/15 V.
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.3", ARRAYS), 9e-9, &["written[0]"]);
    assert_eq!(run.records("behavioral.cells[0][0]", "stored"), [(0, 0, "bit=false".to_string()), (4_000_000, 1, "bit=true".to_string())]);
    assert_eq!(run.records("behavioral.cells[1][0]", "stored"), [(0, 0, "bit=false".to_string())], "its word line never rose");
    // every row after an edge: the first step after it reads the change of the word line, and with the line low `bit` moves nothing
    for (window, expected) in [((-1, 1_000_000), 0.9), ((1_000_000, 4_000_000), 0.6), ((4_000_000, 7_000_000), 0.9), ((7_000_000, 9_000_000), 14.0 / 15.0)] {
        run.follows("written[0]", window, |_| expected);
    }
}

#[test]
fn switch_shares_the_charge_in_the_first_step_after_it_closes() {
    // The holds give 1 V and 0 V, and nothing moves until 1 ns. The step to 1 ns reads no change; the first one after it holds
    // 1 pF · 1 V / (1 pF + 3 pF) = 0.25 V on both, and there they stay. The charge is 1 pC all along.
    let run = WalkthroughRun::transient(&WalkthroughRun::gallery_program("F.5", "f5"), 2e-9, &["charge.a", "charge.b"]);
    run.follows("charge.a", (-1, 1_000_000), |_| 1.0);
    run.follows("charge.b", (-1, 1_000_000), |_| 0.0);
    let ((a_before, (_, a_after)), (b_before, (_, b_after))) = (run.around("charge.a", 1_000_000), run.around("charge.b", 1_000_000));
    assert!(WalkthroughRun::holds(1.0, a_before) && WalkthroughRun::holds(0.0, b_before), "at 1 ns: {a_before} and {b_before}");
    assert!(WalkthroughRun::holds(0.25, a_after) && WalkthroughRun::holds(0.25, b_after), "after 1 ns: {a_after} and {b_after}");
    for signal in ["charge.a", "charge.b"] {
        run.follows(signal, (1_000_000, 2_000_000), |_| 0.25);
    }
    for ((time, a), (_, b)) in run.series("charge.a").into_iter().zip(run.series("charge.b")) {
        // the charge over the 4 pF of the two, as a voltage
        let shared = (1e-12 * a + 3e-12 * b) / 4e-12;
        assert!(WalkthroughRun::holds(0.25, shared), "the charge at {time:e} s is that of {shared} V");
    }
}

#[test]
fn switch_closed_at_the_start_closes_a_loop_with_the_holds() {
    let open = WalkthroughRun::gallery_program("F.5", "f5");
    let closed = open.replace("out close: Bit = false", "out close: Bit = true");
    assert_ne!(open, closed, "the harness declares `close`");
    // the holds of `a` and `b` (1 V and 0 V) and the short between them
    let text = WalkthroughRun::singular(&closed, "transient", RequestOverrides { stop: Some(2e-9), ..RequestOverrides::default() });
    for named in ["Gallery.charge.a", "Gallery.charge.b", "flow of Gallery.charge.sw"] {
        assert!(text.contains(named), "the failure names `{named}`: {text}");
    }
    // with nothing held, no node has a DC path, whatever the switch
    for program in [&open, &closed] {
        for text in WalkthroughRun::singular_outside_a_transient(program, "charge.c1.c", "charge.a") {
            assert!(text.contains("Gallery.charge.a"), "the failure names the node: {text}");
        }
    }
}

#[test]
fn converter_sample_and_hold_draws_no_flow_from_its_input() {
    // 0.7 V behind 1 kohm: it stays 0.7 V through the sample and the search
    let harness = "module Stimulus(out clk: Bit = false, out start: Bit = false) {}\n\
                   digital for Stimulus { on clk.changed() { clk <- !clk after 5n; } on at(2n) { start <- true; } on at(7n) { start <- false; } }\n\
                   module Behind(p: Electrical) {}\nanalog for Behind { i(p) +> (v(p) - 0.7) / 1000.0; }\n\
                   module Gallery() {\n    signal clk: Bit;\n    signal start: Bit;\n    signal vin: Electrical;\n    signal code: Bit<u8>;\n    signal done: Bit;\n    let stimulus = Stimulus(clk, start);\n    let behind = Behind(vin);\n    let adc = SarAdc(vin, clk, start, code, done);\n}\n";
    let run = WalkthroughRun::transient(&WalkthroughRun::program("F.1", harness), 20e-9, &["vin"]);
    run.follows("vin", (-1, 20_000_000), |_| 0.7);
}

#[test]
fn loop_filter_states_stay_across_a_jump_of_the_pump() {
    // at 4 ns `up` rises with `dn` high and the pump goes from icp to 0. The charge c1 v(mid) + c2 v(vc) is
    // -100 uA x (4 - 2.75) ns = -125 fC on both sides, and each node leaves from its value with dv/dt of the filter alone
    let run = WalkthroughRun::transient(&WalkthroughRun::gallery_program("F.2", "f2"), 4.02e-9, &["pll.vc", "pll.mid"]);
    let (vc, (time, vc_after)) = run.around("pll.vc", 4_000_000);
    let (mid, (_, mid_after)) = run.around("pll.mid", 4_000_000);
    let step = time - 4e-9;
    for (node, expected, found) in [("vc", vc - (vc - mid) / (10e3 * 1e-12) * step, vc_after), ("mid", mid + (vc - mid) / (10e3 * 10e-12) * step, mid_after)] {
        assert!(WalkthroughRun::holds(expected, found), "`{node}` is {found} after the jump, expected {expected}");
    }
    for (fast, slow) in [(vc, mid), (vc_after, mid_after)] {
        // the charge over the 11 pF of the two, as a voltage
        let shared = (1e-12 * fast + 10e-12 * slow) / 11e-12;
        assert!(WalkthroughRun::holds(-125e-15 / 11e-12, shared), "the charge is that of {shared} V");
    }
}

#[test]
fn array_storage_node_is_probed_through_public_names_alone() {
    // the first word line is high: the cell stands at `vref`, 0.5 V, and a model reads it through `bank`, `cells` and `sn`
    let harness = "analog for Capacitor { i(p, n) +> c * ddt(p, n); }\nmodule Peek(p: Electrical) {}\n\
                   module Gallery() {\n    signal wl: [Bit; 2];\n    signal pre: Bit = true;\n    signal sense: Bit = false;\n    signal q: [Bit; 2];\n    signal seen: Electrical;\n    wl[0] = true;\n    wl[1] = false;\n    let dram = Dram::<2, 2>(wl, pre, sense, q);\n    let peek = Peek(seen);\n}\n\
                   analog for Gallery { v(seen) +> v(dram.bank.cells[0][0].sn); }\n";
    let program = WalkthroughRun::program("F.3", harness);
    let found = WalkthroughRun::of(&program, "op", &["seen"], RequestOverrides::default()).unwrap_or_else(|failure| panic!("{failure}")).values();
    assert!(ToleranceContract::DC_VOLTAGE.holds(0.5, WalkthroughRun::real(&found[0])), "`seen` holds {found:?}");
    assert!(program.contains("pub let bank"));
    let hidden = program.replace("pub let bank", "let bank");
    let failure = WalkthroughRun::of(&hidden, "op", &["seen"], RequestOverrides::default()).err().expect("`bank` is not `pub`");
    assert_eq!(failure.code().map(|code| code.as_str()), Some("E0343"), "{failure}");
}

#[test]
fn switch_open_leaves_the_second_node_with_no_dc_path_either() {
    // a resistor on `a` gives it a path: the failure then names `b`
    let program = WalkthroughRun::gallery_program("F.5", "f5");
    let grounded = format!("{program}\nanalog for Gallery {{ i(charge.a) +> v(charge.a) / 1000.0; }}\n");
    let text = WalkthroughRun::singular(&grounded, "op", RequestOverrides::default());
    assert!(text.contains("Gallery.charge.b"), "the failure names the node: {text}");
}
