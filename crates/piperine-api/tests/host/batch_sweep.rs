//! A sweep over several axes: its grid, its one table, and each point equal to the same request run alone. Lane B.

use std::path::Path;

use piperine_api::{
    BatchOptions, BatchSink, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, Objective, Optimize, PointResult, Project, RequestOverrides, RunSpec, Sweep, SweepAxis,
    Table, TableCell, TargetMargin, Unwatched, Vary,
};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// What a sink was handed for one point: its number, and its table or the code of why it has none.
struct SeenPoint {
    index: u32,
    result: Result<Table, String>,
}

/// A sink that keeps every point.
#[derive(Default)]
struct SeenPoints(Vec<SeenPoint>);

impl BatchSink for SeenPoints {
    fn point(&mut self, index: u32, _values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let result = match result {
            Ok(point) => Ok(point.table.clone()),
            Err(Failure::Host { code, .. }) => Err(code.to_string()),
            Err(other) => Err(other.to_string()),
        };
        self.0.push(SeenPoint { index, result });
    }
}

/// The designs and sweeps these tests read.
struct SweptFixture {
    spec: RunSpec,
    design: CompiledDesign,
}

impl SweptFixture {
    /// The fixture `name` built for the request `overrides`.
    fn of(name: &str, overrides: &RequestOverrides) -> SweptFixture {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, overrides).unwrap_or_else(|f| panic!("{f}"));
        let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        SweptFixture { spec, design }
    }

    /// An `ac` run from 1 kHz to 100 kHz, two points per decade, printing `out`.
    fn response() -> RequestOverrides {
        RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e5), per_decade: Some(2), print: vec!["out".into()], ..RequestOverrides::default() }
    }

    /// The table of the sweep over `axes`, and the points `sink` saw.
    fn sweep(&self, axes: Vec<SweepAxis>, sink: &mut dyn BatchSink) -> Result<Table, Failure> {
        Sweep { axes }.run(&self.design, &self.spec, &BatchOptions::default(), sink)
    }

    /// The table of the run alone with `values` as params.
    fn alone(&self, values: &[(&str, HostValue)]) -> Table {
        let values: Vec<(String, HostValue)> = values.iter().map(|(path, value)| (path.to_string(), value.clone())).collect();
        let spec = self.spec.with_values(&self.design, &values).unwrap_or_else(|f| panic!("{f}"));
        let design = self.design.variant(&spec).unwrap_or_else(|f| panic!("{f}"));
        let mut session = design.session(&spec).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The values of the axis `param`.
    fn values(param: &str, reals: &[f64]) -> SweepAxis {
        SweepAxis::Values { param: param.into(), values: reals.iter().map(|value| HostValue::Real(*value)).collect() }
    }

    /// The rows of `table` whose first cells are `leading`, without them.
    fn family(table: &Table, leading: &[f64]) -> Vec<Vec<TableCell>> {
        table
            .rows
            .iter()
            .filter(|row| leading.iter().zip(row.iter()).all(|(value, cell)| SweptFixture::same(&TableCell::Real(*value), cell)))
            .map(|row| row[leading.len()..].to_vec())
            .collect()
    }

    /// Whether two cells are the same, a real bit for bit.
    fn same(one: &TableCell, other: &TableCell) -> bool {
        match (one, other) {
            (TableCell::Real(one), TableCell::Real(other)) => one.to_bits() == other.to_bits(),
            (one, other) => one == other,
        }
    }

    /// Whether two lists of rows are the same, every real bit for bit.
    fn same_rows(one: &[Vec<TableCell>], other: &[Vec<TableCell>]) -> bool {
        one.len() == other.len() && one.iter().zip(other).all(|(one, other)| one.len() == other.len() && one.iter().zip(other).all(|(one, other)| SweptFixture::same(one, other)))
    }

    /// The reals of the column `at` of `rows`.
    fn reals(rows: &[Vec<TableCell>], at: usize) -> Vec<f64> {
        rows.iter()
            .map(|row| match &row[at] {
                TableCell::Real(value) => *value,
                other => panic!("a real, found {other:?}"),
            })
            .collect()
    }

    /// Where `table` has the column whose name ends with `column`.
    fn column(table: &Table, column: &str) -> usize {
        table.columns.iter().position(|name| name.ends_with(column)).unwrap_or_else(|| panic!("no `{column}` in {:?}", table.columns))
    }
}

