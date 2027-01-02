//! A Monte Carlo run: reproducible draws, the statistics of a divider against their closed form, the yield. Lane C.
//!
//! Every value pinned here is the feature's `reference/draws.py`'s (its `word`, `unit` and `deviate` under seed 7), over the
//! labels of the fixtures' own instance paths.

use std::path::Path;

use piperine_api::{BatchOptions, BatchSink, CheckVerdict, CompiledDesign, Distribution, DrawScope, Failure, HostValue, MonteCarlo, MonteCarloReport, PointResult, Project, RequestOverrides, RunSpec, Spread, TableCell, TargetMargin, Vary};
use piperine_parity::compile_cache::CompileCache;

/// The indices of the points a batch handed its sink.
#[derive(Default)]
struct Seen(Vec<u32>);

impl BatchSink for Seen {
    fn point(&mut self, index: u32, _values: &[(String, HostValue)], _result: &Result<PointResult, Failure>) {
        self.0.push(index);
    }
}

/// The streams of the records a batch handed its sink, in order.
#[derive(Default)]
struct Shown(Vec<String>);

impl BatchSink for Shown {
    fn point(&mut self, _index: u32, _values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let run = result.as_ref().unwrap_or_else(|f| panic!("{f}"));
        self.0.extend(run.records.iter().map(|record| record.stream.clone()));
    }
}

/// A fixture built once, on a transient to 2 us, past the instant it judges itself at.
struct Drawing {
    design: CompiledDesign,
    spec: RunSpec,
}

impl Drawing {
    /// The fixture `file` with the request's `params`.
    fn of(file: &Path, top: Option<&str>, params: &[(&str, f64)]) -> Drawing {
        let project = Project::file(file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(2e-6),
            top: top.map(str::to_string),
            params: params.iter().map(|(path, value)| (path.to_string(), piperine_api::HostValue::Real(*value))).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        Drawing { design, spec }
    }

    /// The fixture `name` of the tests.
    fn fixture(name: &str, params: &[(&str, f64)]) -> Drawing {
        Drawing::of(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name), None, params)
    }

    /// The divider of two 1 k resistors under 1 V.
    fn divider() -> Drawing {
        Drawing::fixture("batch_divider.msl", &[])
    }

    /// The run of `monte_carlo` on `jobs` threads, and the points its sink saw.
    fn run(&self, monte_carlo: &MonteCarlo, jobs: usize) -> (Result<MonteCarloReport, Failure>, Seen) {
        let options = BatchOptions { jobs: Some(jobs), cancel: None };
        let mut seen = Seen::default();
        let report = monte_carlo.run(&self.design, &self.spec, &options, &mut seen);
        (report, seen)
    }

    /// The report of `monte_carlo`, which runs.
    fn report(&self, monte_carlo: &MonteCarlo) -> MonteCarloReport {
        self.run(monte_carlo, 4).0.unwrap_or_else(|f| panic!("{f}"))
    }
}

/// The entries and runs the tests ask.
struct Ask;

impl Ask {
    /// `draws` draws of seed 7 over `vary`, with no constraint.
    fn run(draws: u32, vary: Vec<Vary>) -> MonteCarlo {
        MonteCarlo { draws, seed: 7, vary, constraints: Vec::new() }
    }

    /// An entry.
    fn entry(param: &str, distribution: Distribution) -> Vary {
        Vary { param: param.into(), distribution, per: DrawScope::Instance }
    }

    /// A normal entry of 1 %.
    fn percent(param: &str) -> Vary {
        Ask::entry(param, Distribution::Normal { spread: Spread::Relative(0.01) })
    }

    /// The bits of the value draw `draw` of `report` gave `param`.
    fn bits(report: &MonteCarloReport, draw: usize, param: &str) -> u64 {
        let values = &report.draws[draw].values;
        values.iter().find(|(path, _)| path == param).map_or_else(|| panic!("no `{param}` in {values:?}"), |(_, value)| value.to_bits())
    }
}

