//! An optimization: the optimum of a sizing against its closed form, its constraints and its refusals. Lane D.
//!
//! The candidates the search takes are those of the feature's `reference/nelder_mead.py`; the optimum itself is held to its closed
//! form by `piperine-parity` (`source_host`), under the tolerance contract.

use std::path::Path;

use piperine_api::{
    BatchOptions, BatchSink, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, MonteCarloReport, Objective, Optimize, OptimizeReport, OptimizeStop, PointResult, Project,
    RequestOverrides, RunSpec, Spread, Table, Unwatched, Vary,
};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

/// One candidate as the sink saw it.
#[derive(Debug)]
struct SeenCandidate {
    /// The number it was handed over with.
    index: u32,
    /// The value of each varied param, in the order of `vary`.
    values: Vec<f64>,
    /// The params of those values.
    paths: Vec<String>,
    /// Whether it ran; else the code of its failure, or the stage of one with no code.
    ran: Result<(), &'static str>,
}

/// Every candidate of an optimization, in the order they were handed over.
#[derive(Debug, Default)]
struct Seen(Vec<SeenCandidate>);

impl BatchSink for Seen {
    fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let ran = match result {
            Ok(_) => Ok(()),
            Err(Failure::Host { code, .. }) => Err(*code),
            Err(failure) => Err(failure.stage()),
        };
        let real = |value: &HostValue| match value {
            HostValue::Real(real) => *real,
            other => panic!("a candidate gives reals, found {other:?}"),
        };
        self.0.push(SeenCandidate { index, values: values.iter().map(|(_, value)| real(value)).collect(), paths: values.iter().map(|(path, _)| path.clone()).collect(), ran });
    }
}

impl Seen {
    /// How many candidates ran.
    fn ran(&self) -> usize {
        self.0.iter().filter(|candidate| candidate.ran.is_ok()).count()
    }

    /// The values the param at `place` of `vary` took.
    fn values(&self, place: usize) -> impl Iterator<Item = f64> + '_ {
        self.0.iter().map(move |candidate| candidate.values[place])
    }
}

/// The table of every candidate that ran, in order.
#[derive(Debug, Default)]
struct SeenTables(Vec<Table>);

impl BatchSink for SeenTables {
    fn point(&mut self, _index: u32, _values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        self.0.extend(result.iter().map(|point| point.table.clone()));
    }
}

/// A fixture built once, on a transient to 2 us, past the instant it judges itself at.
struct Sizing {
    /// The compiled design.
    design: CompiledDesign,
    /// The request.
    spec: RunSpec,
}

impl Sizing {
    /// The fixture `name` with the request's `params`.
    fn of(name: &str, params: &[(&str, f64)]) -> Sizing {
        Sizing::topped(name, None, params)
    }

    /// [`Sizing::of`] with the top `top`, for a fixture that holds several.
    fn topped(name: &str, top: Option<&str>, params: &[(&str, f64)]) -> Sizing {
        let project = Project::file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(2e-6),
            params: params.iter().map(|(path, value)| (path.to_string(), piperine_api::HostValue::Real(*value))).collect(),
            top: top.map(str::to_string),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        Sizing { design, spec }
    }

    /// The RC to size, from its own defaults.
    fn rc() -> Sizing {
        Sizing::of("batch_size_rc.msl", &[])
    }

    /// The search over `vary` for the largest `objectives` under `constraints`, with the default bound on its iterations.
    fn asked(vary: &[&str], objectives: &[&str], constraints: &[&str]) -> Optimize {
        let names = |given: &[&str]| given.iter().map(|name| name.to_string()).collect();
        Optimize {
            vary: names(vary),
            objectives: names(objectives),
            constraints: names(constraints),
            combine: Combine::default(),
            method: Method::default(),
            objective: Objective::default(),
            max_iterations: 0,
        }
    }

