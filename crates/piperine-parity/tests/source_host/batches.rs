//! A batch of the host library against closed forms: the response of a swept RC family, the spread and the yield of a
//! Monte Carlo divider, the optimum of a sized RC and the yield of a centred threshold. The fixtures are the batch tests' own (`piperine-api/tests/fixtures`); every expected
//! number is derived in the comment of its test, and every bound is `ToleranceContract`'s.

use std::f64::consts::{PI, SQRT_2, TAU};
use std::path::PathBuf;

use piperine_api::{
    Batch, BatchOptions, BatchReport, BatchSink, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, MonteCarloReport, Objective,
    Optimize, OptimizeReport, PointResult, Project, RequestOverrides, RunSpec, Spread, Sweep, SweepAxis, TableCell, Unwatched, Vary,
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
    let drawn = spread.report.yield_share.expect("a judged run");
    assert!((drawn - share).abs() <= bound, "yield {drawn}");
}

/// The reading of an optimization's report.
struct Best;

impl Best {
    /// The value of the param `path` at the best candidate.
    fn value(report: &OptimizeReport, path: &str) -> f64 {
        match report.best.iter().find(|(name, _)| name == path) {
            Some((_, value)) => *value,
            None => panic!("no `{path}` in {:?}", report.best),
        }
    }
}

#[test]
fn smo14_ac12_size_rc_reaches_its_closed_form_optimum() {
    // `bw_margin = 2e4 * 2 pi r c - 1` grows with the product `r c`, and `area_margin = 1 - (r / 2e4 + c / 2e-9) >= 0`
    // bounds the sum of `x = r / 2e4` and `y = c / 2e-9` by 1. The product `x y` under `x + y <= 1` is largest at
    // `x = y = 1/2`: `r = 1e4`, `c = 1e-9`, and there the margin is `2e4 * 2 pi * 1e-5 - 1`
    let (resistance, capacitance) = (1e4, 1e-9);
    let fixture = BatchFixture::built("batch_size_rc.msl", BatchFixture::transient(&[]));
    let optimize = Optimize {
        vary: vec!["r".into(), "c".into()],
        objectives: vec!["bw_margin".into()],
        constraints: vec!["area_margin".into()],
        combine: Combine::WorstMargin,
        method: Method::NelderMead,
        objective: Objective::Targets,
        max_iterations: 400,
    };
    let report = optimize.run(&fixture.design, &fixture.spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("optimize: {f}"));
    let at = Point::new("batch_size_rc", "r", Coordinate::OperatingPoint);
    ToleranceContract::OPTIMUM.assert(&at, resistance, Best::value(&report, "SizeRc.r"));
    let at = Point::new("batch_size_rc", "c", Coordinate::OperatingPoint);
    ToleranceContract::OPTIMUM.assert(&at, capacitance, Best::value(&report, "SizeRc.c"));
    let at = Point::new("batch_size_rc", "bw_margin", Coordinate::OperatingPoint);
    let margin = report.margins.iter().find(|(name, _)| name == "bw_margin").unwrap_or_else(|| panic!("no `bw_margin` in {:?}", report.margins)).1;
    ToleranceContract::OPTIMUM.assert(&at, 2e4 * TAU * resistance * capacitance - 1.0, margin);
}

/// The centring of the comparator's threshold: 400 draws of its offset, seed 11, at every candidate.
struct Centring {
    /// `batch_centre` with its transient.
    fixture: BatchFixture,
    /// The draws of the offset, the same at every candidate.
    monte_carlo: MonteCarlo,
}

impl Centring {
    /// The draws each candidate takes.
    const DRAWS: u32 = 400;

    /// The fixture and its draws.
    fn new() -> Centring {
        let offset = Vary { param: "cmp.offset".into(), distribution: Distribution::Normal { spread: Spread::Absolute(0.01) }, per: DrawScope::Instance };
        let monte_carlo = MonteCarlo { draws: Centring::DRAWS, seed: 11, vary: vec![offset], constraints: Vec::new() };
        Centring { fixture: BatchFixture::built("batch_centre.msl", BatchFixture::transient(&[])), monte_carlo }
    }

    /// The yield with the threshold at `threshold`.
    fn share_at(&self, threshold: f64) -> f64 {
        let spec = self.fixture.spec.with_values(&self.fixture.design, &[("vth".to_string(), HostValue::Real(threshold))]).unwrap_or_else(|f| panic!("vth = {threshold}: {f}"));
        let report = self.monte_carlo.run(&self.fixture.design, &spec, &BatchOptions::default(), &mut Unwatched);
        report.unwrap_or_else(|f| panic!("vth = {threshold}: {f}")).yield_share.expect("a judged run")
    }

    /// The optimization of the yield over `vth`, as the request of `mc` with `objective = "yield"` runs it.
    fn centred(&self) -> OptimizeReport {
        let optimize = Optimize {
            vary: vec!["vth".into()],
            objectives: Vec::new(),
            constraints: Vec::new(),
            combine: Combine::WorstMargin,
            method: Method::NelderMead,
            objective: Objective::Yield,
            max_iterations: 200,
        };
        let mut spec = self.fixture.spec.clone();
        spec.monte_carlo = Some(self.monte_carlo.clone());
        spec.optimize = Some(optimize);
        let batch = match Batch::of(&spec) {
            Ok(Some(batch)) => batch,
            other => panic!("an optimization of a yield, found {other:?}"),
        };
        match batch.run(&self.fixture.design, &spec, &BatchOptions::default(), &mut Unwatched) {
            Ok(BatchReport::Optimize(report)) => report,
            other => panic!("the report of an optimization, found {other:?}"),
        }
    }
}

#[test]
fn smo15_ac1_centring_raises_the_yield_to_its_closed_form() {
    // a draw passes when `|vth + offset - 0.5| < 0.015` with `offset` normal of `sd = 0.01`. The share is largest with
    // `vth` at 0.5, the window then 1.5 `sd` to each side: `erf(1.5 / sqrt(2))`
    let share = 0.866_385_597_462_283_8;
    let centring = Centring::new();
    let report = centring.centred();
    let (at_start, at_best) = (centring.share_at(0.49), centring.share_at(Best::value(&report, "Centre.vth")));
    assert!(at_best >= at_start, "the yield went from {at_start} to {at_best}");
    let bound = ToleranceContract::STATISTICAL_STANDARD_ERRORS * (share * (1.0 - share) / f64::from(Centring::DRAWS)).sqrt();
    assert!((at_best - share).abs() <= bound, "yield {at_best}");
}