#[test]
fn smo05_ac6_an_unknown_param_module_or_a_duplicate_is_refused() {
    let divider = Drawing::divider();
    for unknown in ["r9.r", "Coil::l"] {
        let (report, seen) = divider.run(&Ask::run(2, vec![Ask::percent(unknown)]), 1);
        match report {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(unknown), "{message}"),
            other => panic!("{unknown}: E0801, found {other:?}"),
        }
        assert!(seen.0.is_empty(), "{unknown}");
    }
    let global = Vary { per: DrawScope::Global, ..Ask::percent("r1.r") };
    let refused = [
        (vec![Ask::percent("Resistor::r"), Ask::percent("r1.r")], "Divider.r1.r"),
        (vec![global], "r1.r"),
        (vec![Ask::entry("r1.r", Distribution::Normal { spread: Spread::Relative(-0.1) })], "r1.r"),
        (vec![Ask::entry("r1.r", Distribution::Uniform { lo: 2.0, hi: 1.0 })], "r1.r"),
        (Vec::new(), "vary"),
    ];
    for (vary, named) in refused {
        let (report, seen) = divider.run(&Ask::run(2, vary), 1);
        match report {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(named), "{named}: {message}"),
            other => panic!("{named}: P0010, found {other:?}"),
        }
        assert!(seen.0.is_empty(), "{named}");
    }
    let (report, _) = divider.run(&Ask::run(0, vec![Ask::percent("r1.r")]), 1);
    assert!(matches!(&report, Err(Failure::Host { code: "P0010", message }) if message.contains("draws")), "{report:?}");
}

#[test]
fn more_draws_than_the_limit_are_p0010() {
    // one more than the limit of 10 000 000: refused before a draw runs
    let (report, seen) = Drawing::divider().run(&Ask::run(10_000_001, vec![Ask::percent("r1.r")]), 1);
    match report {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`draws` 10000001"), "{message}"),
        other => panic!("P0010, found {other:?}"),
    }
    assert!(seen.0.is_empty());
}

#[test]
fn smo04_ac1_one_row_per_draw() {
    let report = Drawing::divider().report(&Ask::run(10, vec![Ask::percent("r1.r"), Ask::percent("r2.r")]));
    assert_eq!(report.draws.iter().map(|draw| draw.index).collect::<Vec<_>>(), (0..10).collect::<Vec<_>>());
    let table = report.table();
    assert_eq!(table.rows.len(), 10);
    assert!(table.rows.iter().enumerate().all(|(k, row)| row[0] == TableCell::Integer(k as i128)), "{:?}", table.rows);
}

#[test]
fn smo04_ac4_a_global_entry_gives_every_instance_the_same_deviate() {
    let global = Vary { per: DrawScope::Global, ..Ask::percent("Resistor::r") };
    let report = Drawing::divider().report(&Ask::run(16, vec![global]));
    // `reference/draws.py`, label `Resistor::r`, draw 0: 991.569796372757
    for param in ["Divider.r1.r", "Divider.r2.r"] {
        assert_eq!(Ask::bits(&report, 0, param), 0x408efc8ef16692f7, "{param}");
    }
    for draw in 0..16 {
        assert_eq!(Ask::bits(&report, draw, "Divider.r1.r"), Ask::bits(&report, draw, "Divider.r2.r"), "draw {draw}");
    }
}

#[test]
fn smo04_ac5_an_instance_entry_draws_once_per_instance() {
    let report = Drawing::divider().report(&Ask::run(16, vec![Ask::percent("Resistor::r")]));
    let paths: Vec<&str> = report.draws[0].values.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, ["Divider.r1.r", "Divider.r2.r"]);
    // `reference/draws.py`, draw 0: 1010.3443952659143 and 1009.1005797490086
    assert_eq!(Ask::bits(&report, 0, "Divider.r1.r"), 0x408f92c1524e1ffe);
    assert_eq!(Ask::bits(&report, 0, "Divider.r2.r"), 0x408f88cdfcc1650e);
}

#[test]
fn smo05_ac6_a_module_entry_reaches_the_instances_of_an_alias_and_of_a_generic() {
    let source = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 = 1e3 where r > 0.0; }\n\
                  analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
                  pub module Leg<K: Conservative>(a: K, b: K) { r: f64 = 1e3 where r > 0.0; }\n\
                  analog<K> for Leg<K> { flow(a, b) +> potential(a, b) / r; }\n\
                  pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
                  analog for Vsource { v(p, n) +> dc; }\n\
                  alias Kilo = Resistor { r: 2e3 };\n\
                  module Top() { signal vin: Electrical; signal mid: Electrical; let v1 = Vsource(vin, gnd); let r1 = Kilo(vin, mid); let g1 = Leg(mid, gnd); let g2 = Leg(mid, gnd); }\n\
                  digital for Top { on settle() { require(\"solved\", true); } }\n";
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, source).expect("write");
    let drawing = Drawing::of(&file, Some("Top"), &[]);
    let report = drawing.report(&Ask::run(1, vec![Ask::percent("Resistor::r"), Ask::percent("Leg::r")]));
    let paths: Vec<&str> = report.draws[0].values.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, ["Top.r1.r", "Top.g1.r", "Top.g2.r"]);
}