    /// The sizing whose optimum is known: `bw_margin` under `area_margin`.
    fn bandwidth() -> Optimize {
        Sizing::asked(&["r", "c"], &["bw_margin"], &["area_margin"])
    }

    /// The search over `vth` for the largest yield, one iteration long.
    fn centring() -> Optimize {
        Optimize { objective: Objective::Yield, max_iterations: 1, ..Sizing::asked(&["vth"], &[], &[]) }
    }

    /// 40 draws of the comparator's offset, 10 mV of deviation, under seed 11.
    fn offsets() -> MonteCarlo {
        let offset = Vary { param: "cmp.offset".into(), distribution: Distribution::Normal { spread: Spread::Absolute(0.01) }, per: DrawScope::Instance };
        MonteCarlo { draws: 40, seed: 11, vary: vec![offset], constraints: Vec::new() }
    }

    /// The Monte Carlo run of [`Sizing::offsets`] called directly, with `vth` at `threshold`.
    fn drawn_at(&self, threshold: f64) -> MonteCarloReport {
        let spec = self.spec.with_values(&self.design, &[("Centre.vth".into(), HostValue::Real(threshold))]).unwrap_or_else(|f| panic!("{f}"));
        Sizing::offsets().run(&self.design, &spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("{f}"))
    }

    /// What `optimize` gives on this fixture, and the candidates its sink saw.
    fn run(&self, optimize: &Optimize) -> (Result<OptimizeReport, Failure>, Seen) {
        let options = BatchOptions { jobs: Some(4), cancel: None };
        let mut seen = Seen::default();
        let report = optimize.run(&self.design, &self.spec, &options, &mut seen);
        (report, seen)
    }

    /// The report of `optimize`, which ends with one, and the candidates.
    fn report(&self, optimize: &Optimize) -> (OptimizeReport, Seen) {
        let (report, seen) = self.run(optimize);
        (report.unwrap_or_else(|f| panic!("{f}")), seen)
    }

    /// Asserts that `optimize` is refused with `code`, its message holding every one of `named`, before any candidate.
    fn refuses(&self, optimize: &Optimize, code: &str, named: &[&str]) {
        let (report, seen) = self.run(optimize);
        match report {
            Err(Failure::Host { code: found, message }) => assert!(found == code && named.iter().all(|name| message.contains(name)), "{found}: {message}"),
            other => panic!("{code} naming {named:?}, found {other:?}"),
        }
        assert!(seen.0.is_empty(), "{seen:?}");
    }
}

#[test]
fn smo09_ac1_the_best_candidate_is_feasible_and_better_than_the_start() {
    let (report, _) = Sizing::rc().report(&Sizing::bandwidth());
    let margin = |name: &str| report.margins.iter().find(|(target, _)| target == name).map_or_else(|| panic!("no `{name}` in {report:?}"), |(_, margin)| *margin);
    assert!(margin("area_margin") >= 0.0, "{report:?}");
    // -0.9497 at the start
    assert!(margin("bw_margin") > 0.0, "{report:?}");
}

#[test]
fn smo10_ac3_no_candidate_leaves_the_box_of_its_where() {
    for start in [2e3, 1e5] {
        let (_, seen) = Sizing::of("batch_size_rc.msl", &[("SizeRc.r", start)]).report(&Sizing::bandwidth());
        assert_eq!(seen.values(0).next(), Some(start));
        assert!(seen.values(0).all(|r| (100.0..=1e5).contains(&r)), "{seen:?}");
        assert!(seen.values(1).all(|c| (1e-12..=1e-8).contains(&c)), "{seen:?}");
        assert_eq!(seen.ran(), seen.0.len(), "no candidate inside the box is refused: {seen:?}");
    }
    // a param with no `where` goes to both sides of its start
    let (_, seen) = Sizing::of("batch_stall.msl", &[]).report(&Sizing::asked(&["drive"], &["push"], &[]));
    assert!(seen.values(0).any(|drive| drive < 1.0) && seen.values(0).any(|drive| drive > 1.0), "{seen:?}");
}

