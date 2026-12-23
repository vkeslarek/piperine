//! A Monte Carlo run: reproducible draws, the statistics of a divider against their closed form, the yield. Lane C.
//!
//! Every value pinned here is the feature's `reference/draws.py`'s (its `word`, `unit` and `deviate` under seed 7), over the
//! labels of the fixtures' own instance paths.

use std::path::Path;

use piperine_api::{BatchOptions, BatchSink, CompiledDesign, Distribution, DrawScope, Failure, HostValue, MonteCarlo, MonteCarloReport, PointResult, Project, RequestOverrides, RunSpec, Spread, Vary};
use piperine_parity::compile_cache::CompileCache;

/// The indices of the points a batch handed its sink.
#[derive(Default)]
struct Seen(Vec<u32>);

impl BatchSink for Seen {
    fn point(&mut self, index: u32, _values: &[(String, HostValue)], _result: &Result<PointResult, Failure>) {
        self.0.push(index);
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
            params: params.iter().map(|(path, value)| (path.to_string(), *value)).collect(),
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
