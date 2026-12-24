//! The walkthroughs of the analog gallery (Appendix D), on the designs of the gallery's own harnesses: the operating point, the
//! sweeps, the small-signal and noise analyses and the instants the walkthrough rows state. Every expected value is the row's own
//! number or a closed form written beside the assertion. The same bench runs the models of Appendix E (`gallery_e`).

use std::path::PathBuf;

use piperine_api::{At, Failure, HostValue, Project, RequestAnalysis, RequestGrid, RequestOverrides, Session, Table, TableCell};
use piperine_language_fixtures::gallery::GalleryText;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::ToleranceContract;
use piperine_parity::sinks::Ignore;

use crate::gallery_f::WalkthroughRun;

/// The top module of every gallery program.
const TOP: &str = "Gallery";

/// The tick of the digital engine: an instant of a run is a multiple of it.
const TICK: f64 = 1e-15;

/// The time tolerance of a `cross` that writes none: how late a located instant may be.
const TTOL: f64 = 1e-12;

/// One gallery program: the fence of a section, the fixtures of its row and a root module that places the model.
pub(crate) struct GalleryBench {
    program: String,
}

impl GalleryBench {
    /// The fence of `section` with the closure's harness `tests/fixtures/gallery_runs/<name>.msl` of `piperine-api`.
    pub(crate) fn harnessed(section: &str, name: &str) -> GalleryBench {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../piperine-api/tests/fixtures/gallery_runs").join(format!("{name}.msl"));
        let harness = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        GalleryBench::placed(section, &harness)
    }

    /// The fence of `section` with the root modules written in `root`, for a row the closure's harness does not reach.
    pub(crate) fn placed(section: &str, root: &str) -> GalleryBench {
        let fence = GalleryText::galleries().into_iter().find(|gallery| gallery.section == section).unwrap_or_else(|| panic!("a fence of {section}"));
        let mut program = GalleryText::assemble(&fence.block.text, GalleryText::fixtures_of(section));
        program.push('\n');
        program.push_str(root);
        GalleryBench { program }
    }

    /// The source of the program, for a run whose records are read.
    pub(crate) fn program(&self) -> &str {
        &self.program
    }

    /// The program with `written`, which it holds, replaced by `with`.
    pub(crate) fn replacing(mut self, written: &str, with: &str) -> GalleryBench {
        assert!(self.program.contains(written), "the program writes `{written}`");
        self.program = self.program.replace(written, with);
        self
    }

