//! The engine of a batch: a point run, one build for each structure, the order of delivery, the window ahead and the cancel. Lane A.

use std::path::Path;

use piperine_api::{
    Batch, BatchOptions, BatchSink, CancelToken, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, Objective, Optimize, PointResult, Project, RecordField,
    RequestOverrides, RunSpec, Settings, Spread, Sweep, SweepAxis, Table, TableCell, Vary, Verdict,
};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::{CompileCache, FreshCache};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Kept;

/// A request on one of the fixtures, and its design.
struct EngineRun {
    /// The request.
    spec: RunSpec,
    /// The design it was built into.
    design: CompiledDesign,
    /// The directory of a design written for the test: a point of another structure reads its file again.
    _written: Option<tempfile::TempDir>,
}

impl EngineRun {
    /// `overrides` on the fixture `name`, built with `settings`.
    fn built(name: &str, overrides: &RequestOverrides, settings: &Settings) -> EngineRun {
        EngineRun::of_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name), overrides, settings)
    }

    /// `overrides` on the design of `file`, built with `settings`.
    fn of_file(file: &Path, overrides: &RequestOverrides, settings: &Settings) -> EngineRun {
        let project = Project::file(file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, overrides).unwrap_or_else(|f| panic!("{f}"));
        let design = CompiledDesign::build(&project, &spec, settings).unwrap_or_else(|f| panic!("{f}"));
        EngineRun { spec, design, _written: None }
    }

    /// [`EngineRun::built`] in the tests' one cache.
    fn shared(name: &str, overrides: &RequestOverrides) -> EngineRun {
        EngineRun::built(name, overrides, &CompileCache::shared().settings())
    }

    /// The sweep of `axes` with `jobs` points at once, each point to `sink`.
    fn sweep(&self, axes: Vec<SweepAxis>, jobs: usize, sink: &mut dyn BatchSink) -> Table {
        let options = BatchOptions { jobs: Some(jobs), ..BatchOptions::default() };
        Sweep { axes }.run(&self.design, &self.spec, &options, sink).unwrap_or_else(|f| panic!("{f}"))
    }

    /// A transient to 2 us that prints `out`.
    fn transient() -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), print: vec!["out".into()], ..RequestOverrides::default() }
    }

    /// A small-signal sweep from 1 kHz to 100 kHz that prints `out`.
    fn response() -> RequestOverrides {
        RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e5), per_decade: Some(2), print: vec!["out".into()], ..RequestOverrides::default() }
    }

    /// The operating point of `out`.
    fn rest() -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: vec!["out".into()], ..RequestOverrides::default() }
    }

    /// The axis of `values`, whole numbers.
    fn integers(param: &str, values: &[i128]) -> SweepAxis {
        SweepAxis::Values { param: param.into(), values: values.iter().copied().map(HostValue::Integer).collect() }
    }

    /// The axis of `values`, reals.
    fn reals(param: &str, values: &[f64]) -> SweepAxis {
        SweepAxis::Values { param: param.into(), values: values.iter().copied().map(HostValue::Real).collect() }
    }

    /// Every cell of `table`, a real by its bits.
    fn cells(table: &Table) -> Vec<Vec<String>> {
        let cell = |cell: &TableCell| match cell {
            TableCell::Real(value) => format!("{:016x}", value.to_bits()),
            other => format!("{other:?}"),
        };
        table.rows.iter().map(|row| row.iter().map(cell).collect()).collect()
    }

    /// The names of the designs in the cache directory `cache`, sorted: neither the libraries of the ABI and the runtime, nor the
    /// alias by which another key names a design, nor a lock file.
    fn entries(cache: &Path) -> Vec<String> {
        let names = std::fs::read_dir(cache.join("rust")).expect("the entries").map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned());
        let other = ["abi-", "runtime-", "alias-"];
        let mut designs: Vec<String> = names.filter(|name| !other.iter().any(|prefix| name.starts_with(prefix)) && !name.contains('.')).collect();
        designs.sort();
        designs
    }
}

/// Designs that place the firmware `mcu_live`, which prints how many of its kind are alive in the process.
struct FirmwareBatch;

