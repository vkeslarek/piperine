//! The gradients of designs with no event against their closed forms and the finite difference, from source through a session (`tests/e2e/gradients/`).

use std::path::Path;

use piperine_api::{Failure, GradientEntry, Gradients, NoGradient, Project, Record, RecordField, RequestOverrides, Session, Table};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::sinks::Kept;

/// One run of the package `tests/e2e/gradients/`, with the keys a test adds to it.
#[derive(Clone)]
pub struct GradientRun {
    /// The run's name in the manifest.
    run: &'static str,
    /// The keys the test gives.
    overrides: RequestOverrides,
}

impl GradientRun {
    /// The relative tolerance of a pinned run (`pinned`).
    pub const PINNED_RELATIVE: f64 = 1e-11;
    /// The tolerance of a potential of a pinned run, volts: how far past its level a crossing may land.
    pub const PINNED_POTENTIAL: f64 = 1e-11;
    /// The tick of a run, seconds: how finely an event lands.
    pub const TICK: f64 = 1e-15;

    /// The run `run` as its manifest writes it.
    pub fn new(run: &'static str) -> GradientRun {
        GradientRun { run, overrides: RequestOverrides::default() }
    }

    /// The run keys, given by `set` on the request.
    pub fn keys(mut self, set: impl FnOnce(&mut RequestOverrides)) -> GradientRun {
        set(&mut self.overrides);
        self
    }

    /// The run with the derivatives by `params`, each a full path.
    pub fn by(self, params: &[&str]) -> GradientRun {
        self.keys(|keys| keys.gradients = params.iter().map(|param| param.to_string()).collect())
    }

    /// The run with `param` at `value`.
    pub fn with(self, param: &str, value: f64) -> GradientRun {
        self.keys(|keys| keys.params.push((param.to_string(), value)))
    }

    /// The run with `step` as its largest step.
    pub fn stepped(self, step: f64) -> GradientRun {
        self.keys(|keys| keys.max_step = Some(step))
    }

    /// The run on a grid `step` pins and with solves as good as `f64` allows, for a difference of whole runs. The tolerance of a flow is
    /// 1 A, so that the truncation test, which takes the larger of its bounds, never shortens a step; the designs are linear, so a solve is
    /// exact whatever the tolerances, and they only say when it is believed.
    pub fn pinned(self, step: f64) -> GradientRun {
        self.stepped(step).keys(|keys| {
            keys.reltol = Some(GradientRun::PINNED_RELATIVE);
            keys.vntol = Some(GradientRun::PINNED_POTENTIAL);
            keys.abstol = Some(1.0);
            keys.ttol = Some(GradientRun::TICK);
        })
    }

    /// The run made, or the failure of its request, its opening or its run.
    fn attempt(&self) -> Result<GradientResult, Failure> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/gradients");
        let project = Project::at(&directory)?;
        let spec = project.request(Some(self.run), &self.overrides)?;
        let mut session = Session::open(&project, &spec, &HostRun::settings())?;
        let mut kept = Kept::default();
        let table = session.run(&mut kept)?;
        Ok(GradientResult { run: self.run, table, gradients: session.outcome().gradients.clone(), records: kept.0 })
    }

    /// The run made; a failure panics naming the run.
    pub fn finish(&self) -> GradientResult {
        self.attempt().unwrap_or_else(|failure| panic!("{}: {failure}", self.run))
    }

    /// The code and the message of the failure the run must end with.
    pub fn refusal(&self) -> (String, String) {
        match self.attempt() {
            Ok(result) => panic!("{}: a refusal, found {:?}", self.run, result.gradients),
            Err(failure) => (failure.code().map(|code| code.as_str().to_string()).unwrap_or_default(), failure.to_string()),
        }
    }
}

/// A real field of a record: the instance that emits it, its stream and its name.
#[derive(Clone, Copy, Debug)]
pub struct RealField {
    /// The full path of the instance.
    pub instance: &'static str,
    /// The stream.
    pub stream: &'static str,
    /// The field.
    pub name: &'static str,
}

impl RealField {
    /// The field `name` of the stream `stream` of `instance`.
    pub const fn new(instance: &'static str, stream: &'static str, name: &'static str) -> RealField {
        RealField { instance, stream, name }
    }
}