    /// The session of the program under `overrides`, or why it did not open.
    pub(crate) fn open(&self, overrides: RequestOverrides) -> Result<Session, Failure> {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("gallery.msl");
        std::fs::write(&file, &self.program).expect("write the program");
        let overrides = RequestOverrides { top: Some(TOP.into()), ..overrides };
        let project = Project::file(&file)?;
        let spec = project.request(None, &overrides)?;
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The table of one run, or why there is none.
    pub(crate) fn attempt(&self, overrides: RequestOverrides) -> Result<Table, Failure> {
        self.open(overrides)?.run(&mut Ignore)
    }

    /// The table of one run that ends.
    pub(crate) fn run(&self, overrides: RequestOverrides) -> GalleryReading {
        let table = self.attempt(overrides).unwrap_or_else(|failure| panic!("{failure}"));
        GalleryReading { table }
    }

    /// The overrides of the analysis `analysis` that prints `signals`.
    pub(crate) fn request(analysis: &str, signals: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), print: signals.iter().map(|signal| signal.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// The operating point, with `signals`.
    pub(crate) fn operating_point(&self, signals: &[&str]) -> GalleryReading {
        self.run(GalleryBench::request("op", signals))
    }

    /// A transient to `stop` seconds with `signals`: a row at every accepted step, or on the grid of `print_step`.
    pub(crate) fn transient(&self, stop: f64, print_step: Option<f64>, signals: &[&str]) -> GalleryReading {
        self.run(RequestOverrides { stop: Some(stop), print_step, ..GalleryBench::request("transient", signals) })
    }

    /// A `dc` sweep of the param `sweep` from `from` to `to` by `step`, with `signals`.
    pub(crate) fn sweep(&self, sweep: &str, from: f64, to: f64, step: f64, signals: &[&str]) -> GalleryReading {
        self.run(RequestOverrides { sweep: Some(sweep.into()), from: Some(from), to: Some(to), step: Some(step), ..GalleryBench::request("dc", signals) })
    }

    /// The overrides of a small-signal or noise run from 1 MHz to 100 MHz, one point a decade: 1, 10 and 100 MHz.
    fn frequencies(analysis: &str, signals: &[&str]) -> RequestOverrides {
        RequestOverrides { from: Some(1e6), to: Some(1e8), per_decade: Some(1), ..GalleryBench::request(analysis, signals) }
    }

    /// An `ac` run over 1, 10 and 100 MHz: the columns `freq`, then magnitude and phase (degrees) of each of `signals`.
    pub(crate) fn small_signal(&self, signals: &[&str]) -> GalleryReading {
        self.run(GalleryBench::frequencies("ac", signals))
    }

    /// A `noise` run over 1, 10 and 100 MHz at the node `output`: the columns `freq` and `onoise`.
    pub(crate) fn noise(&self, output: &str) -> GalleryReading {
        self.run(RequestOverrides { output: Some(output.into()), ..GalleryBench::frequencies("noise", &[]) })
    }

    /// Why an analysis that must fail fails: the code and the text.
    pub(crate) fn failure_of(&self, overrides: RequestOverrides) -> (String, String) {
        match self.attempt(overrides) {
            Ok(table) => panic!("a failure, found the table {table:?}"),
            Err(failure) => (failure.code().map(|code| code.as_str().to_string()).unwrap_or_default(), failure.to_string()),
        }
    }
}

/// The table of one gallery run, read by column.
pub(crate) struct GalleryReading {
    table: Table,
}

impl GalleryReading {
    /// The number of rows.
    pub(crate) fn len(&self) -> usize {
        self.table.rows.len()
    }

    /// The real of `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The cell of row `row` and column `column`, counted from 0; column 0 of a transient is the time.
    pub(crate) fn cell(&self, row: usize, column: usize) -> &TableCell {
        &self.table.rows[row][column]
    }

    /// The real in row `row` of column `column`.
    pub(crate) fn number(&self, row: usize, column: usize) -> f64 {
        GalleryReading::real(self.cell(row, column))
    }

    /// The value an operating point gives the signal printed at place `place` of the print list.
    pub(crate) fn value(&self, place: usize) -> &TableCell {
        self.cell(place, 1)
    }

    /// The real value an operating point gives the signal printed at place `place`.
    pub(crate) fn voltage(&self, place: usize) -> f64 {
        GalleryReading::real(self.value(place))
    }

    /// The times of the rows of a transient.
    pub(crate) fn times(&self) -> Vec<f64> {
        (0..self.len()).map(|row| self.number(row, 0)).collect()
    }

    /// The first row at `time`, or late by no more than `slack`.
    pub(crate) fn row_at(&self, time: f64, slack: f64) -> usize {
        let found = self.times().iter().position(|held| *held >= time - TICK / 2.0 && *held <= time + slack);
        found.unwrap_or_else(|| panic!("no row at {time:e} s: {:?}", self.times()))
    }

    /// Whether no row is within `slack` of `time`.
    pub(crate) fn skips(&self, time: f64, slack: f64) -> bool {
        self.times().iter().all(|held| (held - time).abs() > slack)
    }

    /// The voltage `found` is the voltage `expected`, under the bound of the transient.
    pub(crate) fn assert_voltage(found: f64, expected: f64, what: &str) {
        assert!(ToleranceContract::TRAN_VOLTAGE.holds(expected, found), "{what} is {found}, expected {expected}");
    }
}

/// D.1: the straight-segment source into its load.
struct PiecewiseSource;

impl PiecewiseSource {
    /// The points of the closure's harness.
    const POINTS: &str = "[(0.0, 0.0), (1u, 2.0), (3u, 1.0)]";

    /// The same corners with a first level of 0.5 V, which a source that drives nothing does not give.
    const RAISED: &str = "[(0.0, 0.5), (1u, 2.0), (3u, 1.0)]";

    /// The harness's root with `points` and a load whose conductance a `dc` sweep can walk and that may carry a stimulus.
    fn root(points: &str, stimulus: &str) -> GalleryBench {
        let root = format!(
            "module Load(p: Electrical, n: Electrical) {{ g: f64 = 1m; }}\nanalog for Load {{ i(p, n) +> g * v(p, n){stimulus}; }}\n\
             module Gallery() {{\n    signal sink: Electrical;\n    let source = Pwl::<3>(sink, gnd) {{ points: {points} }};\n    let load = Load(sink, gnd);\n}}\n"
        );
        GalleryBench::placed("D.1", &root)
    }
}

#[test]
fn d1_operating_point_is_the_first_point_and_no_at_has_fired() {
    // `now()` is 0, so `y = points[0].1 = 0` V and `seg`'s initial value 0 stands
    let point = GalleryBench::harnessed("D.1", "d1").operating_point(&["sink", "source.seg"]);
    assert_eq!(point.voltage(0), 0.0);
    assert_eq!(point.value(1), &TableCell::Integer(0));
}

#[test]
fn d1_operating_point_holds_the_first_level_also_below_a_first_time() {
    // `now()` is 0: the first level, 0.5 V, when its time is 0; with a first time of 1 us the clamp is 0 and it is the same
    for points in [PiecewiseSource::RAISED, "[(1u, 0.5), (2u, 2.0), (3u, 1.0)]"] {
        let point = PiecewiseSource::root(points, "").operating_point(&["sink"]);
        GalleryReading::assert_voltage(point.voltage(0), 0.5, "`sink`");
    }
}

#[test]
fn d1_seg_is_committed_at_the_start_and_at_each_corner() {
    // a second block listens: `seg.changed()` fires for the first commit, at (0, 0), and one microstep after each corner
    let listener = "digital<N> for Pwl<N> { on seg.changed() { emit(\"segment\", seg: seg); } }\n";
    let bench = PiecewiseSource::root(PiecewiseSource::RAISED, "");
    let run = WalkthroughRun::transient(&format!("{listener}{}", bench.program()), 4e-6, &["sink"]);
    let expected = [(0, 0, "seg=0".to_string()), (1_000_000_000, 1, "seg=1".to_string()), (3_000_000_000, 1, "seg=2".to_string())];
    assert_eq!(run.records("source", "segment"), expected);
}

#[test]
fn d1_every_corner_is_a_time_point_where_the_segment_changes_and_the_value_holds() {
    let run = GalleryBench::harnessed("D.1", "d1").transient(4e-6, None, &["sink", "source.seg"]);
    // the corners (1 us, 2 V) and (3 us, 1 V): the source is continuous there and only its slope changes, to
    // (1 - 2) V / 2 us and then to 0 past the last point
    for (corner, level, segment_after, slope) in [(1e-6, 2.0, 1, -0.5e6), (3e-6, 1.0, 2, 0.0)] {
        let row = run.row_at(corner, TICK);
        GalleryReading::assert_voltage(run.number(row, 1), level, "`sink` at a corner");
        let after = row + 1;
        assert_eq!(run.cell(after, 2), &TableCell::Integer(segment_after), "`seg` after the corner at {corner:e} s");
        let found = (run.number(after, 1) - level) / (run.number(after, 0) - corner);
        assert!(ToleranceContract::TRAN_VOLTAGE.holds(slope, found), "slope {found} after {corner:e} s, expected {slope}");
    }
    GalleryReading::assert_voltage(run.number(run.len() - 1, 1), 1.0, "`sink` after the last corner");
}

#[test]
fn d1_dc_holds_the_value_of_time_zero_and_never_fires_at() {
    let swept = PiecewiseSource::root(PiecewiseSource::RAISED, "").sweep("Gallery.load.g", 1e-3, 3e-3, 1e-3, &["sink", "source.seg"]);
    assert_eq!(swept.len(), 3);
    for row in 0..swept.len() {
        GalleryReading::assert_voltage(swept.number(row, 1), 0.5, "`sink`");
        assert_eq!(swept.cell(row, 2), &TableCell::Integer(0), "`seg` at point {row}");
    }
}

#[test]
fn d1_ac_is_a_short() {
    // the load drives 1 mA of stimulus into the branch: a potential source of zero small-signal value holds its node at 0
    let swept = PiecewiseSource::root(PiecewiseSource::POINTS, " + ac_stim(1m)").small_signal(&["sink"]);
    assert_eq!(swept.len(), 3);
    for row in 0..swept.len() {
        assert!(swept.number(row, 1).abs() <= ToleranceContract::AC_MAGNITUDE.floor(), "|sink| = {}", swept.number(row, 1));
    }
}

#[test]
fn d1_noise_has_no_source() {
    let noise = GalleryBench::harnessed("D.1", "d1").noise("sink");
    assert_eq!(noise.len(), 3);
    for row in 0..noise.len() {
        assert_eq!(noise.number(row, 1), 0.0, "onoise");
    }
}

/// D.1's points are (0, 0), (1 us, 2 V), (3 us, 1 V); the host moves the time of the last one at 1.5 us, when `seg` is 1.
///
/// Segment 1 is y = 2 + (1 - 2) clamp((t - 1 us) / (t2 - 1 us), 0, 1). As written (t2 = 3 us) it holds 2 - 0.5 / 2 = 1.75 V at
/// 1.5 us.
///
/// - t2 = 2.5 us is still to come: y = 2 - (t - 1 us) / 1.5 us, so 2 - 0.75 / 1.5 = 1.5 V at 1.75 us and
///   2 - 1.25 / 1.5 = 1.1667 V at 2.25 us. The corner fires at 2.5 us (`seg` 2) and the source holds 1 V.
/// - t2 = 1.2 us is past: `at` does not fire and `seg` stays 1. (t - 1 us) / 0.2 us is above 1 after 1.5 us, so the clamp
///   gives y = 2 - 1 = 1 V.
#[test]
fn d1_host_set_re_arms_at_and_a_corner_moved_into_the_past_does_not_fire() {
    let cases: [(f64, i128, [(f64, f64); 3]); 2] = [
        (2.5e-6, 2, [(1.75e-6, 1.5), (2.25e-6, 2.0 - 1.25 / 1.5), (3e-6, 1.0)]),
        (1.2e-6, 1, [(1.75e-6, 1.0), (2.25e-6, 1.0), (3e-6, 1.0)]),
    ];
    for (moved, segment_at_end, samples) in cases {
        let overrides = RequestOverrides { stop: Some(4e-6), print_step: Some(0.25e-6), ..GalleryBench::request("transient", &["sink", "source.seg"]) };
        let mut session = GalleryBench::harnessed("D.1", "d1").open(overrides).unwrap_or_else(|failure| panic!("{failure}"));
        session.run_until(&[], Some(1.5e-6), &mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
        session.set("source.points[2].0", HostValue::Real(moved), At::Now).unwrap_or_else(|failure| panic!("{failure}"));
        let run = GalleryReading { table: session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}")) };
        assert_eq!(run.cell(run.len() - 1, 2), &TableCell::Integer(segment_at_end), "`seg` at the stop, the corner at {moved:e} s");
        for (time, level) in samples {
            GalleryReading::assert_voltage(run.number(run.row_at(time, TICK), 1), level, "`sink` after the write");
        }
    }
}

#[test]
fn d1_two_equal_first_times_fail_the_solve() {
    // segment 0 divides `now() - t0` by zero at time 0: NaN reaches the contribution (§17.1)
    let overrides = RequestOverrides { stop: Some(4e-6), ..GalleryBench::request("transient", &["sink"]) };
    let (code, message) = PiecewiseSource::root("[(0.0, 1.0), (0.0, 2.0), (3u, 1.0)]", "").failure_of(overrides);
    assert_eq!(code, "E0507", "{message}");
}

#[test]
fn d1_two_equal_later_times_skip_the_segment_and_step() {
    // both `at` of 1 us fire in one microstep and the later wins: `seg` goes from 0 to 2, and the source steps from 2 V to 1 V
    let run = PiecewiseSource::root("[(0.0, 0.0), (1u, 2.0), (1u, 1.0)]", "").transient(2e-6, Some(0.25e-6), &["sink", "source.seg"]);
    for row in 0..run.len() {
        assert_ne!(run.cell(row, 2), &TableCell::Integer(1), "the zero-length segment is never evaluated");
    }
    GalleryReading::assert_voltage(run.number(run.row_at(0.75e-6, TICK), 1), 1.5, "`sink` before the step");
    GalleryReading::assert_voltage(run.number(run.row_at(1.25e-6, TICK), 1), 1.0, "`sink` after the step");
}

/// D.2: the clock with a 1 us period and no jitter.
struct JitteredClock;

impl JitteredClock {
    /// The closure's harness.
    fn bench() -> GalleryBench {
        GalleryBench::harnessed("D.2", "d2")
    }
}

#[test]
fn d2_operating_point_keeps_the_clock_low_after_one_run_of_the_reaction() {
    // the reaction at (0, 0) commits `rng` for (0, 1) and `clk` for half a period later, which never comes due
    let point = JitteredClock::bench().operating_point(&["clk", "generator.rng"]);
    assert_eq!(point.value(0), &TableCell::Bool(false));
    assert_ne!(point.value(1), &TableCell::Integer(1), "`rng` left its seed at (0, 1)");
}

#[test]
fn d2_dc_sweep_runs_the_reaction_at_the_first_point_alone() {
    let swept = JitteredClock::bench().sweep("Gallery.generator.period", 1e-6, 3e-6, 1e-6, &["clk", "generator.rng"]);
    assert_eq!(swept.len(), 3);
    for row in 0..swept.len() {
        assert_eq!(swept.cell(row, 1), &TableCell::Bool(false), "`clk` at point {row}");
        assert_eq!(swept.cell(row, 2), swept.cell(0, 2), "`rng` at point {row}: the reaction did not run again");
    }
}

#[test]
fn d2_no_edge_of_the_clock_alone_is_a_time_point() {
    let run = JitteredClock::bench().transient(2e-6, None, &["clk"]);
    // the start and the stop alone
    assert_eq!(run.len(), 2, "{:?}", run.times());
    assert_eq!(run.row_at(2e-6, TICK), 1);
}

#[test]
fn d2_each_edge_draws_once_and_schedules_the_opposite_level() {
    let run = JitteredClock::bench().transient(2e-6, Some(0.25e-6), &["clk", "generator.rng"]);
    // edges at 0.5, 1 and 1.5 us: the level changes and `rng` moves once, then holds until the next edge
    for (before, after) in [(1, 2), (3, 4), (5, 6)] {
        assert_ne!(run.cell(before, 1), run.cell(after, 1), "the level changes at row {after}");
        assert_ne!(run.cell(before, 2), run.cell(after, 2), "a draw at row {after}");
        assert_eq!(run.cell(after, 2), run.cell(after + 1, 2), "no draw between edges, row {after}");
    }
}

/// The ticks and states below are section 22.2.17 applied to `seed` with `period` 1 us and `jitter` 50 ns. One step: two SplitMix64
/// draws a, b (the state grows by 0x9E3779B97F4A7C15 each), j = 50 ns sqrt(-2 ln(1 - a)) cos(2 pi b), and the next edge is
/// 500 ns + j after this one, to the nearest tick. Seed 1: j = -1.7134, -125.0034, +4.3861, -101.3567, +11.1899 ns, so the edges
/// are at 498.286634, 873.283259, 1377.669382, 1776.312640 and 2287.502569 ns.
#[test]
fn d2_a_jittered_clock_has_the_edges_its_seed_draws() {
    let listener = "digital for ClockGen { on clk.changed() { emit(\"edge\", clk: clk); } on rng.changed() { emit(\"state\", rng: rng); } }\n";
    let cases: [(u64, [i64; 5]); 2] = [
        (1, [498_286_634, 873_283_259, 1_377_669_382, 1_776_312_640, 2_287_502_569]),
        (2, [499_642_699, 1_006_151_138, 1_481_502_221, 1_975_987_232, 2_470_666_870]),
    ];
    for (seed, edges) in cases {
        let root = format!("module Gallery() {{\n    signal clk: Bit;\n    let generator = ClockGen(clk) {{ period: 1u, jitter: 50n, seed: {seed} }};\n}}\n");
        let program = format!("{listener}{}", GalleryBench::placed("D.2", &root).program());
        let run = WalkthroughRun::transient(&program, 2.6e-6, &["clk"]);
        let mut expected = vec![(0, 0, "clk=false".to_string())];
        expected.extend(edges.iter().enumerate().map(|(place, tick)| (*tick, 0, format!("clk={}", place % 2 == 0))));
        assert_eq!(run.records("generator", "edge")[..6], expected, "seed {seed}");
        // (0, 0): `rng` takes the seed, then, one microstep later, the state after one step
        let states = run.records("generator", "state");
        assert_eq!(states[0], (0, 0, format!("rng={seed}")));
        assert_eq!(states[1], (0, 1, format!("rng={}", seed + 0x3C6E_F372_FE94_F82A_u64)));
    }
}

#[test]
fn d2_small_signal_and_noise_see_nothing_of_the_clock() {
    // a module that reads `clk` contributes its operating value alone: no response and no source
    let root = "module Reader(x: Electrical, in clk: Bit) {}\nanalog for Reader { v(x) +> if clk { 0.0 } else { 1.0 } + ac_stim(0.0); }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal level: Electrical;\n    let generator = ClockGen(clk) { period: 1u };\n    let reader = Reader(level, clk);\n}\n";
    let bench = GalleryBench::placed("D.2", root);
    // the reader holds the value of the low clock, and nothing else of it
    GalleryReading::assert_voltage(bench.operating_point(&["level"]).voltage(0), 1.0, "`level`");
    let swept = bench.small_signal(&["level"]);
    let noise = bench.noise("level");
    for row in 0..swept.len() {
        assert_eq!(swept.number(row, 1), 0.0, "|level|");
        assert_eq!(noise.number(row, 1), 0.0, "onoise");
    }
}

#[test]
fn d3_operating_point_holds_the_phase_at_zero_and_the_clock_high() {
    // `ic = 0.0`, `lo = -0.5`, `start = 0.0`; `above` of `ph + 0.25` fires at (0, 0) since `0.25 > 0`
    let point = GalleryBench::harnessed("D.3", "d3").operating_point(&["clk", "vco.ph"]);
    assert_eq!(point.value(0), &TableCell::Bool(true));
    assert_eq!(point.voltage(1), 0.0);
}

#[test]
fn d3_the_control_input_draws_no_flow() {
    // 0.5 V behind 1 kohm: a flow out of `vctl` would drop a part of it
    let root = "module Behind(p: Electrical) {}\nanalog for Behind { i(p) +> (v(p) - 0.5) / 1000.0; }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal vctl: Electrical;\n    let behind = Behind(vctl);\n    let vco = Vco(vctl, clk);\n}\n";
    GalleryReading::assert_voltage(GalleryBench::placed("D.3", root).operating_point(&["vctl"]).voltage(0), 0.5, "`vctl`");
}

#[test]
fn d3_dc_is_the_operating_point_at_every_gain() {
    let swept = GalleryBench::harnessed("D.3", "d3").sweep("Gallery.vco.kvco", 0.0, 2e8, 1e8, &["clk", "vco.ph"]);
    assert_eq!(swept.len(), 3);
    for row in 0..swept.len() {
        assert_eq!(swept.cell(row, 1), &TableCell::Bool(true), "`clk` at point {row}");
        assert_eq!(swept.number(row, 2), 0.0, "`ph` at point {row}");
    }
}

#[test]
fn d3_edges_are_located_crossings_and_the_wrap_turns_no_edge() {
    let run = GalleryBench::harnessed("D.3", "d3").transient(1.6e-9, None, &["clk", "vco.ph"]);
    // f = f0 = 1 GHz, so ph = t / 1 ns until the wrap: falling edge at 0.25 ns, wrap at 0.5 ns, rising edge at 0.75 ns
    for (time, level) in [(0.25e-9, false), (0.75e-9, true), (1.25e-9, false)] {
        let row = run.row_at(time, TTOL);
        assert_eq!(run.cell(row, 1), &TableCell::Bool(level), "`clk` at {time:e} s");
    }
    let wrapped = run.row_at(0.5e-9, TTOL) + 1;
    assert_eq!(run.cell(wrapped, 1), &TableCell::Bool(false), "the wrap turns no edge");
    // the state is continuous: ph = -0.5 + (t - 0.5 ns) / 1 ns from the wrap to the next one
    for row in wrapped..run.row_at(1.4e-9, 0.1e-9) {
        let expected = -0.5 + (run.number(row, 0) - 0.5e-9) / 1e-9;
        GalleryReading::assert_voltage(run.number(row, 2), expected, "`ph` after the wrap");
    }
}

#[test]
fn d3_bound_step_caps_every_step_at_a_twentieth_of_the_period() {
    // without it the largest step to 10 ns would be a hundredth of the stop, 0.1 ns, twice 0.05 / f0
    let times = GalleryBench::harnessed("D.3", "d3").transient(1e-8, None, &["vco.ph"]).times();
    let largest = times.windows(2).map(|pair| pair[1] - pair[0]).fold(0.0, f64::max);
    assert!(largest <= 0.05 / 1e9 + TICK, "a step of {largest:e} s");
}

#[test]
fn d3_ac_makes_the_phase_the_integral_of_the_control() {
    // `idtmod` as §11.1 linearizes it: ph = kvco v(vctl) / jw, on the same call D.3 writes (`ph` itself is private)
    let root = "module Stimulus(p: Electrical) {}\nanalog for Stimulus { v(p) +> ac_stim(1.0); }\n\
                module Phase(vctl: Electrical, y: Electrical) { f0: f64 = 1G; kvco: f64 = 100M; let ph = idtmod(f0 + kvco * v(vctl), 0.0, 1.0, -0.5); }\n\
                analog for Phase { v(y) +> ph; }\n\
                module Gallery() {\n    signal vctl: Electrical;\n    signal y: Electrical;\n    let stimulus = Stimulus(vctl);\n    let phase = Phase(vctl, y);\n}\n";
    let swept = GalleryBench::placed("D.3", root).small_signal(&["y"]);
    for row in 0..swept.len() {
        let expected = 1e8 / (std::f64::consts::TAU * swept.number(row, 0));
        assert!(ToleranceContract::AC_MAGNITUDE.holds(expected, swept.number(row, 1)), "|ph| = {}, expected {expected}", swept.number(row, 1));
        let phase = swept.number(row, 2).to_radians();
        assert!(ToleranceContract::AC_PHASE.holds(-std::f64::consts::FRAC_PI_2, phase), "arg ph = {phase}");
    }
}

/// D.4: the converter fed a code that steps at 1 ns.
struct RampedConverter;

impl RampedConverter {
    /// The harness's stimulus with a second code, `second`, at 1.05 ns, halfway through the first edge.
    fn changed_at_half(second: u8) -> GalleryReading {
        let stimulus = "digital for Stimulus { on at(1n) { code <- 192; } }";
        let twice = format!("digital for Stimulus {{ on at(1n) {{ code <- 192; }} on at(1.05n) {{ code <- {second}; }} }}");
        GalleryBench::harnessed("D.4", "d4").replacing(stimulus, &twice).transient(1.3e-9, Some(25e-12), &["sink"])
    }
}

#[test]
fn d4_operating_point_is_the_level_of_the_code() {
    // vref code / 256 = 64 / 256 V, with no ramp
    let point = GalleryBench::harnessed("D.4", "d4").operating_point(&["sink"]);
    GalleryReading::assert_voltage(point.voltage(0), 0.25, "`sink`");
}

#[test]
fn d4_both_corners_of_an_edge_are_time_points_and_the_value_is_continuous() {
    let run = GalleryBench::harnessed("D.4", "d4").transient(1.5e-9, None, &["sink"]);
    // the release of the operating point is no jump: every row up to the near corner is the code's level
    let near = run.row_at(1e-9, TICK);
    for row in 0..=near {
        GalleryReading::assert_voltage(run.number(row, 1), 0.25, "`sink` before the edge and at its near corner");
    }
    let far = run.row_at(1.1e-9, TICK);
    for row in near + 1..=far {
        // the ramp from 0.25 to 0.75 V in 100 ps
        let expected = 0.25 + 0.5 * (run.number(row, 0) - 1e-9) / 100e-12;
        GalleryReading::assert_voltage(run.number(row, 1), expected, "`sink` on the edge");
    }
    GalleryReading::assert_voltage(run.number(run.len() - 1, 1), 0.75, "`sink` after the far corner");
}

#[test]
fn d4_a_change_in_mid_ramp_leaves_from_the_current_value() {
    // at 1.05 ns the output is 0.5 V; the new edge goes from there to 0 V in 100 ps
    let run = RampedConverter::changed_at_half(0);
    for (time, expected) in [(1.05e-9, 0.5), (1.1e-9, 0.25), (1.2e-9, 0.0)] {
        GalleryReading::assert_voltage(run.number(run.row_at(time, TICK), 1), expected, "`sink`");
    }
}

#[test]
fn d4_a_change_to_the_level_held_makes_no_ramp() {
    // code 128 is 0.5 V, what the output holds at 1.05 ns
    let run = RampedConverter::changed_at_half(128);
    for row in run.row_at(1.05e-9, TICK)..run.len() {
        GalleryReading::assert_voltage(run.number(row, 1), 0.5, "`sink`");
    }
}

#[test]
fn d4_a_falling_edge_takes_tf() {
    // the fence's `transition` with `tf` twice `tr`: the code goes to 0 at 1 ns and the output takes 200 ps from 0.25 V
    let bench = GalleryBench::harnessed("D.4", "d4")
        .replacing("0.0, tedge, tedge)", "0.0, tedge, 2.0 * tedge)")
        .replacing("on at(1n) { code <- 192; }", "on at(1n) { code <- 0; }");
    let run = bench.transient(1.3e-9, Some(50e-12), &["sink"]);
    for (time, level) in [(1.05e-9, 0.1875), (1.1e-9, 0.125), (1.15e-9, 0.0625), (1.2e-9, 0.0)] {
        GalleryReading::assert_voltage(run.number(run.row_at(time, TICK), 1), level, "`sink` on the falling edge");
    }
}

#[test]
fn d4_a_change_to_the_level_held_has_no_far_corner() {
    // the code goes to 192 and back to 64 in later microsteps of 1 ns, before the output has moved: the second change finds the
    // level held, 0.25 V, so nothing is at 1.1 ns
    let stimulus = "digital for Stimulus { on at(1n) { code <- 192; } }";
    let back = "digital for Stimulus { on at(1n) { code <- 192; go <- true; } on go.rise() { again <- true; } on again.rise() { code <- 64; } }";
    let run = GalleryBench::harnessed("D.4", "d4")
        .replacing("module Stimulus(out code: Bit<u8> = 64) {}", "module Stimulus(out code: Bit<u8> = 64) { signal go: Bit = false; signal again: Bit = false; }")
        .replacing(stimulus, back)
        .transient(1.3e-9, None, &["sink"]);
    assert!(run.skips(1.1e-9, TTOL), "a far corner: {:?}", run.times());
    for row in 0..run.len() {
        GalleryReading::assert_voltage(run.number(row, 1), 0.25, "`sink`");
    }
}

#[test]
fn d4_dc_sweep_follows_the_code_at_every_point() {
    // `x = vref code / 256` changes with `vref`; the output follows at once
    let swept = GalleryBench::harnessed("D.4", "d4").sweep("Gallery.dac.vref", 1.0, 3.0, 1.0, &["sink"]);
    assert_eq!(swept.len(), 3);
    for row in 0..swept.len() {
        GalleryReading::assert_voltage(swept.number(row, 1), swept.number(row, 0) * 64.0 / 256.0, "`sink`");
    }
}

#[test]
fn d4_ac_is_a_short_and_noise_is_nothing() {
    let stimulated = GalleryBench::harnessed("D.4", "d4").replacing("i(p, n) +> v(p, n) / 1000.0;", "i(p, n) +> v(p, n) / 1000.0 + ac_stim(1m);");
    let swept = stimulated.small_signal(&["sink"]);
    let noise = stimulated.noise("sink");
    for row in 0..swept.len() {
        assert!(swept.number(row, 1).abs() <= ToleranceContract::AC_MAGNITUDE.floor(), "|sink| = {}", swept.number(row, 1));
        assert_eq!(noise.number(row, 1), 0.0, "onoise");
    }
}

/// D.5: the modulator with its input on the reference and a 10 ns clock.
struct Modulator;

impl Modulator {
    /// The transient of the closure's harness to 30 ns, a row at every accepted step: the time, `q`, `x`.
    fn run() -> GalleryReading {
        GalleryBench::harnessed("D.5", "d5").transient(3e-8, None, &["q", "modulator.x"])
    }
}

#[test]
fn d5_transient_starts_held_and_releases_with_no_jump() {
    // `x = 0.0` is held at the operating point, `bit` is false and `fb = -vref`, so x ramps at vref / (r c) = 1e7 V/s
    let run = Modulator::run();
    assert_eq!((run.number(0, 2), run.cell(0, 1)), (0.0, &TableCell::Bool(false)));
    for row in 1..run.row_at(5e-9, TICK) {
        GalleryReading::assert_voltage(run.number(row, 2), 1e7 * run.number(row, 0), "`x` on the first ramp");
    }
}

#[test]
fn d5_the_input_is_probed_and_carries_no_flow() {
    // 0.5 V behind 1 kohm: it stays 0.5 V while the integrator runs
    let root = "module Oscillator(out clk: Bit = false) {}\ndigital for Oscillator { on clk.changed() { clk <- !clk after 5n; } }\n\
                module Behind(p: Electrical) {}\nanalog for Behind { i(p) +> (v(p) - 0.5) / 1000.0; }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal q: Bit;\n    signal vin: Electrical;\n    let oscillator = Oscillator(clk);\n    let behind = Behind(vin);\n    let modulator = DeltaSigma1(vin, clk, q);\n}\n";
    let run = GalleryBench::placed("D.5", root).transient(12e-9, Some(3e-9), &["vin"]);
    for row in 0..run.len() {
        GalleryReading::assert_voltage(run.number(row, 1), 0.5, "`vin`");
    }
}

#[test]
fn d5_the_rising_edge_is_a_time_point_and_its_change_is_read_after_it() {
    let run = Modulator::run();
    for (edge, level, sign) in [(5e-9, true, 1.0), (15e-9, false, -1.0)] {
        let row = run.row_at(edge, TICK);
        // the step to the edge solved on the old `bit`; the reaction read it and committed the new one
        GalleryReading::assert_voltage(run.number(row, 2), 0.05 * sign, "`x` at the edge");
        assert_eq!(run.cell(row, 1), &TableCell::Bool(level), "`q` at {edge:e} s");
        // `c v(x)` stays through the jump; the flow changes, so x turns back at the same rate
        let after = row + 1;
        let expected = 0.05 * sign - 1e7 * sign * (run.number(after, 0) - edge);
        GalleryReading::assert_voltage(run.number(after, 2), expected, "`x` after the edge");
    }
}

#[test]
fn d5_a_falling_edge_is_no_time_point() {
    assert!(Modulator::run().skips(10e-9, TTOL), "a row at the falling edge");
}

#[test]
fn d5_a_commit_of_the_bit_already_held_makes_no_jump_and_stays_a_time_point() {
    // v(vin) = 2 V is above vref: x ramps up at (2 + 1) V / (r c) = 3e7 V/s to 0.15 V at 5 ns, where `bit` becomes true, then
    // at (2 - 1) V / (r c) = 1e7 V/s. The edge of 15 ns commits true again: x = 0.25 V there and keeps its slope
    let root = "module Oscillator(out clk: Bit = false) {}\ndigital for Oscillator { on clk.changed() { clk <- !clk after 5n; } }\n\
                module Level(p: Electrical) {}\nanalog for Level { v(p) +> 2.0; }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal q: Bit;\n    signal vin: Electrical;\n    let oscillator = Oscillator(clk);\n    let level = Level(vin);\n    let modulator = DeltaSigma1(vin, clk, q);\n}\n";
    let run = GalleryBench::placed("D.5", root).transient(2e-8, None, &["q", "modulator.x"]);
    let edge = run.row_at(15e-9, TICK);
    assert_eq!(run.cell(edge, 1), &TableCell::Bool(true));
    for row in [edge, edge + 1] {
        let expected = 0.15 + 1e7 * (run.number(row, 0) - 5e-9);
        GalleryReading::assert_voltage(run.number(row, 2), expected, "`x` across the edge");
    }
}

#[test]
fn d5_ac_and_noise_at_a_transients_last_instant_are_singular() {
    // §16.4.2: their operating point there is an equilibrium solve with nothing held, as when run alone
    let overrides = RequestOverrides { stop: Some(8e-9), ..GalleryBench::request("transient", &["modulator.x"]) };
    let mut session = GalleryBench::harnessed("D.5", "d5").open(overrides).unwrap_or_else(|failure| panic!("{failure}"));
    session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
    let ac = RequestAnalysis::Ac { from: 1e6, to: 1e6, grid: RequestGrid::Points(1) };
    let noise = RequestAnalysis::Noise { output: "modulator.x".into(), input: None, from: 1e6, to: 1e6, grid: RequestGrid::Points(1) };
    for analysis in [ac, noise] {
        match session.analyze_here(analysis, &[], &mut Ignore) {
            Ok(table) => panic!("a singular solve, found {table:?}"),
            Err(failure) => {
                assert_eq!(failure.code().map(|code| code.as_str().to_string()), Some("E0503".to_string()), "{failure}");
                assert!(failure.to_string().contains("modulator.x"), "{failure}");
            }
        }
    }
}

#[test]
fn d5_dc_ac_and_noise_are_singular_and_name_x() {
    let bench = GalleryBench::harnessed("D.5", "d5");
    let dc = RequestOverrides { sweep: Some("Gallery.modulator.r".into()), from: Some(1e5), to: Some(2e5), step: Some(1e5), ..GalleryBench::request("dc", &["q"]) };
    let ac = GalleryBench::frequencies("ac", &["modulator.x"]);
    let noise = RequestOverrides { output: Some("modulator.x".into()), ..GalleryBench::frequencies("noise", &[]) };
    for overrides in [dc, ac, noise] {
        let (code, message) = bench.failure_of(overrides);
        assert_eq!(code, "E0503", "{message}");
        assert!(message.contains("modulator.x"), "{message}");
    }
}

/// D.6: the integrator with 0.4 V at its input and a 20 ns clock.
struct SwitchedIntegrator;

impl SwitchedIntegrator {
    /// The printed signals of a transient, after the time.
    const SIGNALS: [&str; 5] = ["vout", "integrator.phi1", "integrator.phi2", "integrator.x", "integrator.y"];

    /// The closure's harness.
    fn bench() -> GalleryBench {
        GalleryBench::harnessed("D.6", "d6")
    }

    /// The transient to 50 ns, a row at every accepted step.
    fn run() -> GalleryReading {
        SwitchedIntegrator::bench().transient(5e-8, None, &SwitchedIntegrator::SIGNALS)
    }
}

#[test]
fn d6_operating_point_has_every_switch_off() {
    // both phases low: `y`, `vg` reach `gnd` through off switches, `vout = 0`, and `x` halves v(vin)
    let signals = ["vout", "integrator.phi1", "integrator.phi2", "integrator.x", "integrator.y", "integrator.vg"];
    let point = SwitchedIntegrator::bench().operating_point(&signals);
    assert_eq!((point.value(1), point.value(2)), (&TableCell::Bool(false), &TableCell::Bool(false)));
    for (place, expected) in [(0, 0.0), (3, 0.2), (4, 0.0), (5, 0.0)] {
        GalleryReading::assert_voltage(point.voltage(place), expected, signals[place]);
    }
}

#[test]
fn d6_dc_is_the_circuit_with_every_switch_off() {
    let swept = SwitchedIntegrator::bench().sweep("Gallery.integrator.cs", 1e-12, 2e-12, 1e-12, &["vout", "integrator.x"]);
    assert_eq!(swept.len(), 2);
    for row in 0..swept.len() {
        GalleryReading::assert_voltage(swept.number(row, 1), 0.0, "`vout`");
        GalleryReading::assert_voltage(swept.number(row, 2), 0.2, "`x`");
    }
}

#[test]
fn d6_the_phases_follow_the_clock_and_never_overlap() {
    let run = SwitchedIntegrator::run();
    // phi2 rises `gap` after the start; phi1 `gap` after clk rises at 10 ns; phi2 `gap` after clk falls at 20 ns
    for (time, phases) in [(50e-12, (false, true)), (10e-9, (false, false)), (10.05e-9, (true, false)), (20e-9, (false, false)), (20.05e-9, (false, true))] {
        let row = run.row_at(time, TICK);
        assert_eq!((run.cell(row, 2), run.cell(row, 3)), (&TableCell::Bool(phases.0), &TableCell::Bool(phases.1)), "phases at {time:e} s");
    }
    for row in 0..run.len() {
        assert!(!(run.cell(row, 2) == &TableCell::Bool(true) && run.cell(row, 3) == &TableCell::Bool(true)), "both high at row {row}");
    }
}

#[test]
fn d6_each_period_samples_the_input_and_moves_its_charge_to_the_output() {
    let run = SwitchedIntegrator::run();
    // at the end of phi1 (clk falls) `x` follows the input and `y` is grounded
    let sampled = run.row_at(20e-9, TICK);
    GalleryReading::assert_voltage(run.number(sampled, 4), 0.4, "`x` at the end of the sampling phase");
    GalleryReading::assert_voltage(run.number(sampled, 5), 0.0, "`y` at the end of the sampling phase");
    // at the end of phi2 `x` is grounded
    let transferred = run.row_at(30e-9, TICK);
    GalleryReading::assert_voltage(run.number(transferred, 4), 0.0, "`x` at the end of the transfer phase");
    // vout[n] = vout[n - 1] + (cs / cf) vin = vout[n - 1] + 0.1 V, non-inverting; 0.05 V from the first transfer. The
    // switching forces no capacitor state, so each value is the same on both sides of its edge
    for (edge, expected) in [(10e-9, 0.05), (20e-9, 0.05), (30e-9, 0.15), (50e-9, 0.25)] {
        let row = run.row_at(edge, TICK);
        GalleryReading::assert_voltage(run.number(row, 1), expected, "`vout` at an edge");
        if row + 1 < run.len() {
            GalleryReading::assert_voltage(run.number(row + 1, 1), expected, "`vout` just after it");
        }
    }
}

#[test]
fn d6_the_sampling_capacitor_charges_through_the_two_switches() {
    // at 10.05 ns s1 and s3 close with `cs` empty: the loop is 2 ron cs = 0.2 ns, ron cs per switch, and `x` goes from 0.2 V
    // to 0.4 V as 0.4 - 0.2 exp(-t / 0.2 ns)
    let run = SwitchedIntegrator::run();
    let first = run.row_at(10.05e-9, TICK) + 1;
    let last = run.row_at(10.9e-9, 0.1e-9);
    assert!(last > first + 4, "the charge is followed at its own steps");
    for row in first..=last {
        let expected = 0.4 - 0.2 * (-(run.number(row, 0) - 10.05e-9) / 2e-10).exp();
        GalleryReading::assert_voltage(run.number(row, 4), expected, "`x`");
    }
}

#[test]
fn d6_a_clock_pulse_shorter_than_the_gap_never_raises_phi1() {
    let clock = "digital for Oscillator { on clk.changed() { clk <- !clk after 10n; } }";
    let pulse = "digital for Oscillator { on at(10n) { clk <- true; } on at(10.02n) { clk <- false; } }";
    let run = SwitchedIntegrator::bench().replacing(clock, pulse).transient(12e-9, None, &["integrator.phi1", "integrator.phi2"]);
    for row in 0..run.len() {
        assert_eq!(run.cell(row, 1), &TableCell::Bool(false), "`phi1` at row {row}");
    }
    assert_eq!(run.cell(run.len() - 1, 2), &TableCell::Bool(true), "`phi2` rises again `gap` after the fall");
}

#[test]
fn d6_ac_linearizes_with_both_phases_low() {
    // s1 and s2 are off (G = 1 / 1 Gohm each) and `y` sees two off switches through cs: x = G / (2 G + Yc), with
    // Yc the series of jwC and 2 G. A phase taken high would put `x` at 1 V
    let bench = SwitchedIntegrator::bench().replacing("analog for Level { v(p) +> 0.4; }", "analog for Level { v(p) +> 0.4 + ac_stim(1.0); }");
    let swept = bench.small_signal(&["integrator.x"]);
    for row in 0..swept.len() {
        let (conductance, susceptance) = (1e-9, std::f64::consts::TAU * swept.number(row, 0) * 1e-12);
        let pair = 2.0 * conductance;
        // Yc = pair jB / (pair + jB)
        let denominator = pair * pair + susceptance * susceptance;
        let (real, imaginary) = (pair * susceptance * susceptance / denominator, pair * pair * susceptance / denominator);
        let expected = conductance / (pair + real).hypot(imaginary);
        assert!(ToleranceContract::AC_MAGNITUDE.holds(expected, swept.number(row, 1)), "|x| = {}, expected {expected}", swept.number(row, 1));
    }
}

#[test]
fn d6_noise_has_no_source() {
    let noise = SwitchedIntegrator::bench().noise("vout");
    assert_eq!(noise.len(), 3);
    for row in 0..noise.len() {
        assert_eq!(noise.number(row, 1), 0.0, "onoise");
    }
}

#[test]
fn the_operating_points_and_sweeps_of_gallery_d() {
    d1_operating_point_is_the_first_point_and_no_at_has_fired();
    d1_dc_holds_the_value_of_time_zero_and_never_fires_at();
    d2_operating_point_keeps_the_clock_low_after_one_run_of_the_reaction();
    d2_dc_sweep_runs_the_reaction_at_the_first_point_alone();
    d3_operating_point_holds_the_phase_at_zero_and_the_clock_high();
    d3_dc_is_the_operating_point_at_every_gain();
    d4_operating_point_is_the_level_of_the_code();
    d4_dc_sweep_follows_the_code_at_every_point();
    d5_dc_ac_and_noise_are_singular_and_name_x();
    d6_operating_point_has_every_switch_off();
    d6_dc_is_the_circuit_with_every_switch_off();
}