/// A report with every real as its bits, which two runs of one seed share.
#[derive(Debug, PartialEq)]
struct Bits {
    draws: Vec<DrawBits>,
    yield_share: Option<u64>,
}

/// One draw of [`Bits`].
#[derive(Debug, PartialEq)]
struct DrawBits {
    index: u32,
    values: Vec<(String, u64)>,
    targets: Vec<(String, u64)>,
    requires: Vec<(String, CheckVerdict)>,
    fatal: bool,
}

impl Bits {
    /// The bits of `report`, every draw of which ran.
    fn of(report: &MonteCarloReport) -> Bits {
        let bits = |values: &[(String, f64)]| values.iter().map(|(name, value)| (name.clone(), value.to_bits())).collect();
        let draws = report
            .draws
            .iter()
            .map(|draw| {
                let result = draw.result.as_ref().unwrap_or_else(|f| panic!("draw {}: {f}", draw.index));
                DrawBits { index: draw.index, values: bits(&draw.values), targets: result.targets.iter().map(|target| (target.label(), target.margin.to_bits())).collect(), requires: result.requires.clone(), fatal: result.fatal }
            })
            .collect();
        Bits { draws, yield_share: report.yield_share.map(f64::to_bits) }
    }
}

#[test]
fn smo06_ac8_one_thread_and_eight_give_the_same_report() {
    let divider = Drawing::divider();
    let asked = Ask::run(64, vec![Ask::percent("r1.r"), Ask::percent("r2.r")]);
    let [alone, first, second] = [1, 8, 8].map(|jobs| Bits::of(&divider.run(&asked, jobs).0.unwrap_or_else(|f| panic!("{f}"))));
    assert_eq!(alone, first);
    assert_eq!(first, second);
}

#[test]
fn smo06_ac9_adding_a_param_moves_no_other_draw() {
    let divider = Drawing::divider();
    let drawn = |vary: Vec<Vary>| {
        let report = divider.report(&Ask::run(16, vary));
        (0..16).map(|draw| Ask::bits(&report, draw, "Divider.r1.r")).collect::<Vec<_>>()
    };
    let alone = drawn(vec![Ask::percent("r1.r")]);
    assert_eq!(alone, drawn(vec![Ask::percent("r1.r"), Ask::percent("r2.r")]));
    assert_eq!(alone, drawn(vec![Ask::percent("r2.r"), Ask::percent("r1.r")]));
}

#[test]
fn smo07_ac11_a_failed_draw_is_reported_and_the_others_run() {
    let gain = Ask::entry("Stall.gain", Distribution::Uniform { lo: -1.5, hi: 2.5 });
    let report = Drawing::fixture("batch_stall.msl", &[]).report(&Ask::run(8, vec![gain]));
    assert_eq!(report.draws.len(), 8);
    // `reference/draws.py`, label `Stall.gain`: -0.63, 2.03, 2.42, -1.02, -1.38, -0.32, 0.068, -0.82
    assert_eq!(Ask::bits(&report, 0, "Stall.gain"), 0xbfe43754ebbe13ae);
    assert_eq!(Ask::bits(&report, 6, "Stall.gain"), 0x3fb18194dfa52750);
    for draw in &report.draws {
        match (draw.index, &draw.result) {
            (1 | 2 | 6, Err(Failure::Solver { .. })) | (0 | 3 | 4 | 5 | 7, Ok(_)) => {}
            (index, result) => panic!("draw {index}: {result:?}"),
        }
    }
    assert_eq!(report.yield_share, Some(5.0 / 8.0));
}

/// The divider with `r1.r` drawn so wide that two of the first eight draws are negative.
struct Wide;

impl Wide {
    /// `reference/draws.py`, `1000 + 2000 * deviate` of `Divider.r1.r`: draws 2 and 3 are -840.9 and -1652.5.
    fn report() -> MonteCarloReport {
        let wide = Ask::entry("r1.r", Distribution::Normal { spread: Spread::Absolute(2000.0) });
        Drawing::divider().report(&Ask::run(8, vec![wide]))
    }
}

