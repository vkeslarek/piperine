//! What the batches stand on: a session refuses a request that asks a batch, by the key that asks it, and
//! each fixture of the batch tests runs alone and gives the numbers those tests start from.

use std::path::Path;

use piperine_api::{Combine, CompiledDesign, Failure, Method, MonteCarlo, Objective, Optimize, Project, RequestOverrides, RunSpec, Session, Sweep, Table, TableCell, TargetMargin, Verdict};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// The requests this module shares.
struct ContractRun;

impl ContractRun {
    /// `spec` with `change` made to it.
    fn with(spec: &RunSpec, change: impl FnOnce(&mut RunSpec)) -> RunSpec {
        let mut changed = spec.clone();
        change(&mut changed);
        changed
    }

    /// The session of `overrides` on the fixture `name`, each of `values` a param and its text.
    fn session(name: &str, overrides: &RequestOverrides, values: &[(&str, &str)]) -> Result<Session, Failure> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
        let params = values.iter().map(|(path, text)| (path.to_string(), piperine_api::HostValue::Text(text.to_string()))).collect();
        let project = Project::file(&file)?;
        let spec = project.request(None, &RequestOverrides { params, ..overrides.clone() })?;
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The table and the verdict of that session's run.
    fn judged(name: &str, overrides: &RequestOverrides, values: &[(&str, &str)]) -> Result<(Table, Verdict), Failure> {
        let mut verdict = Verdict::new();
        let table = ContractRun::session(name, overrides, values)?.run(&mut verdict)?;
        Ok((table, verdict))
    }

    /// A transient to 2 us, past the instant every fixture judges itself at.
    fn transient() -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() }
    }

    /// The last row's value of the column that ends with `column`.
    fn last(table: &Table, column: &str) -> f64 {
        let at = table.columns.iter().position(|name| name.ends_with(column)).unwrap_or_else(|| panic!("no `{column}` in {:?}", table.columns));
        match table.rows.last().map(|row| &row[at]) {
            Some(TableCell::Real(value)) => *value,
            other => panic!("a real in `{column}`, found {other:?}"),
        }
    }

    /// The last margin of the target `name`.
    fn margin(verdict: &Verdict, name: &str) -> f64 {
        TargetMargin::worst(verdict.targets(), name).unwrap_or_else(|| panic!("no target `{name}` in {:?}", verdict.targets()))
    }
}

#[test]
fn smo01_a_session_refuses_a_request_with_a_batch() {
    let project = Project::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc")).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(Some("op"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let monte_carlo = MonteCarlo { draws: 1, seed: 0, vary: Vec::new(), constraints: Vec::new() };
    let optimize = Optimize {
        vary: Vec::new(),
        objectives: Vec::new(),
        constraints: Vec::new(),
        combine: Combine::default(),
        method: Method::default(),
        objective: Objective::default(),
        max_iterations: 1,
    };
    let batches = [
        ("sweeps", ContractRun::with(&spec, |s| s.sweep = Some(Sweep { axes: Vec::new() }))),
        ("mc", ContractRun::with(&spec, |s| s.monte_carlo = Some(monte_carlo))),
        ("optimize", ContractRun::with(&spec, |s| s.optimize = Some(optimize))),
    ];
    for (key, batch) in batches {
        let mut session = design.session(&batch).unwrap_or_else(|f| panic!("{key}: {f}"));
        match session.run(&mut Ignore) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(&format!("`{key}`")) && message.contains("Batch::run"), "{key}: {message}"),
            other => panic!("{key}: P0010, found {other:?}"),
        }
        let mut point = design.session(&batch.point()).unwrap_or_else(|f| panic!("{key}: {f}"));
        point.run(&mut Ignore).unwrap_or_else(|f| panic!("{key}: {f}"));
    }
}