impl FirmwareBatch {
    /// The interface of the generic MCU, its library linked at `{library}`, a part that is no firmware, and `Top`, which places
    /// a firmware for each of its `boards`; `Bare` places one directly.
    const SOURCE: &'static str = "\
struct McuIo {
    out drive: [Bit<u8>; 16] = [2; 16],
    out pull: [Bit<u8>; 16] = [0; 16],
    in level: [Bit<u8>; 16] = [0; 16],
    out adc_request: [Bit<u32>; 4] = [0; 4],
    in adc_reply: [Bit<u32>; 4] = [0; 4],
    in adc_code: [Bit<u32>; 4] = [0; 4],
    out dac_code: [Bit<u32>; 2] = [0; 2],
    in adc_bits: Bit<u8> = 12,
    in dac_bits: Bit<u8> = 8,
}
#[link(\"{library}\")]
extern \"cosim\" module Core(io: McuIo) { watchdog: f64 = 10.0; }
module Clock(out tick: Bit = false) {}
digital for Clock { on tick.changed() { tick <- !tick after 1m; } }
module Board() { signal io: McuIo; let core = Core(io); }
module Top() { boards: usize = 0; signal tick: Bit; let clock = Clock(tick); for k in 0..boards { let board = Board(); } }
module Bare() { signal io: McuIo; let core = Core(io); }
";

    /// A transient of 200 ms of the module `top`, in which each firmware prints 200 lines.
    fn built(top: &str) -> EngineRun {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let file = directory.path().join("firmware.msl");
        let library = McuFixtureLibrary::path(McuFixtureLibrary::LIVE);
        std::fs::write(&file, FirmwareBatch::SOURCE.replace("{library}", &library.display().to_string())).expect("the design is written");
        let overrides = RequestOverrides { top: Some(top.into()), analysis: Some("transient".into()), stop: Some(0.2), ..RequestOverrides::default() };
        let run = EngineRun::of_file(&file, &overrides, &CompileCache::shared().settings());
        EngineRun { _written: Some(directory), ..run }
    }

    /// The sweep of `axis` on `run`, no number of threads given.
    fn swept(run: &EngineRun, axis: SweepAxis) -> Watch {
        let mut watch = Watch::default();
        Sweep { axes: vec![axis] }.run(&run.design, &run.spec, &BatchOptions::default(), &mut watch).unwrap_or_else(|f| panic!("{f}"));
        watch
    }

    /// The lines the firmware of `point` printed.
    fn lines(point: &PointResult) -> Vec<String> {
        let texts = point.records.iter().flat_map(|record| record.fields.iter());
        texts.map(|(_, field)| if let RecordField::Text(text) = field { text.clone() } else { panic!("a text, found {field:?}") }).collect()
    }
}

/// A point as the sink saw it.
struct SeenPoint {
    /// Its number.
    index: u32,
    /// The value of each param it set.
    values: Vec<(String, HostValue)>,
    /// Its result, or the stage and the text of its failure.
    result: Result<PointResult, (&'static str, String)>,
}

/// A sink that keeps what it is handed, and may cancel a token at one of the points.
#[derive(Default)]
struct Watch {
    /// The points, in the order they came.
    seen: Vec<SeenPoint>,
    /// The number of the point that cancels the token, and the token.
    cancels: Option<(u32, CancelToken)>,
}

impl BatchSink for Watch {
    fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let result = result.as_ref().map(Clone::clone).map_err(|failure| (failure.stage(), failure.to_string()));
        self.seen.push(SeenPoint { index, values: values.to_vec(), result });
        if let Some((_, token)) = self.cancels.as_ref().filter(|(at, _)| *at == index) {
            token.cancel();
        }
    }
}

impl Watch {
    /// The numbers of the points, in the order they came.
    fn indices(&self) -> Vec<u32> {
        self.seen.iter().map(|point| point.index).collect()
    }

    /// The result of the point that came at `place`, which ran.
    fn ran(&self, place: usize) -> &PointResult {
        self.seen[place].result.as_ref().unwrap_or_else(|(stage, text)| panic!("point {place}: {stage}: {text}"))
    }
}