/// What a run gave: its table, its derivatives and its records.
pub struct GradientResult {
    /// The run's name.
    run: &'static str,
    /// The table.
    pub table: Table,
    /// The derivatives, `None` for a run asked for none.
    gradients: Option<Gradients>,
    /// The records, in the order of the run.
    pub records: Vec<Record>,
}

impl GradientResult {
    /// The entries of the run.
    pub fn entries(&self) -> &[GradientEntry] {
        &self.gradients.as_ref().unwrap_or_else(|| panic!("{}: no gradients", self.run)).entries
    }

    /// The one entry of `field` by `param`.
    fn entry(&self, field: RealField, param: &str) -> &GradientEntry {
        let mut found = self.entries().iter().filter(|entry| entry.instance == field.instance && entry.stream == field.stream && entry.field == field.name && entry.param == param);
        match (found.next(), found.next()) {
            (Some(entry), None) => entry,
            _ => panic!("{}: not one entry of {field:?} by `{param}` in {:?}", self.run, self.entries()),
        }
    }

    /// `d(field)/d(param)`; a missing one panics with its reason.
    pub fn derivative(&self, field: RealField, param: &str) -> f64 {
        match &self.entry(field, param).value {
            Ok(value) => *value,
            Err(reason) => panic!("{}: d({field:?})/d({param}) is missing: {reason}", self.run),
        }
    }

    /// Why `d(field)/d(param)` is missing; a number panics.
    pub fn missing(&self, field: RealField, param: &str) -> &NoGradient {
        match &self.entry(field, param).value {
            Err(reason) => reason,
            Ok(value) => panic!("{}: d({field:?})/d({param}) has no derivative, found {value:e}", self.run),
        }
    }

    /// Holds `d(field)/d(param)` to `expected` under `GRADIENT`.
    pub fn holds(&self, field: RealField, param: &str, expected: f64) {
        let quantity = format!("d({}.{}.{})/d({param})", field.instance, field.stream, field.name);
        let actual = self.derivative(field, param);
        eprintln!("{} {quantity}: expected {expected:e}, piperine {actual:e}, relative error {:e}", self.run, actual / expected - 1.0);
        ToleranceContract::GRADIENT.assert(&Point::new(self.run, &quantity, Coordinate::OperatingPoint), expected, actual);
    }

    /// Holds `d(field)/d(param)` to `expected` under `GRADIENT`, or to `E0808` where the run does not resolve it, which it does if `resolved`.
    pub fn holds_or_is_refused(&self, field: RealField, param: &str, expected: f64, resolved: bool) {
        match &self.entry(field, param).value {
            Err(reason) if !resolved => {
                eprintln!("{} {field:?} by {param}: expected {expected:e}, refused", self.run);
                assert_eq!(reason.code(), "E0808", "{param}: {reason}");
            }
            _ => self.holds(field, param, expected),
        }
    }

    /// The value of the one record of `field`.
    pub fn value(&self, field: RealField) -> f64 {
        let mut found = self.records.iter().filter(|record| record.instance == field.instance && record.stream == field.stream);
        let (Some(record), None) = (found.next(), found.next()) else { panic!("{}: not one record of {field:?} in {:?}", self.run, self.records) };
        match record.fields.iter().find(|(name, _)| name == field.name) {
            Some((_, RecordField::Real(value))) => *value,
            other => panic!("{}: {field:?} is a real field, found {other:?}", self.run),
        }
    }

    /// The real cells of the column `name`, one for each row.
    pub fn column(&self, name: &str) -> Vec<f64> {
        let at = self.table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("{}: no column `{name}` in {:?}", self.run, self.table.columns));
        self.table.rows.iter().map(|row| HostRun::real(&row[at])).collect()
    }
}

/// The central difference of whole runs (design.md, "Oracles"): the derivative of a response at a point, and a bound of its own error. It
/// reads what the runs give and nothing of the code it judges.
#[derive(Clone, Copy, Debug)]
pub struct FiniteDifference {
    /// The difference over the smaller step.
    pub estimate: f64,
    /// How far the estimate can be from the derivative.
    pub bound: f64,
}

impl FiniteDifference {
    /// The larger step, relative to the point; the smaller is half of it.
    const STEP: f64 = 1e-3;

