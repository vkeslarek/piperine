//! An optimization with `method = "gradient"`: the optimum it ends at, how many candidates it takes, and what it refuses.
//!
//! Each optimum is known on paper (the headers of the fixtures derive it). The steps of the search on written margins, with no
//! run, are the unit tests of `src/batch/gradient_search.rs`.

use std::path::Path;

use piperine_api::{
    BatchOptions, BatchSink, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, Objective, Optimize, OptimizeReport, OptimizeStop, PointResult, Project, RequestOverrides, RunSpec,
    Spread, Vary,
};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

/// The values of every candidate the sink was handed, in order.
#[derive(Debug, Default)]
struct SeenValues(Vec<Vec<f64>>);

impl BatchSink for SeenValues {
    fn point(&mut self, _index: u32, values: &[(String, HostValue)], _result: &Result<PointResult, Failure>) {
        let real = |value: &HostValue| match value {
            HostValue::Real(real) => *real,
            other => panic!("a candidate gives reals, found {other:?}"),
        };
        self.0.push(values.iter().map(|(_, value)| real(value)).collect());
    }
}

/// How many records of `checks`, and gradients of them, every candidate the sink was handed had.
#[derive(Debug, Default, PartialEq)]
struct SeenChecks(Vec<(usize, usize)>);

impl BatchSink for SeenChecks {
    fn point(&mut self, _index: u32, _values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let point = result.as_ref().unwrap_or_else(|f| panic!("{f}"));
        let entries = point.outcome.gradients.iter().flat_map(|gradients| &gradients.entries);
        self.0.push((point.records.iter().filter(|record| record.stream == "checks").count(), entries.filter(|entry| entry.stream == "checks").count()));
    }
}

/// A fixture built once, on an analysis that passes the instant it judges itself at.
struct Followed {
    /// The compiled design.
    design: CompiledDesign,
    /// The request.
    spec: RunSpec,
}

impl Followed {
    /// The fixture `name` on the request `overrides`.
    fn on(name: &str, overrides: &RequestOverrides) -> Followed {
        let project = Project::file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, overrides).unwrap_or_else(|f| panic!("{f}"));
        let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        Followed { design, spec }
    }

    /// The fixture `name` on a transient to 2 us, with the request's `params`.
    fn transient(name: &str, params: &[(&str, f64)]) -> Followed {
        let params = params.iter().map(|(path, value)| (path.to_string(), piperine_api::HostValue::Real(*value))).collect();
        Followed::on(name, &RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), params, ..RequestOverrides::default() })
    }

    /// The gradient search over `vary` for the largest worst margin of `objectives` under `constraints`.
    fn asked(vary: &[&str], objectives: &[&str], constraints: &[&str]) -> Optimize {
        let names = |given: &[&str]| given.iter().map(|name| name.to_string()).collect();
        Optimize {
            vary: names(vary),
            objectives: names(objectives),
            constraints: names(constraints),
            combine: Combine::WorstMargin,
            method: Method::Gradient,
            objective: Objective::Targets,
            max_iterations: 0,
        }
    }

    /// What `optimize` gives on this fixture, and the candidates its sink saw.
    fn run(&self, optimize: &Optimize) -> (Result<OptimizeReport, Failure>, SeenValues) {
        let mut seen = SeenValues::default();
        let report = optimize.run(&self.design, &self.spec, &BatchOptions::default(), &mut seen);
        (report, seen)
    }

    /// The report of `optimize`, which converges, and the candidates.
    fn converged(&self, optimize: &Optimize) -> (OptimizeReport, SeenValues) {
        let (report, seen) = self.run(optimize);
        let report = report.unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((report.stopped, report.candidates as usize), (OptimizeStop::Converged, seen.0.len()), "{report:?}");
        (report, seen)
    }

    /// Asserts that `optimize` is refused with `code`, its message holding every one of `named`, before any candidate.
    fn refuses(&self, optimize: &Optimize, code: &str, named: &[&str]) {
        let (report, seen) = self.run(optimize);
        Followed::assert_refused(report, code, named);
        assert!(seen.0.is_empty(), "{seen:?}");
    }

    /// Asserts that `report` is the refusal `code`, its message holding every one of `named`.
    fn assert_refused(report: Result<OptimizeReport, Failure>, code: &str, named: &[&str]) {
        match report {
            Err(Failure::Host { code: found, message }) => assert!(found == code && named.iter().all(|name| message.contains(name)), "{found}: {message}"),
            other => panic!("{code} naming {named:?}, found {other:?}"),
        }
    }

    /// Asserts that the best value of the param at `place` of `vary` is `expected`, under the contract of an optimum.
    fn assert_best(report: &OptimizeReport, place: usize, expected: f64) {
        let (path, value) = &report.best[place];
        ToleranceContract::OPTIMUM.assert(&Point::new("gradient search", path, Coordinate::OperatingPoint), expected, *value);
    }
}