#[test]
fn smo07_ac12_a_draw_failing_where_is_not_simulated() {
    let report = Wide::report();
    for draw in &report.draws {
        match (draw.index, &draw.result) {
            (2 | 3, Err(Failure::Host { code: "E0802", .. })) | (0 | 1 | 4 | 5 | 6 | 7, Ok(_)) => {}
            (index, result) => panic!("draw {index}: {result:?}"),
        }
    }
}

#[test]
fn smo07_edge_a_draw_outside_its_box_is_not_clipped() {
    let report = Wide::report();
    assert_eq!(Ask::bits(&report, 2, "Divider.r1.r"), 0xc08a473217d60220);
    assert_eq!(Ask::bits(&report, 3, "Divider.r1.r"), 0xc099d20316545c46);
    assert!(report.draws[2].result.is_err() && report.draws[3].result.is_err());
}

#[test]
fn smo08_ac14_a_row_gives_values_margins_and_verdicts() {
    let report = Drawing::divider().report(&Ask::run(16, vec![Ask::percent("r1.r"), Ask::percent("r2.r")]));
    let table = report.table();
    assert_eq!(table.columns, ["draw", "Divider.r1.r", "Divider.r2.r", "Divider.vout_margin", "vout_window"]);
    for draw in &report.draws {
        let result = draw.result.as_ref().unwrap_or_else(|f| panic!("{f}"));
        let [TargetMargin { instance, name, margin }] = result.targets.as_slice() else { panic!("one target, found {:?}", result.targets) };
        let [(require, verdict)] = result.requires.as_slice() else { panic!("one require, found {:?}", result.requires) };
        assert_eq!((instance.as_str(), name.as_str(), require.as_str()), ("Divider", "vout_margin", "vout_window"));
        assert_eq!(*verdict == CheckVerdict::Pass, *margin > 0.0, "draw {}: {margin}", draw.index);
        let row = &table.rows[draw.index as usize];
        assert_eq!(row[3], TableCell::Real(*margin));
        assert_eq!(row[4], TableCell::Bool(*verdict == CheckVerdict::Pass));
    }
}

#[test]
fn smo08_ac15_the_yield_is_the_share_of_passing_draws() {
    let divider = Drawing::divider();
    let vary = vec![Ask::percent("r1.r"), Ask::percent("r2.r")];
    let report = divider.report(&Ask::run(16, vary.clone()));
    // `reference/draws.py`'s deviates put 13 of the 16 dividers inside 5 mV of 0.5 V
    let passing = report.draws.iter().filter(|draw| draw.passed(&[])).count();
    assert_eq!((passing, report.yield_share), (13, Some(13.0 / 16.0)));
    assert!(!report.passed());
    let constrained = MonteCarlo { constraints: vec!["vout_margin".into()], ..Ask::run(16, vary.clone()) };
    let report = divider.report(&constrained);
    for draw in &report.draws {
        let margin = draw.result.as_ref().unwrap_or_else(|f| panic!("{f}")).targets[0].margin;
        assert_eq!(draw.passed(&constrained.constraints), margin >= 0.0, "draw {}: {margin}", draw.index);
    }
    assert_eq!(report.yield_share, Some(13.0 / 16.0));
    // a constraint alone fails a draw: `spare_margin` is -1 and the fixture has no `require`
    let spare = MonteCarlo { constraints: vec!["spare_margin".into()], ..Ask::run(4, vec![Ask::percent("SizeRc.r")]) };
    let report = Drawing::fixture("batch_size_rc.msl", &[]).report(&spare);
    assert_eq!(report.yield_share, Some(0.0));
    assert!(report.passed(), "a target only reports under `test`");
    let unwritten = MonteCarlo { constraints: vec!["nothing".into()], ..Ask::run(4, vary) };
    let (report, _) = divider.run(&unwritten, 1);
    assert!(matches!(&report, Err(Failure::Host { code: "E0801", message }) if message.contains("nothing")), "{report:?}");
}