    /// The derivative of `response` at `point`, each reading of which is off by at most `noise`. With `g(s)` the difference over `s`, whose
    /// truncation goes with `s^2`: `g(S) - g(S/2)` is three quarters of the truncation of `g(S)`, so `4/3 |g(S) - g(S/2)|` is all of it, and
    /// the two readings of the smaller difference add `2 noise / (2 S/2) = 2 noise / S`.
    pub fn of(point: f64, noise: f64, mut response: impl FnMut(f64) -> f64) -> FiniteDifference {
        let step = FiniteDifference::STEP * point.abs();
        let mut over = |half_width: f64| (response(point + half_width) - response(point - half_width)) / (2.0 * half_width);
        let (coarse, estimate) = (over(step), over(step / 2.0));
        FiniteDifference { estimate, bound: 4.0 / 3.0 * (coarse - estimate).abs() + 2.0 * noise / step }
    }

    /// Whether the difference can judge a derivative held to `GRADIENT`: its own error is under a tenth of that bound.
    pub fn is_an_oracle(&self) -> bool {
        self.bound < 0.1 * ToleranceContract::GRADIENT.reltol() * self.estimate.abs()
    }

    /// Holds `actual` to the difference under `GRADIENT`, once the difference has shown that it can judge.
    pub fn holds(&self, fixture: &str, quantity: &str, actual: f64) {
        eprintln!("{fixture} {quantity}: finite difference {:e} within {:e}, piperine {actual:e}, relative {:e}", self.estimate, self.bound, actual / self.estimate - 1.0);
        assert!(self.is_an_oracle(), "{fixture} {quantity}: the finite difference {:e} is no oracle, its own error may be {:e}", self.estimate, self.bound);
        ToleranceContract::GRADIENT.assert(&Point::new(fixture, quantity, Coordinate::OperatingPoint), self.estimate, actual);
    }
}

#[test]
fn the_difference_of_a_quadratic_is_exact() {
    // 3 p^2 + 2 p at p = 2: the central difference of a quadratic has no truncation, so both steps give 6 p + 2 = 14 but for rounding
    let difference = FiniteDifference::of(2.0, 0.0, |p| 3.0 * p * p + 2.0 * p);
    assert!((difference.estimate - 14.0).abs() < 1e-10, "{difference:?}");
    assert!(difference.is_an_oracle(), "{difference:?}");
    difference.holds("quadratic", "d/dp", 14.0);
}

#[test]
fn a_difference_with_a_large_error_is_no_oracle() {
    // exp(20 (p - 1)) at 1: the truncation over 1e-3 is (20e-3)^2 / 6 = 6.7e-5 of the derivative, over a tenth of GRADIENT (1e-5)
    let steep = FiniteDifference::of(1.0, 0.0, |p| (20.0 * (p - 1.0)).exp());
    assert!((steep.bound / steep.estimate - 6.7e-5).abs() < 0.1e-5, "{steep:?}");
    assert!(!steep.is_an_oracle(), "{steep:?}");
    // the line 2 p read to 1e-6: 2e-6 / 1e-3 / 2 = 1e-3 of the derivative
    let noisy = FiniteDifference::of(1.0, 1e-6, |p| 2.0 * p);
    assert!(!noisy.is_an_oracle(), "{noisy:?}");
    let judged = std::panic::catch_unwind(|| noisy.holds("noisy", "d/dp", 2.0));
    let message = judged.expect_err("a bad oracle fails even beside the right number");
    assert!(message.downcast_ref::<String>().is_some_and(|text| text.contains("is no oracle")), "it fails as an oracle");
}

/// The divider of `gradient_divider.msl`: 1 V over `r1 = 1k` and `r2`.
struct Divider;

