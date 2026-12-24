//! The gradients of edges closer together than the step that reads the jump of the first, which is retaken on what the later ones change, and the run they leave as it is (`tests/e2e/gradients/src/gradient_edges.msl`).

use crate::gradients::{GradientResult, GradientRun, RealField};

/// The time of the record of the capacitor, seconds.
const END: f64 = 2e-3;
/// The time constant of the RC the levels drive, seconds.
const TIME_CONSTANT: f64 = 1e-2;
/// The slope of the ramp, volts per second.
const SLOPE: f64 = 1e3;
/// The threshold landed on, half a tick of the ramp over 0.4025 V.
const LANDED: f64 = 0.4025000000005;
/// The time of its edge, seconds.
const START: f64 = 0.4025e-3;
/// The length of the step that reads its jump, seconds: a tenth of the 0.5 us before it.
const JUMP_STEP: f64 = 0.05e-6;

/// `dx(T)/dt` of the edge at `time` that adds `level`: `-L exp(-(T - t)/tau)/tau`.
struct Edge {
    /// What it adds, volts.
    level: f64,
    /// When, seconds.
    time: f64,
    /// The time constant of the RC, seconds.
    constant: f64,
}

impl Edge {
    /// An edge that adds `level` at `time` to the RC of the runs as they are written.
    fn new(level: f64, time: f64) -> Edge {
        Edge { level, time, constant: TIME_CONSTANT }
    }

    /// The derivative of the capacitor's voltage by the time of the edge.
    fn by_time(&self) -> f64 {
        -self.level * (-(END - self.time) / self.constant).exp() / self.constant
    }
}

/// The run `edges` with three thresholds.
struct Edges;