#[test]
fn smo08_ac15_a_draw_that_calls_fatal_does_not_pass() {
    // every `require` passes and every margin is above 0: the `fatal` alone fails the draw
    let choice = Drawing::fixture("batch_choice.msl", &[]);
    let strained = |lo: f64, hi: f64| choice.report(&MonteCarlo { constraints: vec!["picked".into()], ..Ask::run(4, vec![Ask::entry("strain", Distribution::Uniform { lo, hi })]) });
    let broken = strained(2.0, 3.0);
    for draw in &broken.draws {
        let result = draw.result.as_ref().unwrap_or_else(|f| panic!("{f}"));
        assert!(result.fatal && result.requires.iter().all(|(_, verdict)| *verdict == CheckVerdict::Pass), "{result:?}");
        assert!(!draw.passed(&[]), "draw {}", draw.index);
    }
    assert!(broken.yield_share == Some(0.0) && !broken.passed());
    let held = strained(0.0, 0.5);
    assert!(held.yield_share == Some(1.0) && held.passed());
}

#[test]
fn a_draw_is_judged_on_the_streams_its_request_does_not_keep() {
    // §23.1 rule 5: the filter chooses what the sink is shown. With `sim` alone kept the target and the `require` are read, and
    // with `checks` alone the `fatal` is, which is shown whatever is kept
    let mut choice = Drawing::fixture("batch_choice.msl", &[]);
    for (kept, strain, share, shown) in [("sim", 0.0, 1.0, vec![]), ("sim", 2.0, 0.0, vec!["sim"]), ("checks", 0.0, 1.0, vec!["checks", "checks"]), ("checks", 2.0, 0.0, vec!["checks", "checks", "sim"])] {
        choice.spec.streams = vec![kept.to_string()];
        let monte_carlo = MonteCarlo { constraints: vec!["picked".into()], ..Ask::run(1, vec![Ask::entry("strain", Distribution::Uniform { lo: strain, hi: strain + 0.5 })]) };
        let mut sink = Shown::default();
        let report = monte_carlo.run(&choice.design, &choice.spec, &BatchOptions::default(), &mut sink).unwrap_or_else(|f| panic!("{f}"));
        let result = report.draws[0].result.as_ref().unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((result.targets.len(), result.requires.len(), result.fatal), (1, 1, strain > 1.0), "`{kept}` kept, strain {strain}: {result:?}");
        assert_eq!(report.yield_share, Some(share), "`{kept}` kept, strain {strain}");
        assert_eq!(sink.0, shown, "`{kept}` kept, strain {strain}");
    }
}