impl Divider {
    /// The params, in the order the tests ask for them.
    const PARAMS: [&'static str; 3] = ["GradientDivider.r1.r", "GradientDivider.r2.r", "GradientDivider.source.dc"];
    /// The record of the output.
    const RATIO: RealField = RealField::new("GradientDivider", "ratio", "value");

    /// `dv/dr1 = -r2/(r1+r2)^2`, `dv/dr2 = r1/(r1+r2)^2` and `dv/d(dc) = r2/(r1+r2)`, at 1 V and `r1 = 1k`.
    fn derivatives(r2: f64) -> [f64; 3] {
        let sum = 1e3 + r2;
        [-r2 / (sum * sum), 1e3 / (sum * sum), r2 / sum]
    }
}

#[test]
fn the_ratio_of_a_divider_by_the_chain_rule() {
    // C9: -1.875e-4, 6.25e-5 and 0.75 at r2 = 3k, for the record and for the row of the table
    let result = GradientRun::new("divider").by(&Divider::PARAMS).finish();
    let expected = Divider::derivatives(3e3);
    assert_eq!(expected, [-1.875e-4, 6.25e-5, 0.75], "the numbers of the fixture's header");
    for (param, wanted) in Divider::PARAMS.into_iter().zip(expected) {
        result.holds(Divider::RATIO, param, wanted);
        let column = result.column(&format!("d(value)/d({param})"));
        assert_eq!(column.len(), 1, "one row, `mid`");
        ToleranceContract::GRADIENT.assert(&Point::new("divider", param, Coordinate::OperatingPoint), wanted, column[0]);
    }
}

#[test]
fn a_param_read_only_through_a_derived_param_is_not_zero() {
    // `half.upper.r = 2 unit`: dv/d(unit) = -2k / (2 unit + 1k)^2 = -2.2222e-4 at unit = 1k
    let result = GradientRun::new("derived").by(&["GradientDerived.half.unit"]).finish();
    let column = result.column("d(value)/d(GradientDerived.half.unit)");
    ToleranceContract::GRADIENT.assert(&Point::new("derived", "dv/d(unit)", Coordinate::OperatingPoint), -2e3 / 9e6, column[0]);
}

#[test]
fn each_point_of_a_sweep_has_its_gradients() {
    // C7: r2 at 1k, 2k and 3k, by every param, the swept one among them
    let result = GradientRun::new("divider_sweep").by(&Divider::PARAMS).finish();
    let swept = result.column("GradientDivider.r2.r");
    assert_eq!(swept, [1e3, 2e3, 3e3]);
    for (index, param) in Divider::PARAMS.into_iter().enumerate() {
        let column = result.column(&format!("d(GradientDivider.mid)/d({param})"));
        for (r2, actual) in swept.iter().zip(column) {
            ToleranceContract::GRADIENT.assert(&Point::new("divider_sweep", param, Coordinate::Sweep(*r2)), Divider::derivatives(*r2)[index], actual);
        }
    }
    // the entries pair with the records by position: per record one for each param, in the order of the key
    assert_eq!(result.entries().len(), 3 * result.records.len());
    for (record, entries) in result.records.iter().zip(result.entries().chunks(3)) {
        let point = record.point.as_ref().unwrap_or_else(|| panic!("a record of a sweep has its point: {record:?}"));
        for (index, entry) in entries.iter().enumerate() {
            assert_eq!((entry.param.as_str(), entry.time, entry.point.as_ref()), (Divider::PARAMS[index], None, Some(point)));
            let actual = entry.value.clone().unwrap_or_else(|reason| panic!("{reason}"));
            ToleranceContract::GRADIENT.assert(&Point::new("divider_sweep", "ratio", Coordinate::Sweep(point.value)), Divider::derivatives(point.value)[index], actual);
        }
    }
    for r2 in swept {
        assert!(result.records.iter().any(|record| record.point.as_ref().is_some_and(|point| point.value == r2)), "a record at {r2}");
    }
}

#[test]
fn last_accepted_has_the_sensitivity_of_the_point_before() {
    // C22: v(follower)(t_n) = k t_(n-1), so its derivative by k is t_(n-1), whatever the steps
    let result = GradientRun::new("last_accepted").by(&["GradientLastAccepted.source.k"]).finish();
    let (times, column) = (result.column("time"), result.column("d(GradientLastAccepted.follower)/d(GradientLastAccepted.source.k)"));
    assert!(times.len() >= 200, "a row per accepted point of T/200: {}", times.len());
    // nothing is accepted before the first point, and the one before the second is at time 0
    assert_eq!(&column[..2], &[0.0, 0.0]);
    for (previous, (time, actual)) in times.iter().zip(times.iter().zip(&column).skip(1)).skip(1) {
        ToleranceContract::GRADIENT.assert(&Point::new("last_accepted", "d(follower)/dk", Coordinate::Time(*time)), *previous, *actual);
    }
}

#[test]
fn a_cast_to_another_float_is_refused_by_name() {
    // the design runs; it is the request that is refused, and never answered with 0. Should the slope of a cast be given one day, the number is that of the
    // resistor without it: 1k/(1k + r)^2 = 2.5e-4 V/ohm at r = 1k
    GradientRun::new("cast_block").finish();
    let (code, message) = GradientRun::new("cast_block").by(&["GradientCastBlock.rounded.r"]).refusal();
    assert_eq!(code, "P0010", "{message}");
    assert!(message.contains("f32"), "it names the cast: {message}");
}

/// What a run gives for a value that follows a cast to another float in a reaction: no derivative, and the name of what was written.
struct CastCommit;

impl CastCommit {
    /// Holds the missing derivative of `field` by `param` to `P0010` that names `written`.
    fn holds(result: &GradientResult, field: RealField, param: &str, written: &str) {
        let reason = result.missing(field, param);
        assert_eq!(reason.code(), "P0010", "{param}: {reason}");
        assert!(reason.to_string().contains(written), "{param}: it names `{written}`: {reason}");
    }
}

#[test]
fn a_carrier_of_another_float_has_no_derivative_and_the_rest_keeps_its_own() {
    // the true derivative of the record is -1k/(2k)^2 = -2.5e-4 V/ohm, and the divider, which the carrier does not reach, has it in every row
    let upper = "GradientCastCarrier.upper.r";
    let result = GradientRun::new("cast_carrier").by(&[upper]).finish();
    CastCommit::holds(&result, RealField::new("GradientCastCarrier", "held", "value"), upper, "narrow");
    let column = result.column("d(GradientCastCarrier.mid)/d(GradientCastCarrier.upper.r)");
    assert!(!column.is_empty(), "a row per accepted point");
    for actual in column {
        ToleranceContract::GRADIENT.assert(&Point::new("cast_carrier", "d(mid)/d(upper)", Coordinate::OperatingPoint), -2.5e-4, actual);
    }
}

#[test]
fn a_cast_behind_a_callable_in_a_contribution_is_refused_by_name() {
    // through a closure that is called and through a function that is passed. Both sources give out their level: the number, should the slope of a cast be
    // given one day, is 1 for each
    GradientRun::new("cast_callable").finish();
    for instance in ["closure_source", "function_source"] {
        let (code, message) = GradientRun::new("cast_callable").by(&[&format!("GradientCastCallable.{instance}.level")]).refusal();
        assert_eq!(code, "P0010", "{instance}: {message}");
        assert!(message.contains("f32"), "it names the cast of {instance}: {message}");
    }
}

#[test]
fn a_potential_through_a_cast_in_a_contribution_has_no_derivative_and_the_rest_keeps_its_own() {
    // the resistance asked is not cast, and moves the potential that is: the run goes on, and what follows the cast has no derivative. The number, should the
    // slope of a cast be given one day, is that of the divider, -1k/(1k + r)^2 = -2.5e-4 V/ohm at r = 1k: one computed as if the cast were a constant is 0
    let [upper, beside] = ["GradientCastProbe.upper.r", "GradientCastProbe.beside.dc"];
    let result = GradientRun::new("cast_probe").by(&[upper, beside]).finish();
    let field = |name| RealField::new("GradientCastProbe", "point", name);
    let followed = RealField::new("GradientCastProbe", "cast", "followed");
    let reason = result.missing(followed, upper);
    assert_eq!(reason.code(), "P0010", "{reason}");
    assert!(reason.to_string().contains("potential"), "it names the read: {reason}");
    // the divider keeps its own, and the source beside it moves no potential that is cast: its numbers are all there
    for (name, by_upper, by_beside) in [("mid", -2.5e-4, 0.0), ("plain", 0.0, 1.0)] {
        result.holds(field(name), upper, by_upper);
        result.holds(field(name), beside, by_beside);
    }
    result.holds(followed, beside, 0.0);
}

#[test]
fn a_record_with_one_cast_value_loses_every_field() {
    // what D68 costs: `mid` alone has -2.5e-4 V/ohm (the test above), and beside `followed` in one `emit` it has none, for the reaction reads a value
    // with no derivative. By the source the cast does not follow both are a true 0
    let [upper, beside] = ["GradientCastProbe.upper.r", "GradientCastProbe.beside.dc"];
    let result = GradientRun::new("cast_probe").by(&[upper, beside]).finish();
    for name in ["mid", "followed"] {
        let field = RealField::new("GradientCastProbe", "together", name);
        let reason = result.missing(field, upper);
        assert_eq!(reason.code(), "P0010", "{name}: {reason}");
        assert_eq!(result.derivative(field, beside), 0.0, "{name}");
    }
}

#[test]
fn a_cast_behind_a_callable_in_a_commit_has_no_derivative_and_the_rest_keeps_its_own() {
    // both carriers hold their level, so the true derivative is 1: through a closure and through a function, each passed as a value. The source beside them
    // reaches no cast: 1 by its own voltage, and a true 0 by the levels
    let [closure, function, beside] = ["GradientCastCallable.closure_commit.level", "GradientCastCallable.function_commit.level", "GradientCastCallable.source.dc"];
    let result = GradientRun::new("cast_callable").by(&[closure, function, beside]).finish();
    let held = |stream| RealField::new("GradientCastCallable", stream, "value");
    CastCommit::holds(&result, held("closure"), closure, "held");
    CastCommit::holds(&result, held("function"), function, "held");
    result.holds(held("closure"), function, 0.0);
    result.holds(held("function"), closure, 0.0);
    for (param, expected) in [(closure, 0.0), (function, 0.0), (beside, 1.0)] {
        result.holds(RealField::new("GradientCastCallable", "held", "plain"), param, expected);
    }
}

#[test]
fn a_param_beside_a_cast_keeps_its_derivative() {
    // the same block with the other resistance asked: v = r/(upper + r), dv/d(upper) = -1k / (2k)^2, no cast on its way
    let result = GradientRun::new("cast_block").by(&["GradientCastBlock.upper.r"]).finish();
    let column = result.column("d(value)/d(GradientCastBlock.upper.r)");
    ToleranceContract::GRADIENT.assert(&Point::new("cast_block", "dv/d(upper)", Coordinate::OperatingPoint), -2.5e-4, column[0]);
}

#[test]
fn a_cast_to_an_integer_adds_a_true_zero() {
    // dc + trunc(dc) at 1.5: the whole part is constant around it, so the derivative is that of the first term, 1
    let result = GradientRun::new("cast_integer").by(&["GradientCastInteger.source.dc"]).finish();
    let column = result.column("d(value)/d(GradientCastInteger.source.dc)");
    ToleranceContract::GRADIENT.assert(&Point::new("cast_integer", "dv/d(dc)", Coordinate::OperatingPoint), 1.0, column[0]);
}

#[test]
fn a_closed_loop_buck_agrees_with_the_finite_difference() {
    // C21: the output at 50 us by the output capacitance, the inductance, the supply and the proportional gain, which reaches it through the
    // edge of each period and the carrier `integral` alone. An independent simulation of the same equations on the same grid gives
    // -2.3634e4 V/F, -4.1884e4 V/H, 0.37411 and 3.2410 V, and `4/3 |g(S) - g(S/2)|` of at most 5.0e-6 of each at 2 ns, where an oracle has to be under 1e-5.
    // The switch is a level because of that limit. With the ramp of a `D2A` of `tr = 20 ns` in its place the same simulation gives, for the four in this
    // order, 1.4e-4, 3.4e-4, 8.3e-5 and 1.1e-3 at 2 ns, and 2.4e-4, 4.3e-4, 4.7e-7 and 9.2e-5 at 1 ns: the first step on a ramp is of first order in a
    // source that has just begun to rise, and its length moves with the edge. The derivative through a `D2A` has a closed form instead:
    // `gradient_events::an_edge_through_a_converter_moves_with_its_instant_its_level_and_its_rise_time`.
    const OUTPUT: RealField = RealField::new("GradientBuck", "output", "value");
    const PARAMS: [(&str, f64); 4] = [("GradientBuck.storage.c", 22e-6), ("GradientBuck.filter.l", 22e-6), ("GradientBuck.supply.dc", 5.0), ("GradientBuck.regulator.kp", 50e-3)];
    // the output moves at most i/C = (5 V / 2 ohm) / 22 uF = 1.2e5 V/s, and an edge lands within a tick
    const SLOPE: f64 = 1.2e5;
    let pinned = GradientRun::new("buck").pinned(2e-9);
    let result = pinned.clone().by(&PARAMS.map(|(param, _)| param)).finish();
    let noise = GradientRun::PINNED_RELATIVE * result.value(OUTPUT).abs() + GradientRun::TICK * SLOPE;
    for (param, value) in PARAMS {
        let difference = FiniteDifference::of(value, noise, |moved| pinned.clone().with(param, moved).finish().value(OUTPUT));
        difference.holds("buck", param, result.derivative(OUTPUT, param));
    }
}