impl Edges {
    /// The thresholds.
    const PARAMS: [&'static str; 3] = ["GradientEdges.first.vth", "GradientEdges.second.vth", "GradientEdges.third.vth"];
    /// The slope of the ramp.
    const RATE: &'static str = "GradientEdges.source.k";
    /// What each edge adds, volts.
    const LEVELS: [f64; 3] = [1.0, -0.5, 0.25];
    /// The record of the capacitor.
    const VOLTAGE: RealField = RealField::new("GradientEdges", "end", "x");
    /// The records of the times of the edges.
    const TIMES: [RealField; 3] = [RealField::new("GradientEdges", "one", "t"), RealField::new("GradientEdges", "two", "t"), RealField::new("GradientEdges", "three", "t")];

    /// The run with the thresholds `at`.
    fn run(at: [f64; 3]) -> GradientRun {
        Edges::PARAMS.into_iter().zip(at).fold(GradientRun::new("edges"), |run, (param, value)| run.with(param, value))
    }

    /// Its derivatives by the thresholds and the slope.
    fn derivatives(at: [f64; 3]) -> GradientResult {
        let [first, second, third] = Edges::PARAMS;
        Edges::run(at).by(&[first, second, third, Edges::RATE]).finish()
    }

    /// Holds the edge of `field` to the end of the step that reads the jump: it was passed and not located.
    fn is_passed(result: &GradientResult, field: RealField) {
        let time = result.value(field);
        assert!((time - (START + JUMP_STEP)).abs() < 1e-11, "{field:?} fires at the end of the step that reads the jump: {time:e}");
    }
}

/// A run beside the same run asked for no derivative.
struct PlainRun;

impl PlainRun {
    /// Holds the rows of `column` and the records of `run` to what they are without derivatives, bit by bit.
    fn is_the_same(run: &GradientRun, params: &[&str], column: &str) {
        let (plain, asked) = (run.clone().finish(), run.clone().by(params).finish());
        for name in ["time", column] {
            let bits = |result: &GradientResult| result.column(name).into_iter().map(f64::to_bits).collect::<Vec<_>>();
            assert_eq!(bits(&plain), bits(&asked), "{name}");
        }
        assert_eq!(plain.records, asked.records);
    }
}

#[test]
fn two_edges_of_one_step_keep_their_own_derivatives_in_either_order() {
    // the edges are 0.03 us apart, in a step of 0.05 us: the second fires 0.02 us late. By the slope each time moves by -t/k
    for at in [[LANDED, 0.40253, 0.9], [0.40253, LANDED, 0.9]] {
        let result = Edges::derivatives(at);
        Edges::is_passed(&result, Edges::TIMES[usize::from(at[0] < at[1])]);
        let mut by_slope = 0.0;
        for (index, (param, threshold)) in Edges::PARAMS.into_iter().zip(at).enumerate() {
            let edge = Edge::new(Edges::LEVELS[index], threshold / SLOPE);
            result.holds(Edges::TIMES[index], param, 1.0 / SLOPE);
            result.holds(Edges::VOLTAGE, param, edge.by_time() / SLOPE);
            by_slope -= edge.by_time() * edge.time / SLOPE;
        }
        result.holds(Edges::VOLTAGE, Edges::RATE, by_slope);
    }
}

#[test]
fn a_retaken_step_has_an_error_of_its_own_order() {
    // the header of the design: -2.6 h/tau by the threshold of the edge the step is retaken on, 1.3e-4 at tau = 1 ms and 1.3e-5 at 10 ms
    let second = Edges::PARAMS[1];
    for constant in [1e-3, 1e-2] {
        let result = Edges::run([LANDED, 0.40253, 0.9]).with("GradientEdges.storage.c", constant / 1e3).by(&[second]).finish();
        let edge = Edge { level: Edges::LEVELS[1], time: 0.40253 / SLOPE, constant };
        let error = result.derivative(Edges::VOLTAGE, second) / (edge.by_time() / SLOPE) - 1.0;
        let order = error / (JUMP_STEP / constant);
        assert!((order + 2.6).abs() < 0.05, "tau {constant:e}: the error {error:e} is {order} times h/tau");
    }
}

#[test]
fn three_edges_of_which_two_fire_together_keep_what_does_not_move_them_apart() {
    // the second and the third cross 0.01 and 0.03 us after the first and fire together: their thresholds, and the slope, move them apart
    let result = Edges::derivatives([LANDED, 0.40251, 0.40253]);
    for field in [Edges::TIMES[1], Edges::TIMES[2]] {
        Edges::is_passed(&result, field);
    }
    let [first, second, third] = Edges::PARAMS;
    result.holds(Edges::VOLTAGE, first, Edge::new(Edges::LEVELS[0], START).by_time() / SLOPE);
    for param in [second, third, Edges::RATE] {
        let reason = result.missing(Edges::VOLTAGE, param);
        assert_eq!(reason.code(), "E0808", "{param}: {reason}");
    }
}

#[test]
fn an_edge_another_causes_moves_with_it() {
    // t2 = t1 - tau2 ln(1 - vth2/L1) and t3 = t2 - tau2 ln(1 - vth3/L2), tau2 = 1 ms: 0.02 us each. The third fires with the second
    const DELAY: f64 = 1e-3;
    const LEVELS: [f64; 3] = [1.0, 0.5, 0.25];
    const THRESHOLD: f64 = 20e-6;
    let [first, second, third] = ["GradientChained.first.vth", "GradientChained.second.vth", "GradientChained.third.vth"];
    let result = GradientRun::new("chained").by(&[first, second, third]).finish();
    let [two, three, end] = [("two", "t"), ("three", "t"), ("end", "x")].map(|(stream, name)| RealField::new("GradientChained", stream, name));
    let by_threshold = DELAY / (LEVELS[0] - THRESHOLD);
    for event in [two, three] {
        Edges::is_passed(&result, event);
        result.holds(event, first, 1.0 / SLOPE);
        result.holds(event, second, by_threshold);
    }
    let later = START - DELAY * (1.0 - THRESHOLD / LEVELS[0]).ln();
    let cause = Edge::new(LEVELS[0], START).by_time();
    let caused = Edge::new(LEVELS[1] + LEVELS[2], later).by_time();
    result.holds(end, first, (cause + caused) / SLOPE);
    result.holds(end, second, caused * by_threshold);
    // the third threshold moves the third edge away from the second, which stands still
    assert_eq!(result.derivative(two, third), 0.0);
    for field in [three, end] {
        let reason = result.missing(field, third);
        assert_eq!(reason.code(), "E0808", "{field:?}: {reason}");
    }
}

#[test]
fn a_run_with_retaken_steps_is_the_same_without_derivatives() {
    let [first, second, third] = Edges::PARAMS;
    for at in [[LANDED, 0.40253, 0.9], [0.40253, LANDED, 0.9], [LANDED, 0.40251, 0.40253]] {
        PlainRun::is_the_same(&Edges::run(at), &[first, second, third, Edges::RATE], "GradientEdges.cap");
    }
    PlainRun::is_the_same(&GradientRun::new("chained"), &["GradientChained.first.vth", "GradientChained.second.vth", "GradientChained.third.vth"], "GradientChained.cap");
}