#[test]
fn smo02_ac9_a_failed_point_is_handed_over_and_the_batch_goes_on() {
    let run = EngineRun::shared("batch_stall.msl", &EngineRun::transient());
    let mut watch = Watch::default();
    let table = run.sweep(vec![EngineRun::reals("Stall.gain", &[-1.0, 1.0, -1.0])], 1, &mut watch);
    assert_eq!(watch.indices(), [0, 1, 2]);
    assert_eq!(watch.seen[1].values, [("Stall.gain".to_string(), HostValue::Real(1.0))]);
    match &watch.seen[1].result {
        Err((stage, _)) => assert_eq!(*stage, "solver"),
        Ok(_) => panic!("the node has no operating point at `gain = 1`"),
    }
    let rows = [watch.ran(0), watch.ran(2)].map(|point| EngineRun::cells(&point.table));
    assert!(!rows[0].is_empty());
    let given: Vec<Vec<String>> = EngineRun::cells(&table).into_iter().map(|row| row[1..].to_vec()).collect();
    assert_eq!(given, rows.concat(), "the rows of the points 0 and 2, and no other");
    assert!(table.rows.iter().all(|row| row[0] == TableCell::Real(-1.0)));
}

#[test]
fn smo03_ac10_a_value_axis_builds_nothing() {
    // a cache of its own, so that the entries counted are this test's
    let cache = FreshCache::seeded();
    let run = EngineRun::built("batch_family.msl", &EngineRun::response(), &cache.settings());
    let built = EngineRun::entries(cache.path());
    assert_eq!(built.len(), 1, "{built:?}");
    let mut watch = Watch::default();
    run.sweep(vec![EngineRun::reals("Rc.r1.r", &[1e3, 2e3, 4e3, 8e3])], 2, &mut watch);
    assert!((0..4).all(|place| !watch.ran(place).table.rows.is_empty()));
    assert_eq!(EngineRun::entries(cache.path()), built, "four values add nothing to the cache");
}

#[test]
fn smo01_a_point_keeps_its_run_outcome() {
    // two periods of 1 MHz fit in the 2 us
    let run = EngineRun::shared("batch_divider.msl", &RequestOverrides { fourier: Some(1e6), ..EngineRun::transient() });
    let mut watch = Watch::default();
    run.sweep(vec![EngineRun::reals("Divider.r1.r", &[1e3, 3e3])], 2, &mut watch);
    assert_eq!(watch.indices(), [0, 1]);
    for (place, point) in watch.seen.iter().enumerate() {
        let alone = run.spec.with_values(&run.design, &point.values).unwrap_or_else(|f| panic!("{f}"));
        let mut session = run.design.session(&alone).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        let given = watch.ran(place);
        assert_eq!(given.outcome.fourier.len(), 1, "one printed signal");
        // as text: a measure without a value is `NaN`, which equals nothing
        assert_eq!(format!("{:?}", given.outcome.fourier), format!("{:?}", session.outcome().fourier), "point {place}");
        assert!(given.outcome.statistics.is_some(), "a transient counts its steps");
        assert!(!kept.0.is_empty(), "the divider writes a target and a require");
        assert_eq!(given.records, kept.0, "point {place}");
        assert_eq!(given.verdict, Verdict::judge(&kept.0), "point {place}");
    }
    // 1 V over 1 kOhm and 1 kOhm is inside the window, over 3 kOhm and 1 kOhm it is not
    assert_eq!([0, 1].map(|place| watch.ran(place).verdict.passed()), [true, false]);
}

#[test]
fn smo03_ac11_each_distinct_structure_builds_once() {
    let cache = FreshCache::seeded();
    let run = EngineRun::built("batch_ladder.msl", &EngineRun::rest(), &cache.settings());
    assert_eq!(EngineRun::entries(cache.path()).len(), 1, "the base, of 2 sections");
    let mut watch = Watch::default();
    let axes = vec![EngineRun::integers("Ladder.sections", &[2, 3, 3, 4]), EngineRun::reals("Ladder.r", &[1e3, 2e3])];
    run.sweep(axes, 2, &mut watch);
    assert_eq!(watch.indices(), [0, 1, 2, 3, 4, 5, 6, 7]);
    for (place, sections) in [2.0, 2.0, 3.0, 3.0, 3.0, 3.0, 4.0, 4.0].into_iter().enumerate() {
        let table = &watch.ran(place).table;
        let volts = match table.rows[0].last() {
            Some(TableCell::Real(value)) => *value,
            other => panic!("a real, found {other:?}"),
        };
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("batch_ladder", "v(out)", Coordinate::OperatingPoint), 1.0 / (sections + 1.0), volts);
    }
    assert_eq!(EngineRun::entries(cache.path()).len(), 3, "one design for each of 2, 3 and 4 sections");
}

