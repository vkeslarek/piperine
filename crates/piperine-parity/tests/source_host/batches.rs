//! A batch of the host library against closed forms: the response of a swept RC family, and the spread and the yield
//! of a Monte Carlo divider. The fixtures are the batch tests' own (`piperine-api/tests/fixtures`); every expected
//! number is derived in the comment of its test, and every bound is `ToleranceContract`'s.

use std::f64::consts::{PI, SQRT_2};
use std::path::PathBuf;

use piperine_api::{
    BatchOptions, BatchSink, CompiledDesign, Distribution, DrawScope, Failure, HostValue, MonteCarlo, MonteCarloReport, PointResult, Project, RequestOverrides, RunSpec,
    Spread, Sweep, SweepAxis, TableCell, Unwatched, Vary,
};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;

/// One fixture of the batch tests, built once with the request its test runs.
struct BatchFixture {
    /// The design every point of the test opens a session of.
    design: CompiledDesign,
    /// The request, with no batch key.
    spec: RunSpec,
}

impl BatchFixture {
    /// The fixture `name` built for the request of `overrides`; a failure panics naming the fixture.
    fn built(name: &str, overrides: RequestOverrides) -> BatchFixture {
        let file: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "piperine-api", "tests", "fixtures", name].iter().collect();
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{name}: {f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{name}: {f}"));
        let design = CompiledDesign::build(&project, &spec, &HostRun::settings()).unwrap_or_else(|f| panic!("{name}: {f}"));
        BatchFixture { design, spec }
    }

    /// A transient to 2 us, past the instant at which the fixtures judge themselves (1 us), printing `print`.
    fn transient(print: &[&str]) -> RequestOverrides {
        let print = print.iter().map(|signal| signal.to_string()).collect();
        RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), print, ..RequestOverrides::default() }
    }
}

/// The spread of the divider: 1000 draws of two resistors, 1 % normal each, seed 7.
struct DividerSpread {
    /// The report of the run.
    report: MonteCarloReport,
    /// The middle node of each draw, in the order of the draws.
    voltages: Vec<f64>,
}

/// A sink that keeps the last printed `out` of each draw of the divider.
#[derive(Default)]
struct MiddleVoltages(Vec<f64>);

impl BatchSink for MiddleVoltages {
    fn point(&mut self, index: u32, _: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let table = &result.as_ref().unwrap_or_else(|f| panic!("draw {index}: {f}")).table;
        let column = table.columns.iter().position(|name| name == "Divider.out").unwrap_or_else(|| panic!("no `Divider.out` in {:?}", table.columns));
        match table.rows.last().map(|row| &row[column]) {
            Some(TableCell::Real(voltage)) => self.0.push(*voltage),
            other => panic!("draw {index}: a voltage, found {other:?}"),
        }
    }
}

impl DividerSpread {
    /// The draws the run takes.
    const DRAWS: u32 = 1000;

    /// The standard deviation of `v = r2 / (r1 + r2)` to first order, with `r1 = r2 = r` and each resistor's standard
    /// deviation `0.01 r`: the derivatives are `-1 / (4 r)` by `r1` and `1 / (4 r)` by `r2`, and two independent
    /// errors add in quadrature, so it is `sqrt(2) * 0.01 r / (4 r)`.
    const DEVIATION: f64 = SQRT_2 * 0.01 / 4.0;

    /// The run.
    fn run() -> DividerSpread {
        let fixture = BatchFixture::built("batch_divider.msl", BatchFixture::transient(&["out"]));
        let resistors = Vary { param: "Resistor::r".into(), distribution: Distribution::Normal { spread: Spread::Relative(0.01) }, per: DrawScope::Instance };
        let monte_carlo = MonteCarlo { draws: DividerSpread::DRAWS, seed: 7, vary: vec![resistors], constraints: Vec::new() };
        let mut voltages = MiddleVoltages::default();
        let report = monte_carlo.run(&fixture.design, &fixture.spec, &BatchOptions::default(), &mut voltages).unwrap_or_else(|f| panic!("monte carlo: {f}"));
        DividerSpread { report, voltages: voltages.0 }
    }
}