#[test]
fn fixtures_run_alone() {
    let transient = ContractRun::transient();
    let printed = RequestOverrides { print: vec!["out".into()], ..transient.clone() };

    let (table, verdict) = ContractRun::judged("batch_divider.msl", &printed, &[]).unwrap_or_else(|f| panic!("{f}"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("batch_divider", "v(out)", Coordinate::Time(2e-6)), 0.5, ContractRun::last(&table, "Divider.out"));
    assert_eq!(verdict.requires(), [("vout_window".to_string(), true)]);

    // arithmetic of the model, not a solved value: one part in 1e12 is the rounding of its few operations
    let (_, verdict) = ContractRun::judged("batch_size_rc.msl", &transient, &[]).unwrap_or_else(|f| panic!("{f}"));
    assert!((ContractRun::margin(&verdict, "bw_margin") - (2e4 * std::f64::consts::TAU * 2e3 * 2e-10 - 1.0)).abs() < 1e-12, "{:?}", verdict.targets());
    assert!((ContractRun::margin(&verdict, "area_margin") - 0.8).abs() < 1e-12, "{:?}", verdict.targets());
    assert_eq!(ContractRun::margin(&verdict, "spare_margin"), -1.0);

    let (_, verdict) = ContractRun::judged("batch_stall.msl", &transient, &[]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(verdict.targets(), [TargetMargin { instance: "Stall".into(), name: "push".into(), margin: -1.0 }]);
    for gain in ["1.0", "0.0"] {
        let stalled = ContractRun::judged("batch_stall.msl", &transient, &[("gain", gain)]);
        assert!(matches!(stalled, Err(Failure::Solver { .. })), "gain = {gain}: {:?}", stalled.map(|_| "a run"));
    }

    let (_, verdict) = ContractRun::judged("batch_gap.msl", &transient, &[]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(verdict.targets().len(), 1, "{:?}", verdict.targets());
    let refused = ContractRun::session("batch_gap.msl", &transient, &[("x", "0.5")]);
    assert!(matches!(refused, Err(Failure::Host { code: "E0802", .. })), "{:?}", refused.map(|_| "a session"));

    for (vth, passes) in [("0.5", true), ("0.52", false)] {
        let (_, verdict) = ContractRun::judged("batch_centre.msl", &transient, &[("vth", vth)]).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(verdict.requires(), [("trip_window".to_string(), passes)], "vth = {vth}");
    }
}

#[test]
fn the_fixtures_of_a_family_and_of_a_structure_run_alone() {
    let response = RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e4), per_decade: Some(1), print: vec!["out".into()], ..RequestOverrides::default() };
    let (table, _) = ContractRun::judged("batch_family.msl", &response, &[]).unwrap_or_else(|f| panic!("{f}"));
    let at = table.columns.iter().position(|name| name == "mag(Rc.out)").unwrap_or_else(|| panic!("{:?}", table.columns));
    assert!(matches!(&table.rows[0][at], TableCell::Real(magnitude) if *magnitude > 0.99), "{:?}", table.rows[0]);

    let rest = RequestOverrides { analysis: Some("op".into()), print: vec!["out".into()], ..RequestOverrides::default() };
    // a param of the top, by its bare name and in full
    for (path, text, sections) in [("sections", "2", 2.0), ("sections", "3", 3.0), ("Ladder.sections", "4", 4.0)] {
        let mut session = ContractRun::session("batch_ladder.msl", &rest, &[(path, text)]).unwrap_or_else(|f| panic!("{text}: {f}"));
        let structural = session.metadata().params.iter().any(|param| param.path == "Ladder.sections" && param.structure == piperine_api::ParamStructure::Whole);
        assert!(structural, "`sections` chooses the structure");
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{text}: {f}"));
        let point = Point::new("batch_ladder", "v(out)", Coordinate::OperatingPoint);
        ToleranceContract::DC_VOLTAGE.assert(&point, 1.0 / (sections + 1.0), ContractRun::last(&table, "value"));
    }
}