#[test]
fn smo03_edge_structural_points_give_the_same_table_with_one_job_and_four() {
    let tables = [1, 4].map(|jobs| {
        let cache = FreshCache::seeded();
        let run = EngineRun::built("batch_ladder.msl", &EngineRun::rest(), &cache.settings());
        let table = run.sweep(vec![EngineRun::integers("Ladder.sections", &[2, 3, 4])], jobs, &mut Watch::default());
        assert_eq!(EngineRun::entries(cache.path()).len(), 3, "jobs = {jobs}");
        (table.columns.clone(), EngineRun::cells(&table))
    });
    assert_eq!(tables[0].1.len(), 3);
    assert_eq!(tables[0], tables[1]);
}

#[test]
fn smo03_a_structure_its_where_refuses_skips_its_points_only() {
    // `sections: usize where sections >= 1`. The value 0 is refused by the `where`, so its point is skipped with `E0802` as a
    // point of any other param is, and its design is not a build that failed (the test held `Failure::Structure` here, over -1:
    // a `usize` holds no -1, which is now an error of the request, `a_value_no_point_can_take_is_refused_before_any_point_runs`)
    let run = EngineRun::shared("batch_ladder.msl", &EngineRun::rest());
    let mut watch = Watch::default();
    let table = run.sweep(vec![EngineRun::integers("Ladder.sections", &[2, 0, 3])], 2, &mut watch);
    assert_eq!(watch.indices(), [0, 1, 2]);
    assert!(!watch.ran(0).table.rows.is_empty() && !watch.ran(2).table.rows.is_empty());
    match &watch.seen[1].result {
        Err((stage, text)) => assert!(*stage == "host" && text.starts_with("E0802: the design refuses Ladder.sections = 0"), "{stage}: {text}"),
        Ok(_) => panic!("a ladder has at least one section"),
    }
    assert_eq!(table.rows.len(), 2);
}

/// A design whose structure one leaf of a composite param selects: 1 V, 1 S to `out`, and from `out` to ground one conductance `p.0` for each
/// of `p.1`: `out` rests at `1 / (1 + p.0 * p.1)`.
struct LeafStructure;

impl LeafStructure {
    const SOURCE: &'static str = "module Source(a: Electrical) { dc: f64 = 1.0; }\nanalog for Source { v(a, gnd) +> dc; }\n\
        module Conductance(a: Electrical, b: Electrical) { g: f64 = 1.0; }\nanalog for Conductance { i(a, b) +> v(a, b) * g; }\n\
        module Mid(a: Electrical, b: Electrical) { p: (f64, i8) = (1.0, 1); for k in 0..(p.1 as usize) { let branch = Conductance(a, b) { g: p.0 }; } }\n\
        module Top() { signal a: Electrical; signal r#out: Electrical; let source = Source(a); let series = Conductance(a, r#out); let m = Mid(r#out, gnd); }\n\ndigital for Top { on settle() { require(\"solved\", true); } }\n";

    /// The operating point of the design with the request's `params`, built.
    fn built(params: &[(&str, f64)]) -> EngineRun {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let file = directory.path().join("leaves.msl");
        std::fs::write(&file, LeafStructure::SOURCE).expect("the design is written");
        let params = params.iter().map(|(path, value)| (path.to_string(), piperine_api::HostValue::Real(*value))).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), params, ..EngineRun::rest() };
        let run = EngineRun::of_file(&file, &overrides, &CompileCache::shared().settings());
        EngineRun { _written: Some(directory), ..run }
    }

    /// Checks that `out` of `point` rests at `expected` volts.
    fn assert_rests(point: &PointResult, expected: f64) {
        let volts = match point.table.rows[0].last() {
            Some(TableCell::Real(value)) => *value,
            other => panic!("a real, found {other:?}"),
        };
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("leaf structure", "v(out)", Coordinate::OperatingPoint), expected, volts);
    }
}

#[test]
fn a_sweep_of_a_leaf_that_selects_the_structure_runs_each_structure() {
    let run = LeafStructure::built(&[]);
    let mut watch = Watch::default();
    run.sweep(vec![EngineRun::integers("Top.m.p.1", &[1, 3]), EngineRun::reals("Top.m.p.0", &[1.0, 4.0])], 2, &mut watch);
    for (place, (count, g)) in [(1.0, 1.0), (1.0, 4.0), (3.0, 1.0), (3.0, 4.0)].into_iter().enumerate() {
        LeafStructure::assert_rests(watch.ran(place), 1.0 / (1.0 + g * count));
    }
    // one leaf named twice, by two paths, is one param
    let twice = Sweep { axes: vec![EngineRun::reals("Top.m.p.0", &[1.0]), EngineRun::reals("m.p.0", &[2.0])] };
    match twice.run(&run.design, &run.spec, &BatchOptions::default(), &mut Watch::default()) {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("another axis names `Top.m.p.0`"), "{message}"),
        other => panic!("P0010, found {other:?}"),
    }
}