#[test]
fn smo10_ac4_a_candidate_failing_where_is_never_simulated() {
    let (report, seen) = Sizing::of("batch_gap.msl", &[("Gap.x", 0.39)]).report(&Sizing::asked(&["x"], &["peak"], &[]));
    let in_the_gap = |x: f64| x > 0.4 && x < 0.6;
    assert!(seen.values(0).any(in_the_gap), "{seen:?}");
    for candidate in &seen.0 {
        assert_eq!(candidate.ran, if in_the_gap(candidate.values[0]) { Err("E0802") } else { Ok(()) }, "{candidate:?}");
    }
    assert_eq!(report.candidates as usize, seen.ran());
    assert_eq!((report.failed, report.not_simulated as usize), (0, seen.0.len() - seen.ran()));
    assert!(!in_the_gap(report.best[0].1), "{report:?}");
}

#[test]
fn smo11_ac5_the_report_gives_best_margins_candidates_and_stop() {
    let sizing = Sizing::rc();
    let (report, seen) = sizing.report(&Sizing::bandwidth());
    let names = |pairs: &[(String, f64)]| pairs.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&report.best), ["SizeRc.r", "SizeRc.c"]);
    assert_eq!(names(&report.margins), ["bw_margin", "area_margin"]);
    assert_eq!(report.candidates as usize, seen.ran());
    assert_eq!(report.stopped, OptimizeStop::Converged);
    assert!(report.at_bounds.is_empty(), "the optimum is inside the box: {report:?}");
    // the best is one of the candidates, each handed over once, in order, the first at the design's own values
    assert!(seen.0.iter().any(|candidate| candidate.values == [report.best[0].1, report.best[1].1]), "{report:?}");
    assert!(seen.0.iter().map(|candidate| candidate.index).eq(0..seen.0.len() as u32), "{seen:?}");
    assert_eq!((&seen.0[0].paths, &seen.0[0].values), (&names(&report.best), &vec![2e3, 2e-10]));

    let (report, _) = sizing.report(&Optimize { max_iterations: 3, ..Sizing::bandwidth() });
    assert_eq!((report.stopped, report.iterations), (OptimizeStop::MaxIterations, 3));
}

#[test]
fn smo11_ac5_a_param_the_best_leaves_on_its_bound_is_named() {
    // with no constraint on the area the bandwidth margin rises with `r` up to its bound
    let (report, _) = Sizing::rc().report(&Sizing::asked(&["r"], &["bw_margin"], &[]));
    assert_eq!(report.best, [("SizeRc.r".to_string(), 1e5)]);
    assert_eq!(report.at_bounds, ["SizeRc.r"]);
}

#[test]
fn smo12_the_search_follows_a_constraint_from_a_corner_of_the_box() {
    // from `r = 1e5` a simplex comes together at `r = 2e4` and the lowest `c`, with a margin of -0.9975: the way up from there
    // trades `r` for `c` along the edge of `area_margin`, to 0.2566
    let (report, _) = Sizing::of("batch_size_rc.msl", &[("SizeRc.r", 1e5)]).report(&Sizing::bandwidth());
    assert!(report.margins[0].1 > 0.25 && report.margins[1].1 >= 0.0, "{report:?}");
    assert!(report.at_bounds.is_empty(), "{report:?}");
}

#[test]
fn a_target_two_instances_write_is_met_when_both_are() {
    // from `low = -1`, the constraint asks `Pair.first.slack >= 0`, which the margin of `Pair.second`, 1, does not show
    let pair = Sizing::topped("batch_pair.msl", Some("Pair"), &[]);
    let (report, _) = pair.report(&Sizing::asked(&["low"], &["second.slack"], &["slack"]));
    assert!(report.best[0].1 >= 0.0, "{report:?}");
    let [(objective, met), (constraint, worst)] = report.margins.as_slice() else { panic!("two margins: {report:?}") };
    assert_eq!((objective.as_str(), *met, constraint.as_str()), ("second.slack", 1.0, "slack"));
    assert_eq!(*worst, report.best[0].1.min(1.0));
    // the objective is 1 wherever the constraint is met
    assert_eq!(report.stopped, OptimizeStop::Flat);
}