#[test]
fn smo01_ac1_two_axes_give_the_product_outermost_first() {
    let fixture = SweptFixture::of("batch_family.msl", &SweptFixture::response());
    let axes = vec![SweptFixture::values("r1.r", &[1e3, 2e3]), SweptFixture::values("c1.c", &[1e-9, 2e-9])];
    let mut seen = SeenPoints::default();
    let table = fixture.sweep(axes, &mut seen).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[..2], ["Rc.r1.r".to_string(), "Rc.c1.c".to_string()]);
    assert_eq!(seen.0.iter().map(|point| point.index).collect::<Vec<_>>(), [0, 1, 2, 3]);

    let mut rows = Vec::new();
    for (r, c) in [(1e3, 1e-9), (1e3, 2e-9), (2e3, 1e-9), (2e3, 2e-9)] {
        let alone = fixture.alone(&[("Rc.r1.r", HostValue::Real(r)), ("Rc.c1.c", HostValue::Real(c))]);
        assert_eq!(table.columns[2..], alone.columns[..]);
        let family = SweptFixture::family(&table, &[r, c]);
        assert!(SweptFixture::same_rows(&family, &alone.rows.to_vec()), "r = {r}, c = {c}: {family:?} and {:?}", alone.rows);
        rows.extend(alone.rows.into_iter().map(|row| [vec![TableCell::Real(r), TableCell::Real(c)], row].concat()));
    }
    assert!(SweptFixture::same_rows(&table.rows.to_vec(), &rows), "the families in the order of the grid");
}

#[test]
fn smo01_ac2_the_dc_sweep_is_the_innermost_axis() {
    let dc = RequestOverrides {
        analysis: Some("dc".into()),
        sweep: Some("v1.dc".into()),
        from: Some(0.0),
        to: Some(1.0),
        step: Some(0.5),
        print: vec!["out".into()],
        ..RequestOverrides::default()
    };
    let fixture = SweptFixture::of("batch_divider.msl", &dc);
    let table = fixture.sweep(vec![SweptFixture::values("r1.r", &[1e3, 3e3])], &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[..2], ["Divider.r1.r".to_string(), "Divider.v1.dc".to_string()]);
    assert_eq!(SweptFixture::reals(&table.rows.to_vec(), 0), [1e3, 1e3, 1e3, 3e3, 3e3, 3e3]);
    assert_eq!(SweptFixture::reals(&table.rows.to_vec(), 1), [0.0, 0.5, 1.0, 0.0, 0.5, 1.0]);
    let out = SweptFixture::column(&table, "out");
    for (row, value) in SweptFixture::reals(&table.rows.to_vec(), out).into_iter().enumerate() {
        // r2 is 1 kohm: the middle is the source times r2 / (r1 + r2)
        let (r1, source) = ([1e3, 3e3][row / 3], [0.0, 0.5, 1.0][row % 3]);
        let point = Point::new("batch_divider", "v(out)", Coordinate::Sweep(source));
        ToleranceContract::DC_VOLTAGE.assert(&point, source * 1e3 / (r1 + 1e3), value);
    }
}

