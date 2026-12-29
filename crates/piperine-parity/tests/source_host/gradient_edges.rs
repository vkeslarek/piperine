//! The gradients of edges closer together than the step that reads the jump of the first, which is retaken on what the later ones change, and the run they leave as it is (`tests/e2e/gradients/src/gradient_edges.msl`).

use crate::gradients::{GradientResult, GradientRun, RealField};

/// The time of the record of the capacitor, seconds.
const END: f64 = 2e-3;
/// The time constant of the RC the levels drive, seconds.
const TIME_CONSTANT: f64 = 1e-3;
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
}

impl Edge {
    /// An edge that adds `level` at `time`.
    fn new(level: f64, time: f64) -> Edge {
        Edge { level, time }
    }

    /// The derivative of the capacitor's voltage by the time of the edge.
    fn by_time(&self) -> f64 {
        -self.level * (-(END - self.time) / TIME_CONSTANT).exp() / TIME_CONSTANT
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
fn an_edge_small_beside_the_other_is_right_or_refused() {
    // by the time of the second edge the derivative is -L2 exp(-(T - t2)/tau)/(tau k) however small L2 is beside the 1 V of the first: at steps of T/2000, and at the
    // T/200 the contract is stated for, where the step that reads the jump is 0.95 us long
    let second = Edges::PARAMS[1];
    for (step, at) in [(1e-6, [LANDED, 0.40253, 0.9]), (1e-5, [0.4095000000005, 0.4098, 0.9])] {
        for level in [-0.5, 0.5, 0.01, 0.001] {
            let result = Edges::run(at).stepped(step).with("GradientEdges.second_level", level).by(&[second]).finish();
            let expected = Edge::new(level, at[1] / SLOPE).by_time() / SLOPE;
            let resolved = step < 1e-5 || level.abs() > 0.1;
            result.holds_or_is_refused(Edges::VOLTAGE, second, expected, resolved);
        }
    }
}

#[test]
fn an_edge_in_a_step_that_does_not_resolve_it_is_e0808() {
    // on a grid no truncation test shortens, the step that reads the first edge is 0.95 us long, 0.05 of a time constant of 20 us: the square of that, 2.3e-3,
    // is what the derivative is right to, over the 1e-4 of the contract
    let second = Edges::PARAMS[1];
    let result = Edges::run([0.4095000000005, 0.4098, 0.9]).pinned(1e-5).with("GradientEdges.storage.c", 2e-8).by(&[second]).finish();
    let reason = result.missing(Edges::VOLTAGE, second);
    assert_eq!(reason.code(), "E0808", "{reason}");
    assert!(reason.to_string().contains("GradientEdges.second.cross"), "{reason}");
}

#[test]
fn a_crossing_of_a_wave_is_right_by_each_of_its_params_however_long_the_step_is() {
    // t = 1 ms + ln(1.05/amp)/rate, in a step a tenth of the one before it: 0.4 of the time constant of the wave at the 40 us of the run, 0.01 at 1 us. The
    // wave reads the time and its params alone, so the crossing is that of the circuit
    let [amplitude, rate, level] = ["GradientWave.source.amp", "GradientWave.source.rate", "GradientWave.watch.vth"];
    let seen = RealField::new("GradientWave", "seen", "t");
    let result = GradientRun::new("wave").by(&[amplitude, rate, level]).finish();
    for (param, value) in [(amplitude, -1e-5), (rate, -1.05f64.ln() / 1e10), (level, 1e-5 / 1.05)] {
        result.holds(seen, param, value);
    }
    for step in [4e-5, 2e-5, 1e-5, 4e-6, 1e-6] {
        // the crossing at 0.3 of the step that reads the jump
        let height = f64::exp(0.03 * step * 1e5);
        let result = GradientRun::new("wave").with(level, height).stepped(step).by(&[amplitude, rate, level]).finish();
        for (param, value) in [(amplitude, -1e-5), (rate, -0.03 * step / 1e5), (level, 1e-5 / height)] {
            result.holds(seen, param, value);
        }
    }
}

#[test]
fn a_derivative_that_turns_inside_the_step_is_that_of_the_crossing() {
    // each row: the longest step, the radians of the sine in the step that reads the jump, its phase where that starts, and the crossing as a part of it. A
    // parabola through the start and the two stages has no error to show at such places, and is 2e-3 off
    let [amplitude, rate, level] = ["GradientTurning.source.amp", "GradientTurning.source.w", "GradientTurning.watch.vth"];
    let seen = RealField::new("GradientTurning", "seen", "t");
    for (step, turned, start, part) in [
        (4e-5, 0.2, -0.18843483506603276_f64, 0.12243444027081363),
        (1e-5, 0.2, -0.18843483506603276, 0.12243444027081363),
        (1e-5, 0.1, -0.09415601069158575, 0.3300550440458855),
        (1e-5, 1.0, -0.6343987024268378, 0.3222665039458812),
        (1e-5, 0.4, -0.38, 0.12),
    ] {
        let length = 0.1 * step;
        let (turns, lead, phase) = (turned / length, 0.3 * length, start + turned * part);
        let shift = start - turned * 0.3;
        let run = [(rate, turns), ("GradientTurning.source.ph", shift), ("GradientTurning.source.lead", lead), (level, phase.sin())];
        let run = run.into_iter().fold(GradientRun::new("turning"), |run, (param, value)| run.with(param, value));
        let result = run.stepped(step).by(&[amplitude, rate, level]).finish();
        for (param, value) in [(amplitude, -phase.tan() / turns), (rate, -(phase - shift) / (turns * turns)), (level, 1.0 / (turns * phase.cos()))] {
            result.holds(seen, param, value);
        }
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