#[test]
fn a_search_no_candidate_of_which_moves_the_objective_is_flat() {
    // `spare_margin` is -1 whatever `r` is: an unmet wish, which the search cannot have converged on
    let (report, seen) = Sizing::rc().report(&Sizing::asked(&["r"], &["spare_margin"], &[]));
    assert_eq!((report.stopped, report.margins.as_slice()), (OptimizeStop::Flat, [("spare_margin".to_string(), -1.0)].as_slice()));
    assert_eq!((report.candidates, seen.0.len()), (110, 110));
}

#[test]
fn smo11_ac6_an_unknown_target_is_e0801() {
    // the design says its targets, so no candidate runs
    let sizing = Sizing::rc();
    for (key, optimize) in [("objectives", Sizing::asked(&["r"], &["speed"], &[])), ("constraints", Sizing::asked(&["r"], &["bw_margin"], &["speed"]))] {
        let (report, seen) = sizing.run(&optimize);
        match report {
            Err(Failure::Host { code: "E0801", message }) => {
                let targets = "SizeRc.bw_margin, SizeRc.area_margin, SizeRc.spare_margin";
                assert_eq!(message, format!("`{key}` names `speed`, which is no target of the design; its targets: {targets}"));
            }
            other => panic!("{key}: E0801, found {other:?}"),
        }
        assert!(seen.0.is_empty(), "{key}: {seen:?}");
    }
}

#[test]
fn smo11_ac6_a_target_the_run_never_writes_is_e0801_after_the_first_candidate() {
    let (report, seen) = Sizing::of("batch_late.msl", &[]).run(&Sizing::asked(&["x"], &["late"], &[]));
    match report {
        Err(Failure::Host { code: "E0801", message }) => assert_eq!(message, "`objectives` names `late`, which is no target of the run; its targets: Late.met"),
        other => panic!("E0801, found {other:?}"),
    }
    assert_eq!(seen.0.len(), 1, "{seen:?}");
}

#[test]
fn smo11_ac7_method_gradient_ends_at_the_same_optimum_in_fewer_candidates() {
    // `r = 1e4`, `c = 1e-9`, each search held to it under the contract
    let sizing = Sizing::rc();
    let (simplex, _) = sizing.report(&Sizing::bandwidth());
    let (gradient, seen) = sizing.report(&Optimize { method: Method::Gradient, ..Sizing::bandwidth() });
    for (report, method) in [(&simplex, "nelder-mead"), (&gradient, "gradient")] {
        assert_eq!(report.stopped, OptimizeStop::Converged, "{method}: {report:?}");
        for ((path, value), expected) in report.best.iter().zip([1e4, 1e-9]) {
            ToleranceContract::OPTIMUM.assert(&Point::new(method, path, Coordinate::OperatingPoint), expected, *value);
        }
    }
    assert!(gradient.candidates < simplex.candidates, "{gradient:?} against {simplex:?}");
    assert_eq!(gradient.candidates as usize, seen.ran());
    // its request is judged as the one of the simplex search
    sizing.refuses(&Optimize { method: Method::Gradient, ..Sizing::asked(&[], &["bw_margin"], &[]) }, "P0010", &["`vary`"]);
    sizing.refuses(&Optimize { method: Method::Gradient, ..Sizing::asked(&["r"], &[], &[]) }, "P0010", &["`objectives`"]);
}

