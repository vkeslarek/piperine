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
