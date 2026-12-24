//! The batch keys of a run table and the batch flags: what each asks, and the span of each fault.

use std::path::Path;

use piperine_api::{
    Batch, BatchOptions, BatchReport, BatchSink, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method,
    MonteCarlo, Objective, Optimize, PointResult, Project, RequestOverrides, RunSpec, Spread, Sweep, SweepAxis, Vary,
};
use piperine_parity::compile_cache::CompileCache;

/// The manifests these tests write.
struct BatchManifest;

impl BatchManifest {
    /// The package table every manifest starts with.
    const PACKAGE: &'static str = "[package]\nname = \"rc\"\nversion = \"0.1.0\"\n\n";

    /// The three run tables of the design's "Request keys".
    const DESIGN_RUNS: &'static str = r#"
[run.family]
analysis = "ac"
from = 1e3
to = 1e7
per_decade = 10
sweeps = [{ param = "r1.r", values = [1e3, 2e3, 4e3] }, { param = "c1.c", from = 1e-9, to = 1e-7, points = 3, scale = "log" }]

[run.yield]
analysis = "transient"
stop = 2e-6
mc = { draws = 1000, seed = 7, constraints = ["vout_margin"] }
vary = [{ param = "Resistor::r", dist = "normal", rel = 0.01, per = "instance" }]
jobs = 4

[run.size_rc]
analysis = "transient"
stop = 2e-6
optimize = { vary = ["r", "c"], objectives = ["bw_margin"], constraints = ["area_margin"], combine = "worst", method = "nelder-mead", max_iterations = 400 }
"#;

    /// The message and the spanned text of the one `P0010` that the run `analysis = "op"` with `keys` gives.
    fn refused(keys: &str) -> (String, String) {
        let text = format!("{}[run.a]\nanalysis = \"op\"\n{keys}\n", BatchManifest::PACKAGE);
        // a fault of the table is the manifest's; `mc` without `vary` is judged when the flags, none here, are merged
        let mut faults = match RunSpec::read(&text, Path::new("Piperine.toml")) {
            Ok(specs) => vec![specs[0].merged(&RequestOverrides::default()).expect_err(keys)],
            Err(faults) => faults,
        };
        assert_eq!(faults.len(), 1, "{keys}: {faults:?}");
        match faults.remove(0) {
            Failure::Request { diagnostic, text, .. } => {
                assert_eq!(diagnostic.code, "P0010", "{keys}");
                let (span, _) = &diagnostic.primary;
                (diagnostic.message.to_string(), text[span.start..span.end].to_string())
            }
            other => panic!("{keys}: a located P0010, found {other:?}"),
        }
    }
}

#[test]
fn smo01_the_keys_of_the_design_are_read() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    std::fs::create_dir(directory.path().join("src")).expect("src");
    std::fs::write(directory.path().join("src/lib.msl"), "").expect("the crate root");
    let manifest = format!("{}{}", BatchManifest::PACKAGE, BatchManifest::DESIGN_RUNS);
    std::fs::write(directory.path().join("Piperine.toml"), manifest).expect("the manifest");
    let project = Project::at(directory.path()).unwrap_or_else(|f| panic!("{f}"));
    let request =
        |name: &str| project.request(Some(name), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{name}: {f}"));

    let family = request("family");
    let axes = vec![
        SweepAxis::Values {
            param: "r1.r".into(),
            values: vec![HostValue::Real(1e3), HostValue::Real(2e3), HostValue::Real(4e3)],
        },
        SweepAxis::Log { param: "c1.c".into(), from: 1e-9, to: 1e-7, points: 3 },
    ];
    assert_eq!(family.sweep, Some(Sweep { axes }));
    assert_eq!((family.monte_carlo, family.optimize, family.jobs), (None, None, None));

    let drawn = request("yield");
    let vary = Vary {
        param: "Resistor::r".into(),
        distribution: Distribution::Normal { spread: Spread::Relative(0.01) },
        per: DrawScope::Instance,
    };
    let monte_carlo = MonteCarlo { draws: 1000, seed: 7, vary: vec![vary], constraints: vec!["vout_margin".into()] };
    assert_eq!(drawn.monte_carlo, Some(monte_carlo));
    assert_eq!((drawn.sweep, drawn.optimize, drawn.jobs), (None, None, Some(4)));

    let sized = request("size_rc");
    let optimize = Optimize {
        vary: vec!["r".into(), "c".into()],
        objectives: vec!["bw_margin".into()],
        constraints: vec!["area_margin".into()],
        combine: Combine::WorstMargin,
        method: Method::NelderMead,
        objective: Objective::Targets,
        max_iterations: 400,
    };
    assert_eq!(sized.optimize, Some(optimize));
}