#[test]
fn smo01_each_family_matches_the_rc_closed_form() {
    // A low-pass of `r` into `c` has `H = 1 / (1 + j 2 pi f r c)`: magnitude `1 / sqrt(1 + (2 pi f r c)^2)`, phase
    // `-atan(2 pi f r c)`. `batch_family` has `c = 1 nF`; the axis takes `r` over 1, 2 and 4 kOhm.
    let resistances = [1e3, 2e3, 4e3];
    let capacitance = 1e-9;
    let response = RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e7), per_decade: Some(10), print: vec!["out".into()], ..RequestOverrides::default() };
    let fixture = BatchFixture::built("batch_family.msl", response);
    let axis = SweepAxis::Values { param: "r1.r".into(), values: resistances.map(HostValue::Real).to_vec() };
    let table = Sweep { axes: vec![axis] }.run(&fixture.design, &fixture.spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("sweep: {f}"));

    // the columns are the axis, then `freq`, `mag` and `phase` in degrees; four decades of 10 points and both ends
    let points = 41;
    assert_eq!(table.columns, ["Rc.r1.r", "freq", "mag(Rc.out)", "phase(Rc.out)"]);
    assert_eq!(table.rows.len(), resistances.len() * points);
    for (index, row) in table.rows.iter().enumerate() {
        let (resistance, frequency) = (HostRun::real(&row[0]), HostRun::real(&row[1]));
        assert_eq!(resistance, resistances[index / points], "row {index}: the rows of a point are together, in the order of the values");
        let product = 2.0 * PI * frequency * resistance * capacitance;
        let magnitude = 1.0 / (1.0 + product * product).sqrt();
        let at = Point::new("batch_family", "|v(out)|", Coordinate::Frequency(frequency));
        ToleranceContract::AC_MAGNITUDE.assert(&at, magnitude, HostRun::real(&row[2]));
        if ToleranceContract::phase_applies(magnitude) {
            let at = Point::new("batch_family", "arg v(out)", Coordinate::Frequency(frequency));
            ToleranceContract::AC_PHASE.assert(&at, -product.atan(), HostRun::real(&row[3]).to_radians());
        }
    }
}

#[test]
fn smo04_the_divider_spread_matches_its_closed_form() {
    // the mean of `r2 / (r1 + r2)` over symmetric errors is 0.5 and its standard deviation `DividerSpread::DEVIATION`,
    // 0.0035355339; from `N` draws the sample mean has the standard error `sd / sqrt(N)` and the sample standard
    // deviation `sd / sqrt(2 (N - 1))`
    let spread = DividerSpread::run();
    let draws = f64::from(DividerSpread::DRAWS);
    assert_eq!(spread.voltages.len(), DividerSpread::DRAWS as usize);
    for (draw, voltage) in spread.report.draws.iter().zip(&spread.voltages) {
        // each draw's voltage is the divider of the resistances the report says it drew
        let [first, second] = ["Divider.r1.r", "Divider.r2.r"].map(|path| match draw.values.iter().find(|(name, _)| name == path) {
            Some((_, value)) => *value,
            None => panic!("draw {}: no `{path}` in {:?}", draw.index, draw.values),
        });
        let at = Point::new("batch_divider", "v(out)", Coordinate::Sweep(f64::from(draw.index)));
        ToleranceContract::DC_VOLTAGE.assert(&at, second / (first + second), *voltage);
    }
    let mean = spread.voltages.iter().sum::<f64>() / draws;
    let deviation = (spread.voltages.iter().map(|voltage| (voltage - mean).powi(2)).sum::<f64>() / (draws - 1.0)).sqrt();
    let errors = ToleranceContract::STATISTICAL_STANDARD_ERRORS;
    assert!((mean - 0.5).abs() <= errors * DividerSpread::DEVIATION / draws.sqrt(), "mean {mean}");
    assert!((deviation - DividerSpread::DEVIATION).abs() <= errors * DividerSpread::DEVIATION / (2.0 * (draws - 1.0)).sqrt(), "standard deviation {deviation}");
}

#[test]
fn smo08_the_divider_yield_matches_its_closed_form() {
    // a draw passes when `|v - 0.5| < 0.005`; `v` is normal around 0.5 with `sd = sqrt(2) * 0.01 / 4`, so the share is
    // `erf(0.005 / (sd sqrt(2)))`, and `sd sqrt(2) = 0.005`: `erf(1)`
    let share = 0.842_700_792_949_714_9;
    let spread = DividerSpread::run();
    let bound = ToleranceContract::STATISTICAL_STANDARD_ERRORS * (share * (1.0 - share) / f64::from(DividerSpread::DRAWS)).sqrt();
    assert!((spread.report.yield_share - share).abs() <= bound, "yield {}", spread.report.yield_share);
}