#[test]
fn smo11_ac8_no_vary_no_objective_a_duplicate_or_a_non_real_is_p0010() {
    let sizing = Sizing::rc();
    sizing.refuses(&Sizing::asked(&[], &["bw_margin"], &[]), "P0010", &["`vary`"]);
    sizing.refuses(&Sizing::asked(&["r"], &[], &[]), "P0010", &["`objectives`"]);
    sizing.refuses(&Sizing::asked(&["r", "r"], &["bw_margin"], &[]), "P0010", &["`SizeRc.r`", "twice"]);
    // one param by its two names is still one param
    sizing.refuses(&Sizing::asked(&["r", "SizeRc.r"], &["bw_margin"], &[]), "P0010", &["`SizeRc.r`", "twice"]);
    sizing.refuses(&Sizing::asked(&["nothing"], &["bw_margin"], &[]), "E0801", &["`nothing`"]);
    Sizing::of("batch_ladder.msl", &[]).refuses(&Sizing::asked(&["sections"], &["bw_margin"], &[]), "P0010", &["`Ladder.sections`"]);
}

#[test]
fn smo12_ac9_no_feasible_candidate_names_the_worst_constraint() {
    // `spare_margin` is -1 everywhere
    let (report, _) = Sizing::rc().run(&Sizing::asked(&["r", "c"], &["bw_margin"], &["area_margin", "spare_margin"]));
    match report {
        Err(Failure::Infeasible { constraint, margin, values }) => {
            assert_eq!((constraint.as_str(), margin), ("spare_margin", -1.0));
            assert_eq!(values.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), ["SizeRc.r", "SizeRc.c"]);
        }
        other => panic!("no candidate is feasible, found {other:?}"),
    }
}

#[test]
fn smo12_ac10_a_candidate_whose_run_fails_ranks_below_one_that_ran() {
    let (report, seen) = Sizing::of("batch_stall.msl", &[]).report(&Sizing::asked(&["gain"], &["push"], &[]));
    assert!(seen.0.iter().any(|candidate| candidate.ran == Err("solver")), "{seen:?}");
    // a candidate whose run failed was simulated, and is counted
    assert_eq!((report.candidates as usize, report.failed as usize, report.not_simulated), (seen.0.len(), seen.0.len() - seen.ran(), 0));
    assert!(report.best[0].1 < 0.0, "{report:?}");
    // `push` is `gain`: the search went up from its start, past the candidates that failed
    assert!(report.best[0].1 > -1.0, "{report:?}");
}

#[test]
fn smo12_a_candidate_whose_margin_is_nan_failed_and_is_not_the_best() {
    // `room` is the root of a negative number past `x = 0.5`
    let reach = Sizing::of("batch_reach.msl", &[]);
    let (report, seen) = reach.report(&Sizing::asked(&["x"], &["reach"], &["room"]));
    assert_eq!(report.best, [("Reach.x".to_string(), 0.5)]);
    assert_eq!((report.candidates, report.failed, seen.ran()), (80, 38, 42));
    for candidate in &seen.0 {
        assert_eq!(candidate.ran, if candidate.values[0] > 0.5 { Err("optimize") } else { Ok(()) }, "{candidate:?}");
    }
    // no candidate has a margin: the failure is the first one's
    let (report, _) = Sizing::of("batch_reach.msl", &[("Reach.x", 0.9)]).run(&Optimize { max_iterations: 1, ..Sizing::asked(&["x"], &["reach"], &["room"]) });
    match report {
        Err(failure @ Failure::MarginNotFinite { .. }) => assert_eq!(failure.to_string(), "the margin of `room` is NaN"),
        other => panic!("a margin that is NaN, found {other:?}"),
    }
}