#[test]
fn smo05_ac7_bad_draws_spread_or_bounds_are_p0010() {
    const VARY: &str = "vary = [{ param = \"r1.r\", dist = \"normal\", rel = 0.01 }]";
    const DRAWS: &str = "mc = { draws = 4 }";
    let bad_vary = |entry: &str| format!("{DRAWS}\nvary = [{{ param = \"r1.r\", {entry} }}]");
    let cases = [
        (format!("mc = {{ draws = 0 }}\n{VARY}"), "draws = 0", "`draws`"),
        (format!("mc = {{ draws = 1.5 }}\n{VARY}"), "draws = 1.5", "`draws`"),
        (format!("mc = {{ draws = 4, draw = 1 }}\n{VARY}"), "draw = 1", "unknown key `draw`"),
        (bad_vary("dist = \"normal\", rel = -0.1"), "rel = -0.1", "`rel`"),
        (bad_vary("dist = \"uniform\", lo = 2, hi = 1"), "hi = 1", "`lo`"),
        (bad_vary("dist = \"gamma\", rel = 0.1"), "dist = \"gamma\"", "\"normal\" or \"uniform\""),
        (DRAWS.to_string(), DRAWS, "`vary`"),
        (VARY.to_string(), VARY, "`mc`"),
        ("jobs = 0".to_string(), "jobs = 0", "`jobs`"),
        ("jobs = 1.5".to_string(), "jobs = 1.5", "`jobs`"),
    ];
    for (keys, spanned, named) in cases {
        let (message, at) = BatchManifest::refused(&keys);
        assert_eq!(at, spanned, "{keys}: {message}");
        assert!(message.contains(named), "{keys}: {message} has {named}");
    }
}

/// The requests of flags alone these tests make.
struct BatchFlags;

impl BatchFlags {
    /// The request of an `op` run with `flags`.
    fn request(flags: RequestOverrides) -> Result<RunSpec, Failure> {
        RunSpec::from_flags("a", &RequestOverrides { analysis: Some("op".into()), ..flags })
    }

    /// The axis `--sweeps text` gives.
    fn axis(text: &str) -> SweepAxis {
        let spec = BatchFlags::request(RequestOverrides { sweeps: vec![text.into()], ..RequestOverrides::default() })
            .unwrap_or_else(|f| panic!("{text}: {f}"));
        spec.sweep.and_then(|sweep| sweep.axes.into_iter().next()).unwrap_or_else(|| panic!("{text}: no axis"))
    }

    /// The Monte Carlo run of `--mc mc --vary vary`.
    fn monte_carlo(mc: &str, vary: &str) -> Result<MonteCarlo, Failure> {
        let flags = RequestOverrides { mc: Some(mc.into()), vary: vec![vary.into()], ..RequestOverrides::default() };
        BatchFlags::request(flags).map(|spec| spec.monte_carlo.unwrap_or_else(|| panic!("{mc} {vary}: no Monte Carlo run")))
    }
}

#[test]
fn smo02_the_flag_texts_are_read() {
    let linear = SweepAxis::Linear { param: "r1.r".into(), from: 1000.0, to: 3000.0, step: 1000.0 };
    assert_eq!(BatchFlags::axis("r1.r=1e3:3e3:1e3"), linear);
    let listed = |param: &str, values: Vec<HostValue>| SweepAxis::Values { param: param.into(), values };
    assert_eq!(BatchFlags::axis("r1.r=1e3,4e3"), listed("r1.r", vec![HostValue::Real(1000.0), HostValue::Real(4000.0)]));
    assert_eq!(
        BatchFlags::axis("corner=Fast,Slow"),
        listed("corner", vec![HostValue::Text("Fast".into()), HostValue::Text("Slow".into())])
    );
    assert_eq!(BatchFlags::axis("on=true,false"), listed("on", vec![HostValue::Bool(true), HostValue::Bool(false)]));

    let global =
        BatchFlags::monte_carlo("draws=64,seed=7", "Resistor::r=normal,rel=0.01,per=global").unwrap_or_else(|f| panic!("{f}"));
    assert_eq!((global.draws, global.seed, global.constraints.len()), (64, 7, 0));
    let normal = Distribution::Normal { spread: Spread::Relative(0.01) };
    assert_eq!(global.vary, [Vary { param: "Resistor::r".into(), distribution: normal, per: DrawScope::Global }]);
    let uniform = BatchFlags::monte_carlo("draws=1", "r1.r=uniform,lo=900,hi=1100").unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(uniform.vary[0].distribution, Distribution::Uniform { lo: 900.0, hi: 1100.0 });
    assert_eq!(uniform.seed, 0);

    let faults = [
        (
            BatchFlags::request(RequestOverrides { sweeps: vec!["r1.r=1e3:".into()], ..RequestOverrides::default() }).map(drop),
            "`--sweeps`",
        ),
        (BatchFlags::monte_carlo("draws=x", "r1.r=normal,rel=0.1").map(drop), "`--mc`"),
        (BatchFlags::monte_carlo("draws=1", "r1.r=rel=0.1").map(drop), "`--vary`"),
        (BatchFlags::request(RequestOverrides { jobs: Some(0), ..RequestOverrides::default() }).map(drop), "`--jobs`"),
    ];
    for (fault, flag) in faults {
        match fault {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(flag), "{message} names {flag}"),
            other => panic!("{flag}: P0010, found {other:?}"),
        }
    }
}