#[test]
fn a_monte_carlo_runs_on_the_structure_a_leaf_of_the_request_selects() {
    // three branches of 1 S below a series conductance `g`, which is drawn: `out` rests at `g / (g + 3)`
    let run = LeafStructure::built(&[("Top.m.p.1", 3.0)]);
    let drawn = |param: &str| Vary { param: param.into(), distribution: Distribution::Uniform { lo: 2.0, hi: 4.0 }, per: DrawScope::Instance };
    let asked = |param: &str| MonteCarlo { draws: 2, seed: 7, vary: vec![drawn(param)], constraints: Vec::new() };
    let mut watch = Watch::default();
    let report = asked("Top.series.g").run(&run.design, &run.spec, &BatchOptions::default(), &mut watch).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(report.draws.len(), 2);
    for (place, draw) in report.draws.iter().enumerate() {
        let g = draw.values[0].1;
        assert!((2.0..=4.0).contains(&g), "{g}");
        LeafStructure::assert_rests(watch.ran(place), g / (g + 3.0));
    }
    // an entry of `vary` names a whole param: a leaf is refused by name, before any draw
    match asked("Top.m.p.0").run(&run.design, &run.spec, &BatchOptions::default(), &mut Watch::default()) {
        Err(Failure::Host { code: "E0801", message }) => assert!(message.contains("Top.m.p.0"), "{message}"),
        other => panic!("E0801, found {other:?}"),
    }
}

#[test]
fn smo07_ac10_points_reach_the_sink_in_index_order() {
    let run = EngineRun::shared("batch_family.msl", &EngineRun::response());
    let resistances: Vec<f64> = (1..=24).map(|step| 1e3 * f64::from(step)).collect();
    let [alone, together] = [1, 8].map(|jobs| {
        let mut watch = Watch::default();
        let table = run.sweep(vec![EngineRun::reals("Rc.r1.r", &resistances)], jobs, &mut watch);
        assert_eq!(watch.indices(), (0..24).collect::<Vec<u32>>(), "jobs = {jobs}");
        EngineRun::cells(&table)
    });
    assert_eq!(together, alone, "eight threads give the rows of one");
}

#[test]
fn smo07_a_slow_first_point_holds_back_the_window() {
    // the first point solves 40 sections and the others 2: they are done first and wait. That none beyond the window is taken
    // while they do is held where the points are taken, `batch::runner::tests::smo07_no_point_is_taken_beyond_the_window`
    let run = EngineRun::shared("batch_ladder.msl", &EngineRun::transient());
    let mut watch = Watch::default();
    run.sweep(vec![EngineRun::integers("Ladder.sections", &[40, 2, 2, 2, 2, 2, 2, 2])], 2, &mut watch);
    assert_eq!(watch.indices(), [0, 1, 2, 3, 4, 5, 6, 7]);
    assert!((0..8).all(|place| !watch.ran(place).table.rows.is_empty()));
}

#[test]
fn smo19_ac9_a_cancelled_batch_delivers_its_finished_points_first() {
    let run = EngineRun::shared("batch_divider.msl", &EngineRun::transient());
    let sweep = Sweep { axes: vec![EngineRun::reals("Divider.r1.r", &[1e3, 2e3, 3e3, 4e3, 5e3, 6e3])] };
    let token = CancelToken::new();
    let options = BatchOptions { jobs: Some(1), cancel: Some(token.clone()) };
    let mut watch = Watch { cancels: Some((2, token)), ..Watch::default() };
    let stopped = sweep.run(&run.design, &run.spec, &options, &mut watch);
    assert!(matches!(stopped, Err(Failure::Cancelled)), "{stopped:?}");
    assert_eq!(watch.indices(), [0, 1, 2]);

    // on several threads the points that were running may finish: they are delivered in order, and none is a failure
    let token = CancelToken::new();
    let options = BatchOptions { jobs: Some(3), cancel: Some(token.clone()) };
    let mut watch = Watch { cancels: Some((0, token)), ..Watch::default() };
    let stopped = sweep.run(&run.design, &run.spec, &options, &mut watch);
    assert!(matches!(stopped, Err(Failure::Cancelled)), "{stopped:?}");
    assert_eq!(watch.indices()[0], 0);
    assert!(watch.indices().is_sorted(), "{:?}", watch.indices());
    assert!(watch.seen.iter().all(|point| point.result.is_ok()));
}