#[test]
fn two_objectives_end_at_their_corner() {
    // `1 + x - 2 y` and `2 - 3 x + y` cross at `x = 1/4` on `y = 0`, both at 5/4
    let (report, seen) = Followed::transient("batch_corner.msl", &[]).converged(&Followed::asked(&["x", "y"], &["rise", "fall"], &[]));
    Followed::assert_best(&report, 0, 0.25);
    assert_eq!(report.best[1], ("Corner.y".to_string(), 0.0));
    assert_eq!(report.at_bounds, ["Corner.y"]);
    for (name, margin) in &report.margins {
        ToleranceContract::OPTIMUM.assert(&Point::new("gradient search", name, Coordinate::OperatingPoint), 1.25, *margin);
    }
    assert_eq!(seen.0[0], [0.1, 0.9], "the first candidate is the design's own");
}

#[test]
fn a_request_that_keeps_other_streams_is_searched_alike() {
    // the margins are in the records of `checks`, which this request does not keep
    let request = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), streams: vec!["sim".into()], ..RequestOverrides::default() };
    let optimize = Followed::asked(&["x", "y"], &["rise", "fall"], &[]);
    let (kept, _) = Followed::transient("batch_corner.msl", &[]).converged(&optimize);
    let (other, _) = Followed::on("batch_corner.msl", &request).converged(&optimize);
    assert_eq!(other, kept);
}

#[test]
fn a_candidate_shows_the_checks_the_request_keeps_with_either_method() {
    // a candidate writes three targets, each with a slope by `x` and by `y` where the search takes them
    for (streams, records) in [(vec!["sim"], 0), (vec!["checks"], 3), (vec!["Corner.checks", "sim"], 3), (vec![], 3)] {
        let streams: Vec<String> = streams.into_iter().map(String::from).collect();
        let request = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), streams: streams.clone(), ..RequestOverrides::default() };
        let followed = Followed::on("batch_corner.msl", &request);
        for (method, slopes) in [(Method::Gradient, 2 * records), (Method::NelderMead, 0)] {
            let optimize = Optimize { method, max_iterations: 3, ..Followed::asked(&["x", "y"], &["rise", "fall"], &[]) };
            let mut seen = SeenChecks::default();
            optimize.run(&followed.design, &followed.spec, &BatchOptions::default(), &mut seen).unwrap_or_else(|f| panic!("{f}"));
            assert!(!seen.0.is_empty() && seen.0.iter().all(|at| *at == (records, slopes)), "{method:?} with {streams:?}: {seen:?}");
        }
    }
}

#[test]
fn a_candidate_shows_its_failing_check_whatever_the_request_keeps() {
    // what fails the verdict is shown (the user's ruling, 2026-12-25): the first candidate breaks the `require`
    let request = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), streams: vec!["sim".into()], ..RequestOverrides::default() };
    let followed = Followed::on("batch_broken_require.msl", &request);
    for method in [Method::Gradient, Method::NelderMead] {
        let optimize = Optimize { method, max_iterations: 1, ..Followed::asked(&["x"], &["rise"], &[]) };
        let mut seen = SeenChecks::default();
        // no candidate meets the `require`, so the search itself ends in its refusal
        let _refused = optimize.run(&followed.design, &followed.spec, &BatchOptions::default(), &mut seen);
        assert_eq!(seen.0.first().map(|at| at.0), Some(1), "{method:?}: {seen:?}");
    }
}

#[test]
fn a_hill_ends_at_its_top() {
    // `1 - (x - 0.3)^2 - (y - 0.6)^2`
    let (report, _) = Followed::transient("batch_corner.msl", &[]).converged(&Followed::asked(&["x", "y"], &["hill"], &[]));
    Followed::assert_best(&report, 0, 0.3);
    Followed::assert_best(&report, 1, 0.6);
    assert!(report.at_bounds.is_empty(), "{report:?}");
}