/// The one run `[run.a]` of a transient with `keys`, with `flags` merged over it.
struct Completed;

impl Completed {
    fn request(keys: &str, flags: RequestOverrides) -> Result<RunSpec, Failure> {
        let text = format!("{}[run.a]\nanalysis = \"transient\"\nstop = 1e-3\n{keys}\n", BatchManifest::PACKAGE);
        let specs = RunSpec::read(&text, Path::new("Piperine.toml")).unwrap_or_else(|f| panic!("{keys}: {f:?}"));
        specs[0].merged(&flags)
    }
}

#[test]
fn smo05_the_mc_flag_keeps_the_entries_it_does_not_name() {
    const KEYS: &str =
        "mc = { draws = 8, seed = 3, constraints = [\"m\"] }\nvary = [{ param = \"r\", dist = \"normal\", rel = 0.1 }]";
    let drawn = |mc: &str| {
        let flags = RequestOverrides { mc: Some(mc.into()), ..RequestOverrides::default() };
        let run = Completed::request(KEYS, flags).unwrap_or_else(|f| panic!("{mc}: {f}")).monte_carlo.expect("a Monte Carlo run");
        (run.draws, run.seed, run.constraints)
    };
    assert_eq!(drawn("draws=2"), (2, 3, vec!["m".to_string()]));
    assert_eq!(drawn("seed=9"), (8, 9, vec!["m".to_string()]));
}

#[test]
fn smo05_vary_from_a_flag_completes_the_mc_of_a_table() {
    let flags = RequestOverrides { vary: vec!["r=normal,rel=0.1".into()], ..RequestOverrides::default() };
    let spec = Completed::request("mc = { draws = 8 }", flags).unwrap_or_else(|f| panic!("{f}"));
    let run = spec.monte_carlo.expect("a Monte Carlo run");
    assert_eq!((run.draws, run.vary.len()), (8, 1));
    let alone = Completed::request("mc = { draws = 8 }", RequestOverrides::default());
    assert!(matches!(&alone, Err(Failure::Request { diagnostic, .. }) if diagnostic.message.contains("`vary`")), "{alone:?}");
}

#[test]
fn smo04_a_swept_monte_carlo_goes_on_past_a_point_that_fails() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/batch_divider.msl");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let flags = RequestOverrides {
        analysis: Some("transient".into()),
        stop: Some(2e-6),
        // `r2.r` has `where r > 0.0`
        sweeps: vec!["r2.r=-1,2e3".into()],
        mc: Some("draws=3,seed=7".into()),
        vary: vec!["r1.r=normal,rel=0.01".into()],
        ..RequestOverrides::default()
    };
    let spec = project.request(None, &flags).unwrap_or_else(|f| panic!("{f}"));
    let batch = Batch::of(&spec).unwrap_or_else(|f| panic!("{f}")).expect("a batch");
    let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let mut seen = Numbered::default();
    let report = batch.run(&design, &spec, &BatchOptions::default(), &mut seen).unwrap_or_else(|f| panic!("{f}"));
    let BatchReport::SweptMonteCarlo(reports) = report else { panic!("a swept report, found {report:?}") };

    assert_eq!(reports.len(), 2);
    assert!(matches!(&reports[0].report, Err(Failure::Host { code: "E0802", .. })), "{:?}", reports[0].report);
    assert!(!reports[0].passed());
    assert_eq!(reports[1].report.as_ref().unwrap_or_else(|f| panic!("{f}")).draws.len(), 3);
    assert_eq!(seen.points.iter().map(|(index, _)| *index).collect::<Vec<_>>(), [3, 4, 5]);
}