#[test]
fn a_cancelled_search_and_a_cancelled_swept_monte_carlo_end_as_cancelled() {
    let sizing = EngineRun::shared("batch_size_rc.msl", &EngineRun::transient());
    let optimize = Optimize {
        vary: vec!["r".into(), "c".into()],
        objectives: vec!["bw_margin".into()],
        constraints: vec!["area_margin".into()],
        combine: Combine::default(),
        method: Method::default(),
        objective: Objective::default(),
        max_iterations: 0,
    };
    let divider = EngineRun::shared("batch_divider.msl", &EngineRun::transient());
    let vary = Vary { param: "r2.r".into(), distribution: Distribution::Normal { spread: Spread::Relative(0.01) }, per: DrawScope::Instance };
    let swept = Batch::SweptMonteCarlo {
        sweep: Sweep { axes: vec![EngineRun::reals("Divider.r1.r", &[1e3, 2e3])] },
        monte_carlo: MonteCarlo { draws: 4, seed: 7, vary: vec![vary], constraints: Vec::new() },
    };
    for (run, batch) in [(sizing, Batch::Optimize(optimize)), (divider, swept)] {
        let token = CancelToken::new();
        let options = BatchOptions { jobs: Some(1), cancel: Some(token.clone()) };
        let mut watch = Watch { cancels: Some((1, token)), ..Watch::default() };
        let stopped = batch.run(&run.design, &run.spec, &options, &mut watch);
        assert!(matches!(stopped, Err(Failure::Cancelled)), "{:?}", stopped.map(|_| "a report"));
        assert_eq!(watch.indices(), [0, 1]);
        assert!(watch.seen.iter().all(|point| point.result.is_ok()));
    }
}

/// The guard of the two tests that count the firmwares alive in this process: one of them at a time.
static FIRMWARE_ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn a_firmware_batch_runs_on_one_thread_unless_told() {
    let _alone = FIRMWARE_ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let run = FirmwareBatch::built("Bare");
    assert!(run.design.shares_state_between_sessions());
    assert_eq!(BatchOptions::default().points_at_once(&run.design, &run.spec), 1);
    assert_eq!(BatchOptions { jobs: Some(3), ..BatchOptions::default() }.points_at_once(&run.design, &run.spec), 3, "a number given is taken");
    // the descriptor marks `watchdog` STRUCTURAL: each point's value is the one its core is created with, so 0 is refused there
    let watch = FirmwareBatch::swept(&run, EngineRun::reals("Bare.core.watchdog", &[5.0, 0.0, 6.0]));
    assert_eq!(watch.indices(), [0, 1, 2]);
    for place in [0, 2] {
        let lines = FirmwareBatch::lines(watch.ran(place));
        assert!(lines.len() > 100 && lines.iter().all(|line| line == "live=1"), "point {place}: {lines:?}");
    }
    match &watch.seen[1].result {
        Err((_, text)) => assert!(text.contains("watchdog") && !text.contains("structural param"), "{text}"),
        Ok(_) => panic!("a watchdog of 0 s lets no firmware run"),
    }
}

#[test]
fn a_point_whose_structure_places_a_firmware_runs_alone() {
    // the base places no firmware, so its points may run side by side; the ones of `boards = 1` may not, whatever is beside them
    let _alone = FIRMWARE_ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let run = FirmwareBatch::built("Top");
    assert!(!run.design.shares_state_between_sessions());
    let boards = [0, 1, 1, 0, 1];
    let watch = FirmwareBatch::swept(&run, EngineRun::integers("Top.boards", &boards));
    assert_eq!(watch.indices(), [0, 1, 2, 3, 4]);
    for (place, boards) in boards.into_iter().enumerate() {
        let lines = FirmwareBatch::lines(watch.ran(place));
        assert_eq!(lines.is_empty(), boards == 0, "point {place}: {lines:?}");
        assert!(lines.iter().all(|line| line == "live=1"), "point {place}: {lines:?}");
    }
}
