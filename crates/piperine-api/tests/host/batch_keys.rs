//! The batch keys of a run table and the batch flags: what each asks, and the span of each fault.

use std::path::Path;

use piperine_api::{
    Combine, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, Objective, Optimize, Project, RequestOverrides,
    RunSpec, Spread, Sweep, SweepAxis, Vary,
};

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
        let mut faults = RunSpec::read(&text, Path::new("Piperine.toml")).expect_err(keys);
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