#[test]
fn smo01_ac3_values_are_taken_in_the_order_given() {
    let fixture = SweptFixture::of("batch_family.msl", &SweptFixture::response());
    let table = fixture.sweep(vec![SweptFixture::values("r1.r", &[4e3, 1e3, 2e3])], &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    let mut order = SweptFixture::reals(&table.rows.to_vec(), 0);
    order.dedup();
    assert_eq!(order, [4e3, 1e3, 2e3]);
    for r in order {
        let alone = fixture.alone(&[("Rc.r1.r", HostValue::Real(r))]);
        assert!(SweptFixture::same_rows(&SweptFixture::family(&table, &[r]), &alone.rows.to_vec()), "r = {r}");
    }

    let rest = RequestOverrides { analysis: Some("op".into()), print: vec!["out".into()], ..RequestOverrides::default() };
    let ladder = SweptFixture::of("batch_ladder.msl", &rest);
    let sections = SweepAxis::Values { param: "Ladder.sections".into(), values: vec![HostValue::Integer(3), HostValue::Integer(2)] };
    let table = ladder.sweep(vec![sections], &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.iter().map(|row| row[0].clone()).collect::<Vec<_>>(), [TableCell::Integer(3), TableCell::Integer(2)]);
    let out = SweptFixture::column(&table, "value");
    for (value, sections) in SweptFixture::reals(&table.rows.to_vec(), out).into_iter().zip([3.0, 2.0]) {
        let point = Point::new("batch_ladder", "v(out)", Coordinate::OperatingPoint);
        ToleranceContract::DC_VOLTAGE.assert(&point, 1.0 / (sections + 1.0), value);
    }
}

#[test]
fn smo02_ac6_an_axis_of_no_param_is_e0801_before_any_point() {
    let fixture = SweptFixture::of("batch_family.msl", &SweptFixture::response());
    let mut seen = SeenPoints::default();
    match fixture.sweep(vec![SweptFixture::values("r1.r", &[1e3]), SweptFixture::values("r9.r", &[1e3])], &mut seen) {
        Err(Failure::Host { code: "E0801", message }) => assert!(message.contains("`r9.r`"), "{message}"),
        other => panic!("E0801, found {other:?}"),
    }
    assert!(seen.0.is_empty(), "no point ran");
}

#[test]
fn smo02_ac8_a_point_failing_where_is_skipped_with_e0802() {
    let transient = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), print: vec!["out".into()], ..RequestOverrides::default() };
    let fixture = SweptFixture::of("batch_size_rc.msl", &transient);
    let mut seen = SeenPoints::default();
    let table = fixture.sweep(vec![SweptFixture::values("SizeRc.r", &[50.0, 2e3])], &mut seen).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(seen.0.iter().map(|point| point.index).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(seen.0[0].result, Err("E0802".to_string()));
    let alone = fixture.alone(&[("SizeRc.r", HostValue::Real(2e3))]);
    let handed = seen.0[1].result.as_ref().unwrap_or_else(|code| panic!("point 1 ran, found {code}"));
    assert!(SweptFixture::same_rows(&handed.rows.to_vec(), &alone.rows.to_vec()));
    assert!(SweptFixture::same_rows(&SweptFixture::family(&table, &[2e3]), &alone.rows.to_vec()));
    assert_eq!(table.rows.len(), alone.rows.len(), "the rows of `r = 2e3` alone");
}

#[test]
fn the_values_of_a_point_are_judged_together_in_either_order_of_the_axes() {
    // `v_release < v_pick`, from 1.2 and 2: a pick of 1 is taken beside a release of 0.5 and refused beside one of 1.5
    let rest = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["a".into()], ..RequestOverrides::default() };
    let fixture = SweptFixture::of("bounded_params.msl", &rest);
    let (pick, release) = (SweptFixture::values("t.v_pick", &[1.0]), SweptFixture::values("t.v_release", &[0.5, 1.5]));
    for axes in [vec![pick.clone(), release.clone()], vec![release, pick]] {
        let mut seen = SeenPoints::default();
        fixture.sweep(axes, &mut seen).unwrap_or_else(|f| panic!("{f}"));
        let ends: Vec<Option<&str>> = seen.0.iter().map(|point| point.result.as_ref().err().map(String::as_str)).collect();
        assert_eq!(ends, [None, Some("E0802")]);
    }
}

#[test]
fn a_value_no_point_can_take_is_refused_before_any_point_runs() {
    let rest = RequestOverrides { analysis: Some("op".into()), print: vec!["out".into()], ..RequestOverrides::default() };
    let fixture = SweptFixture::of("batch_ladder.msl", &rest);
    let listed = |param: &str, values: Vec<HostValue>| SweepAxis::Values { param: param.into(), values };
    // each bad value is the second of its axis: the first runs neither. `Ladder.last.r` is what `Ladder.r` gives it
    let faults = [
        (listed("r", vec![HostValue::Real(1e3), HostValue::Text("lots".into())]), "Ladder.r"),
        (listed("sections", vec![HostValue::Integer(2), HostValue::Integer(-1)]), "Ladder.sections"),
        (listed("sections", vec![HostValue::Real(2.0), HostValue::Real(2.5)]), "Ladder.sections"),
        (listed("last.r", vec![HostValue::Real(1e3)]), "Ladder.last.r"),
    ];
    for (axis, named) in faults {
        let mut seen = SeenPoints::default();
        match fixture.sweep(vec![axis], &mut seen) {
            Err(Failure::Host { code: "E0802", message }) => assert!(message.contains(named), "{message}"),
            other => panic!("{named}: E0802, found {other:?}"),
        }
        assert!(seen.0.is_empty(), "{named}: no point ran");
    }
}

/// A `dc` run of the divider that sweeps its source, printing `out`.
struct SteppedSource;