#[test]
fn a_constraint_two_instances_write_is_the_worst_of_them() {
    // `Pair.first` writes -1 and `Pair.second`, after it, a margin above 0: the one written last does not hide the other
    let pair = Drawing::of(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/batch_pair.msl"), Some("Pair"), &[]);
    let run = |constraint: &str| pair.report(&MonteCarlo { constraints: vec![constraint.into()], ..Ask::run(4, vec![Ask::percent("high")]) });
    for (constraint, share) in [("slack", 0.0), ("first.slack", 0.0), ("second.slack", 1.0), ("Pair.second.slack", 1.0)] {
        assert_eq!(run(constraint).yield_share, Some(share), "{constraint}");
    }
    assert_eq!(run("slack").table().columns, ["draw", "Pair.high", "Pair.first.slack", "Pair.second.slack"]);
}

#[test]
fn smo04_edge_a_draw_is_around_the_value_params_gives() {
    let report = Drawing::fixture("batch_divider.msl", &[("r1.r", 2e3)]).report(&Ask::run(1, vec![Ask::percent("r1.r"), Ask::percent("r2.r")]));
    // `reference/draws.py`: 2020.6887905318285 around 2000, and `r2` around its own 1000
    assert_eq!(Ask::bits(&report, 0, "Divider.r1.r"), 0x409f92c1524e1ffe);
    assert_eq!(Ask::bits(&report, 0, "Divider.r2.r"), 0x408f88cdfcc1650e);
}

#[test]
fn a_param_no_draw_can_set_is_refused_before_any_draw() {
    // `Ladder.last.r` is what `Ladder.r` gives it
    let ladder = Drawing::fixture("batch_ladder.msl", &[]);
    let (report, seen) = ladder.run(&Ask::run(4, vec![Ask::percent("last.r")]), 1);
    assert!(matches!(&report, Err(Failure::Host { code: "E0802", message }) if message.contains("Ladder.last.r")), "{report:?}");
    assert!(seen.0.is_empty(), "no draw ran");
}

#[test]
fn smo08_edge_every_draw_failing_where_gives_a_yield_of_zero() {
    let negative = Ask::entry("r1.r", Distribution::Uniform { lo: -2.0, hi: -1.0 });
    let report = Drawing::divider().report(&Ask::run(4, vec![negative]));
    assert_eq!(report.draws.len(), 4);
    assert!(report.draws.iter().all(|draw| matches!(draw.result, Err(Failure::Host { code: "E0802", .. }))), "{report:?}");
    assert_eq!(report.yield_share, Some(0.0));
    let table = report.table();
    assert_eq!(table.columns, ["draw", "Divider.r1.r"]);
    assert_eq!(table.rows.len(), 4);
}

#[test]
fn a_design_with_nothing_that_can_fail_runs_its_draws_and_has_no_yield() {
    let blind = Drawing::fixture("batch_blind.msl", &[]);
    let (report, seen) = blind.run(&Ask::run(4, vec![Ask::entry("x", Distribution::Uniform { lo: 0.0, hi: 1.0 })]), 1);
    let report = report.expect("the draws run");
    assert_eq!((report.draws.len(), seen.0.len(), report.yield_share, report.passed()), (4, 4, None, false));
    let why = report.nothing_judged().expect("why").to_string();
    assert!(why.contains("nothing was judged (no require, fatal or constraint in the design)"), "{why}");
}

#[test]
fn a_draw_that_reaches_no_check_passes_and_is_counted() {
    // `low` is reached where `x` is below 0.5 alone: a check may be written only for the draws it concerns
    let gated = Drawing::fixture("batch_gated.msl", &[]);
    let report = gated.report(&Ask::run(8, vec![Ask::entry("x", Distribution::Uniform { lo: 0.0, hi: 1.0 })]));
    for draw in &report.draws {
        assert_eq!((draw.passed(&[]), draw.reached_no_check()), (true, draw.values[0].1 >= 0.5), "draw {}: {:?}", draw.index, draw.values);
    }
    let quiet = report.draws.iter().filter(|draw| draw.values[0].1 >= 0.5).count();
    assert!(quiet > 0 && quiet < 8 && report.draws_with_no_check == quiet, "{report:?}");
    assert!(report.yield_share == Some(1.0) && report.passed(), "{report:?}");
}

#[test]
fn a_share_over_several_params_is_refused_only_when_every_one_is_zero() {
    let source = "pub module Part() { x: f64 = 1.0; }\n\
                  digital for Part { on at(1u) { require(\"ran\", true); } }\n\
                  module Top() { let p1 = Part() { x: 1.0 }; let p2 = Part() { x: 0.0 }; let p3 = Part() { x: -3.0 }; }\n\
                  module Zeros() { let p1 = Part() { x: 0.0 }; let p2 = Part() { x: 0.0 }; }\n\
                  module Derived() { r: f64 = 0.0; let p = Part() { x: r }; }\n";
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, source).expect("write");
    let share = Ask::run(4, vec![Ask::entry("Part::x", Distribution::Normal { spread: Spread::Relative(0.1) })]);
    let mixed = Drawing::of(&file, Some("Top"), &[]).report(&share);
    assert_eq!(mixed.not_varied, ["Top.p2.x"]);
    assert!(mixed.draws.iter().all(|draw| draw.values.iter().any(|(name, value)| name == "Top.p2.x" && *value == 0.0)), "{mixed:?}");
    match Drawing::of(&file, Some("Zeros"), &[]).run(&share, 1).0 {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`Zeros.p1.x`, which is 0"), "{message}"),
        other => panic!("P0010, found {other:?}"),
    }
    // a param its placement derives from another is no draw's to set, whatever it is worth
    let given = Ask::run(2, vec![Ask::entry("p.x", Distribution::Normal { spread: Spread::Relative(0.1) })]);
    let refused = Drawing::of(&file, Some("Derived"), &[]).run(&given, 1).0;
    assert!(matches!(&refused, Err(Failure::Host { code: "E0802", .. })), "{refused:?}");
}

#[test]
fn a_share_of_a_value_of_zero_is_refused_by_name() {
    let gated = Drawing::fixture("batch_gated.msl", &[("x", 0.0)]);
    let share = Spread::Relative(0.1);
    for distribution in [Distribution::Normal { spread: share }, Distribution::UniformAround { spread: share }] {
        let (report, seen) = gated.run(&Ask::run(2, vec![Ask::entry("x", distribution)]), 1);
        match report {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`Gated.x`, which is 0") && message.contains("`sigma`"), "{message}"),
            other => panic!("P0010, found {other:?}"),
        }
        assert!(seen.0.is_empty(), "{:?}", seen.0);
    }
}