#[test]
fn smo15_two_candidates_at_one_point_have_one_yield() {
    let sizing = Sizing::of("batch_centre.msl", &[]);
    let options = BatchOptions { jobs: Some(4), cancel: None };
    let mut seen = SeenTables::default();
    let report = Sizing::centring().run_yield(&Sizing::offsets(), &sizing.design, &sizing.spec, &options, &mut seen).unwrap_or_else(|f| panic!("{f}"));

    // candidate 0 is the design's own `vth`, and its draws are those of the same run called directly
    let start = sizing.drawn_at(0.49);
    assert_eq!(seen.0[0], start.table());
    assert_eq!(seen.0.len(), report.candidates as usize);

    // the yield reported at the best candidate is the yield of a run there, bit for bit
    let [(name, share)] = report.margins.as_slice() else { panic!("one margin, the yield: {report:?}") };
    assert_eq!(name, "yield");
    assert_eq!(share.to_bits(), sizing.drawn_at(report.best[0].1).yield_share.expect("judged").to_bits());
    assert!(Some(*share) >= start.yield_share, "{report:?}");
}

#[test]
fn smo15_a_yield_and_a_monte_carlo_run_ask_for_each_other() {
    let sizing = Sizing::of("batch_centre.msl", &[]);
    // the yield with no Monte Carlo run to take it from
    sizing.refuses(&Sizing::centring(), "P0010", &["`mc`", "yield"]);
    // a Monte Carlo run beside targets, and targets beside a yield
    let targets = Optimize { objective: Objective::Targets, ..Sizing::centring() };
    let both = Optimize { constraints: vec!["area_margin".into()], ..Sizing::centring() };
    for (optimize, named) in [(targets, "`mc`"), (both, "`constraints`")] {
        let mut seen = Seen::default();
        match optimize.run_yield(&Sizing::offsets(), &sizing.design, &sizing.spec, &BatchOptions::default(), &mut seen) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(named), "{message}"),
            other => panic!("P0010 naming {named}, found {other:?}"),
        }
        assert!(seen.0.is_empty(), "{seen:?}");
    }
}

#[test]
fn a_candidate_with_a_margin_that_is_no_number_has_failed() {
    // §22.6.3 rule 7. `peak` is `x` up to 1.2 and 0/0 above it, `ratio` the same with 1/0: the search goes up from 1 and past the
    // edge, and its best stays at or below it
    let sizing = Sizing::of("batch_no_number.msl", &[]);
    let asked = [("peak", vec![]), ("peak", vec!["peak"]), ("ratio", vec![]), ("ratio", vec!["ratio"])];
    for (objective, constraints) in asked {
        let optimize = Sizing::asked(&["x"], &[objective], &constraints);
        let (report, seen) = sizing.report(&optimize);
        assert!(seen.values(0).any(|x| x > 1.2), "{seen:?}");
        for candidate in &seen.0 {
            assert_eq!(candidate.ran, if candidate.values[0] > 1.2 { Err("optimize") } else { Ok(()) }, "{candidate:?}");
        }
        // a candidate whose run failed is one of the candidates and counted apart (SMO-11 AC 5)
        assert_eq!((report.candidates as usize, report.failed as usize), (seen.0.len(), seen.0.len() - seen.ran()));
        assert!(report.best[0].1 > 1.0 && report.best[0].1 <= 1.2, "{report:?}");
        assert_eq!(report.margins[0], (objective.to_string(), report.best[0].1));
    }
    // not finite everywhere, as an objective or as a constraint: no candidate is the best, and the first one's failure names the margin
    let nowhere = [("none", None, "NaN"), ("endless", None, "inf"), ("lost", None, "-inf"), ("peak", Some("endless"), "inf")];
    for (objective, constraint, margin) in nowhere {
        let constraints: Vec<&str> = constraint.into_iter().collect();
        let (report, seen) = sizing.run(&Sizing::asked(&["x"], &[objective], &constraints));
        match report {
            Err(failure @ Failure::MarginNotFinite { .. }) => {
                assert_eq!(failure.to_string(), format!("the margin of `{}` is {margin}", constraint.unwrap_or(objective)));
            }
            other => panic!("every candidate failed, found {other:?}"),
        }
        assert_eq!(seen.ran(), 0, "{seen:?}");
    }
}