#[test]
fn smo04_a_swept_monte_carlo_runs_at_the_structure_the_design_has() {
    // `sections` is 2 in the source, so the first point names the value the design was built with and the second another
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/batch_ladder.msl");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let flags = RequestOverrides {
        analysis: Some("op".into()),
        print: vec!["out".into()],
        sweeps: vec!["sections=2,3".into()],
        mc: Some("draws=3,seed=7".into()),
        vary: vec!["r=normal,rel=0.01".into()],
        ..RequestOverrides::default()
    };
    let spec = project.request(None, &flags).unwrap_or_else(|f| panic!("{f}"));
    let batch = Batch::of(&spec).unwrap_or_else(|f| panic!("{f}")).expect("a batch");
    let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let mut seen = Numbered::default();
    let report = batch.run(&design, &spec, &BatchOptions::default(), &mut seen).unwrap_or_else(|f| panic!("{f}"));
    let BatchReport::SweptMonteCarlo(reports) = report else { panic!("a swept report, found {report:?}") };
    assert_eq!(reports.len(), 2);
    for swept in &reports {
        let report = swept.report.as_ref().unwrap_or_else(|f| panic!("{:?}: {f}", swept.values));
        assert!(report.draws.len() == 3 && report.draws.iter().all(|draw| draw.result.is_ok()), "{report:?}");
    }
    assert_eq!(seen.points.iter().map(|(index, _)| *index).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
}

/// A batch sink that keeps each point's number and values.
#[derive(Default)]
struct Numbered {
    points: Vec<(u32, Vec<(String, HostValue)>)>,
}

impl BatchSink for Numbered {
    fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        assert!(result.is_ok(), "point {index}: {result:?}");
        self.points.push((index, values.to_vec()));
    }
}

#[test]
fn smo04_edge_a_swept_monte_carlo_uses_the_same_deviates_at_every_point() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/batch_divider.msl");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let flags = RequestOverrides {
        analysis: Some("transient".into()),
        stop: Some(2e-6),
        sweeps: vec!["r2.r=1e3,2e3".into()],
        mc: Some("draws=3,seed=7".into()),
        vary: vec!["r1.r=normal,rel=0.01".into()],
        ..RequestOverrides::default()
    };
    let spec = project.request(None, &flags).unwrap_or_else(|f| panic!("{f}"));
    let batch = Batch::of(&spec).unwrap_or_else(|f| panic!("{f}")).expect("a batch");
    assert!(matches!(batch, Batch::SweptMonteCarlo { .. }), "{batch:?}");
    let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let mut seen = Numbered::default();
    let report = batch.run(&design, &spec, &BatchOptions::default(), &mut seen).unwrap_or_else(|f| panic!("{f}"));
    let BatchReport::SweptMonteCarlo(reports) = report else { panic!("a swept report, found {report:?}") };

    assert_eq!(reports.len(), 2);
    for (swept, r2) in reports.iter().zip([1e3, 2e3]) {
        assert!(
            matches!(&swept.values[..], [(path, value)] if path.ends_with("r2.r") && *value == HostValue::Real(r2)),
            "{:?}",
            swept.values
        );
        assert_eq!(swept.report.as_ref().unwrap_or_else(|f| panic!("{f}")).draws.len(), 3);
    }
    let drawn = |point: usize, draw: usize| -> u64 {
        match &reports[point].report.as_ref().unwrap_or_else(|f| panic!("{f}")).draws[draw].values[..] {
            [(path, value)] if path.ends_with("r1.r") => value.to_bits(),
            other => panic!("one drawn value of `r1.r`, found {other:?}"),
        }
    };
    for draw in 0..3 {
        assert_eq!(drawn(0, draw), drawn(1, draw), "draw {draw}");
    }
    assert_ne!(drawn(0, 0), drawn(0, 1), "each draw has its own deviate");
    assert_eq!(seen.points.iter().map(|(index, _)| *index).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    for (index, values) in &seen.points {
        assert!(
            matches!(&values[..], [(first, _), (second, _)] if first.ends_with("r2.r") && second.ends_with("r1.r")),
            "{index}: {values:?}"
        );
    }
}