impl SteppedSource {
    /// The fixture under that run.
    fn fixture() -> SweptFixture {
        let stepped = RequestOverrides { analysis: Some("dc".into()), sweep: Some("v1.dc".into()), from: Some(0.0), to: Some(1.0), step: Some(0.5), print: vec!["out".into()], ..RequestOverrides::default() };
        SweptFixture::of("batch_divider.msl", &stepped)
    }

    /// Asserts that `refused`, a batch over the source, is a `P0010` that names it.
    fn assert_refused<R: std::fmt::Debug>(refused: Result<R, Failure>) {
        match refused {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`Divider.v1.dc`") && message.contains("`dc`"), "{message}"),
            other => panic!("P0010, found {other:?}"),
        }
    }
}

#[test]
fn the_param_a_dc_run_sweeps_is_no_axis_no_draw_and_no_searched_param() {
    let fixture = SteppedSource::fixture();
    let mut seen = SeenPoints::default();
    SteppedSource::assert_refused(fixture.sweep(vec![SweptFixture::values("r1.r", &[1e3]), SweptFixture::values("v1.dc", &[2.0])], &mut seen));
    let vary = vec![Vary { param: "v1.dc".into(), distribution: Distribution::Uniform { lo: 0.0, hi: 1.0 }, per: DrawScope::Instance }];
    let drawn = MonteCarlo { draws: 2, seed: 7, vary, constraints: Vec::new() };
    SteppedSource::assert_refused(drawn.run(&fixture.design, &fixture.spec, &BatchOptions::default(), &mut seen));
    let searched = Optimize {
        vary: vec!["v1.dc".into()],
        objectives: vec!["vout_margin".into()],
        constraints: Vec::new(),
        combine: Combine::default(),
        method: Method::default(),
        objective: Objective::default(),
        max_iterations: 1,
    };
    SteppedSource::assert_refused(searched.run(&fixture.design, &fixture.spec, &BatchOptions::default(), &mut seen));
    assert!(seen.0.is_empty(), "no point ran");
    // any other param goes with it: three rows for each of the two points
    let table = fixture.sweep(vec![SweptFixture::values("r1.r", &[1e3, 3e3])], &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 6);
}

#[test]
fn smo01_ac7_two_axes_that_name_one_param_are_p0010() {
    let rest = RequestOverrides { analysis: Some("op".into()), print: vec!["out".into()], ..RequestOverrides::default() };
    let fixture = SweptFixture::of("batch_divider.msl", &rest);
    let mut seen = SeenPoints::default();
    // by the path from the top and in full, it is one param
    match fixture.sweep(vec![SweptFixture::values("r1.r", &[1e3]), SweptFixture::values("Divider.r1.r", &[2e3])], &mut seen) {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`Divider.r1.r`") && message.contains("another axis"), "{message}"),
        other => panic!("P0010, found {other:?}"),
    }
    assert!(seen.0.is_empty(), "no point ran");
}

/// A sink that keeps the margin `picked` of each point.
#[derive(Default)]
struct PickedMargins(Vec<f64>);

impl BatchSink for PickedMargins {
    fn point(&mut self, index: u32, _values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let point = result.as_ref().unwrap_or_else(|f| panic!("point {index}: {f}"));
        self.0.push(TargetMargin::worst(point.verdict.targets(), "picked").unwrap_or_else(|| panic!("point {index} wrote no `picked`")));
    }
}

#[test]
fn smo01_ac3_a_flag_and_a_text_are_values_of_an_axis() {
    let rest = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() };
    let fixture = SweptFixture::of("batch_choice.msl", &rest);
    let flags = SweepAxis::Values { param: "raised".into(), values: vec![HostValue::Bool(true), HostValue::Bool(false)] };
    let texts = SweepAxis::Values { param: "corner".into(), values: vec![HostValue::Text("Fast".into()), HostValue::Text("Slow".into())] };
    let mut picked = PickedMargins::default();
    let table = fixture.sweep(vec![flags, texts], &mut picked).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[..2], ["Choice.raised".to_string(), "Choice.corner".to_string()]);
    let mut cells: Vec<Vec<TableCell>> = table.rows.iter().map(|row| row[..2].to_vec()).collect();
    cells.dedup();
    let cell = |raised: bool, corner: &str| vec![TableCell::Bool(raised), TableCell::Text(corner.into())];
    assert_eq!(cells, [cell(true, "Fast"), cell(true, "Slow"), cell(false, "Fast"), cell(false, "Slow")]);
    // 100 for the flag, 10 or 1 for the corner: exact sums
    assert_eq!(picked.0, [110.0, 101.0, 10.0, 1.0]);
}