#[test]
fn size_rc_in_at_most_forty_candidates() {
    // `r c` under `r / 2e4 + c / 2e-9 <= 1` is largest where the two shares are 1/2: `r = 1e4`, `c = 1e-9`
    for start in [2e3, 1e5] {
        let (report, seen) = Followed::transient("batch_size_rc.msl", &[("SizeRc.r", start)]).converged(&Followed::asked(&["r", "c"], &["bw_margin"], &["area_margin"]));
        Followed::assert_best(&report, 0, 1e4);
        Followed::assert_best(&report, 1, 1e-9);
        assert!(report.candidates <= 40, "from {start}: {report:?}");
        assert!(report.margins[1].1 >= 0.0, "{report:?}");
        assert!(seen.0.iter().all(|at| (100.0..=1e5).contains(&at[0]) && (1e-12..=1e-8).contains(&at[1])), "{seen:?}");
    }
}

#[test]
fn a_vary_param_with_no_gradient_is_e0809() {
    // `gate` only selects, and `x` beside it does not make the request run
    Followed::transient("batch_corner.msl", &[]).refuses(&Followed::asked(&["x", "gate"], &["rise"], &[]), "E0809", &["`Corner.gate`"]);
}

#[test]
fn a_yield_has_no_gradient() {
    let centre = Followed::transient("batch_centre.msl", &[]);
    let optimize = Optimize { objective: Objective::Yield, ..Followed::asked(&["vth"], &[], &[]) };
    let named = ["`objective = \"yield\"`", "`method = \"gradient\"`"];
    centre.refuses(&optimize, "P0010", &named);
    // the same beside the Monte Carlo run it is the yield of
    let offset = Vary { param: "cmp.offset".into(), distribution: Distribution::Normal { spread: Spread::Absolute(0.01) }, per: DrawScope::Instance };
    let monte_carlo = MonteCarlo { draws: 4, seed: 11, vary: vec![offset], constraints: Vec::new() };
    let mut seen = SeenValues::default();
    let report = optimize.run_yield(&monte_carlo, &centre.design, &centre.spec, &BatchOptions::default(), &mut seen);
    Followed::assert_refused(report, "P0010", &named);
    assert!(seen.0.is_empty(), "{seen:?}");
}

#[test]
fn an_analysis_whose_records_have_no_gradient_is_refused() {
    let response = RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e4), per_decade: Some(1), print: vec!["vin".into()], ..RequestOverrides::default() };
    Followed::on("batch_size_rc.msl", &response).refuses(&Followed::asked(&["r"], &["bw_margin"], &[]), "P0010", &["`method = \"gradient\"`", "`ac`"]);
}

#[test]
fn a_missing_gradient_halves_the_region() {
    let graze = Followed::transient("batch_graze.msl", &[]);
    // from 0.25 the first step, a quarter of the box, ends at 0.5, where the crossing only touches: half of it is taken instead,
    // from the same point, and the search goes on past the touch to the bound
    let (report, seen) = graze.converged(&Followed::asked(&["x"], &["reach"], &[]));
    let first: Vec<f64> = seen.0.iter().take(3).map(|at| at[0]).collect();
    assert_eq!(first, [0.25, 0.5, 0.375]);
    assert_eq!(report.best, [("Graze.x".to_string(), 1.0)]);
    // `centre` is highest at the touch: the search closes in on it until the region is as small as it may be, and says why there
    // is no answer
    let (report, seen) = graze.run(&Followed::asked(&["x"], &["centre"], &[]));
    match report {
        Err(Failure::Host { code: "E0807" | "E0808", message }) => assert!(message.contains("Graze"), "{message}"),
        other => panic!("E0807 or E0808, found {other:?}"),
    }
    assert!(seen.0.len() > 3, "{seen:?}");
    // from the touch itself there is no point to go back to
    let (report, seen) = Followed::transient("batch_graze.msl", &[("Graze.x", 0.5)]).run(&Followed::asked(&["x"], &["reach"], &[]));
    assert!(matches!(report, Err(Failure::Host { code: "E0807" | "E0808", .. })), "{report:?}");
    assert_eq!(seen.0, [[0.5]]);
}

#[test]
fn a_start_with_no_slope_is_flat_and_not_converged() {
    let level = Followed::transient("batch_level.msl", &[]);
    let asked = Followed::asked(&["x"], &["rise"], &[]);
    let (report, _) = level.run(&asked);
    let report = report.unwrap_or_else(|f| panic!("{f}"));
    // `x = 0` is the least of the margin, the one place the search may not call an optimum
    assert_eq!((report.stopped, report.candidates), (OptimizeStop::Flat, 1), "{report:?}");
}