#[test]
fn smo11_edge_optimize_with_sweeps_or_plain_mc_is_p0010() {
    const OPTIMIZE: &str = "optimize = { vary = [\"r\"], objectives = [\"m\"] }";
    const YIELD: &str = "optimize = { vary = [\"r\"], objective = \"yield\" }";
    const SWEEPS: &str = "sweeps = [{ param = \"r\", values = [1.0] }]";
    const DRAWS: &str = "mc = { draws = 2 }\nvary = [{ param = \"r\", dist = \"normal\", rel = 0.1 }]";
    let read = |keys: &str| {
        let text = format!("{}[run.a]\nanalysis = \"transient\"\nstop = 1e-3\n{keys}\n", BatchManifest::PACKAGE);
        let mut specs = RunSpec::read(&text, Path::new("Piperine.toml")).unwrap_or_else(|f| panic!("{keys}: {f:?}"));
        Batch::of(&specs.remove(0))
    };
    let refused: [(String, [&str; 2]); 6] = [
        (format!("{OPTIMIZE}\n{SWEEPS}"), ["`optimize`", "`sweeps`"]),
        (format!("{OPTIMIZE}\n{DRAWS}"), ["`optimize`", "`mc`"]),
        (YIELD.to_string(), ["yield", "`mc`"]),
        (format!("{DRAWS}\nplot = \"a.svg\""), ["`plot`", "`mc`"]),
        (format!("{DRAWS}\nrecords = \"a.jsonl\""), ["`records`", "`mc`"]),
        (format!("{OPTIMIZE}\ncsv = \"a.csv\""), ["`csv`", "`optimize`"]),
    ];
    for (keys, named) in refused {
        match read(&keys) {
            Err(Failure::Host { code: "P0010", message }) => {
                assert!(named.iter().all(|key| message.contains(key)), "{keys}: {message} names {named:?}");
            }
            other => panic!("{keys}: P0010, found {other:?}"),
        }
    }
    let of = |keys: &str| read(keys).unwrap_or_else(|f| panic!("{keys}: {f}"));
    assert_eq!(of(""), None);
    assert!(matches!(of(&format!("{SWEEPS}\ncsv = \"a.csv\"")), Some(Batch::Sweep(_))), "a sweep's table takes `csv`");
    assert!(matches!(of(DRAWS), Some(Batch::MonteCarlo(_))));
    assert!(matches!(of(OPTIMIZE), Some(Batch::Optimize(_))));
    assert!(matches!(of(&format!("{YIELD}\n{DRAWS}")), Some(Batch::YieldOptimize { .. })));
}

impl BatchManifest {
    /// The message of the `P0010` a transient with the keys `keys` gives when its batch is made.
    fn no_batch(keys: &str) -> String {
        let text = format!("{}[run.a]\nanalysis = \"transient\"\nstop = 1e-3\n{keys}\n", BatchManifest::PACKAGE);
        let mut specs = RunSpec::read(&text, Path::new("Piperine.toml")).unwrap_or_else(|f| panic!("{keys}: {f:?}"));
        match Batch::of(&specs.remove(0)) {
            Err(Failure::Host { code: "P0010", message }) => message,
            other => panic!("{keys}: P0010, found {other:?}"),
        }
    }
}

#[test]
fn raw_does_not_go_with_a_sweep() {
    // CLP-07 AC 4: a raw file is one plot and a sweep is many, though a sweep takes `csv` and `plot`
    let message = BatchManifest::no_batch("sweeps = [{ param = \"r\", values = [1.0, 2.0] }]\nraw = \"a.raw\"");
    assert!(message.contains("`raw` does not go with `sweeps`"), "{message}");
}

#[test]
fn raw_does_not_go_with_mc() {
    // CLP-07 AC 4: nor with the other batches, alone or over a sweep
    const DRAWS: &str = "mc = { draws = 2 }\nvary = [{ param = \"r\", dist = \"normal\", rel = 0.1 }]\nraw = \"a.raw\"";
    const SWEEPS: &str = "sweeps = [{ param = \"r\", values = [1.0] }]";
    for keys in [DRAWS.to_string(), format!("{SWEEPS}\n{DRAWS}")] {
        let message = BatchManifest::no_batch(&keys);
        assert!(message.contains("`raw` does not go with `mc`"), "{message}");
    }
    let message = BatchManifest::no_batch("optimize = { vary = [\"r\"], objectives = [\"m\"] }\nraw = \"a.raw\"");
    assert!(message.contains("`raw` does not go with `optimize`"), "{message}");
}
