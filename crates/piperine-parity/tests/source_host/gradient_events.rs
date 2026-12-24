//! The gradients of designs whose events move, each against its closed form, and the two diagnostics of an event with no derivative (`tests/e2e/gradients/`).

use std::f64::consts::TAU;

use piperine_api::NoGradient;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

use crate::gradients::{FiniteDifference, GradientResult, GradientRun, RealField};

/// The time constant of every RC of the fixtures, `1k` by `1u`, seconds.
const TIME_CONSTANT: f64 = 1e-3;
/// The slope of every ramp of the fixtures, volts per second.
const SLOPE: f64 = 1e3;
/// The time of the record `end` of the fixtures, seconds.
const END: f64 = 2e-3;

/// The RC of `gradient_rc.msl`: charged to 0.6 of 1 V at `t*`, then discharged.
struct DroppedSource;

impl DroppedSource {
    /// The record of the crossing's time.
    const EDGE: RealField = RealField::new("GradientRc", "edge", "t");
    /// The record of the voltage at 2 ms.
    const END: RealField = RealField::new("GradientRc", "end", "x");

    /// `t* = -R C ln(1 - vth/dc)`, 9.162907319e-4 s.
    fn edge() -> f64 {
        -TIME_CONSTANT * (1.0_f64 - 0.6).ln()
    }

    /// `x(t)` after the drop: `vth dc/(dc - vth) exp(-t/(R C))`.
    fn falling(time: f64) -> f64 {
        0.6 / 0.4 * (-time / TIME_CONSTANT).exp()
    }
}

/// The level of `gradient_swap.msl` and `gradient_close.msl`: 0, then 1 V from `first` on and 0.5 V from `second` on, into an RC.
struct SwitchedLevel {
    /// The time of the first event.
    first: f64,
    /// The time of the second.
    second: f64,
    /// The time constant of the RC.
    constant: f64,
}

impl SwitchedLevel {
    /// `dx(T)/d(first) = -exp(-(T - first)/tau)/tau`: the level of 1 V starts later.
    fn by_first(&self) -> f64 {
        -(-(END - self.first) / self.constant).exp() / self.constant
    }

    /// `dx(T)/d(second) = 0.5 exp(-(T - second)/tau)/tau`: the fall by 0.5 V comes later.
    fn by_second(&self) -> f64 {
        0.5 * (-(END - self.second) / self.constant).exp() / self.constant
    }
}

#[test]
fn the_edge_of_a_ramp_moves_by_one_over_its_slope() {
    // C13: t* = vth/k = 0.6 ms: 1/k = 1e-3 s/V by vth, -vth/k^2 = -6e-7 by k
    let (vth, k) = ("GradientEdge.comparator.vth", "GradientEdge.source.k");
    let result = GradientRun::new("edge").by(&[vth, k]).finish();
    let edge = RealField::new("GradientEdge", "edge", "t");
    result.holds(edge, vth, 1.0 / SLOPE);
    result.holds(edge, k, -0.6 / (SLOPE * SLOPE));
}

#[test]
fn two_events_of_one_instant_apply_in_microstep_order() {
    // C15: `stamp` is committed at t* as t*, and one microstep later as 3 t*: the record 0.1 ms after reads the second, 3/k and -3 vth/k^2
    let (vth, k) = ("GradientEdge.comparator.vth", "GradientEdge.source.k");
    let result = GradientRun::new("edge").by(&[vth, k]).finish();
    let stamp = RealField::new("GradientEdge", "stamp", "value");
    result.holds(stamp, vth, 3.0 / SLOPE);
    result.holds(stamp, k, -3.0 * 0.6 / (SLOPE * SLOPE));
}

#[test]
fn a_timer_and_a_delay_move_by_their_own_derivative() {
    // C16: t1 = first, t2 = first + hold
    let (first, hold) = ("GradientTimer.first", "GradientTimer.hold");
    let result = GradientRun::new("timer").by(&[first, hold]).finish();
    let (timer, later) = (RealField::new("GradientTimer", "timer", "t"), RealField::new("GradientTimer", "later", "t"));
    result.holds(timer, first, 1.0);
    assert_eq!(result.derivative(timer, hold), 0.0, "`hold` starts after the first event");
    result.holds(later, first, 1.0);
    result.holds(later, hold, 1.0);
    // `count` is an integer: it has no entry, not a 0
    assert!(result.entries().iter().all(|entry| entry.field == "t"), "{:?}", result.entries());
}

#[test]
fn a_dropped_source_carries_the_motion_of_its_drop() {
    // dt*/dR = t*/R, dt*/dvth = tau/(dc - vth), dt*/d(dc) = -tau vth/(dc (dc - vth)); x(T) = vth dc/(dc - vth) exp(-T/tau), so
    // dx/dR = x T/(R tau) (4.060058497e-4, saltation.py), dx/dvth = dc^2/(dc - vth)^2 exp(-T/tau), dx/d(dc) = -vth^2/(dc - vth)^2 exp(-T/tau)
    let (r, vth, dc) = ("GradientRc.series.r", "GradientRc.comparator.vth", "GradientRc.source.dc");
    let result = GradientRun::new("rc").by(&[r, vth, dc]).finish();
    let decay = (-END / TIME_CONSTANT).exp();
    result.holds(DroppedSource::EDGE, r, DroppedSource::edge() / 1e3);
    result.holds(DroppedSource::EDGE, vth, TIME_CONSTANT / 0.4);
    result.holds(DroppedSource::EDGE, dc, -TIME_CONSTANT * 0.6 / 0.4);
    result.holds(DroppedSource::END, r, DroppedSource::falling(END) * END / (1e3 * TIME_CONSTANT));
    result.holds(DroppedSource::END, vth, decay / (0.4 * 0.4));
    result.holds(DroppedSource::END, dc, -0.36 * decay / (0.4 * 0.4));
}

#[test]
fn every_row_beside_a_jump_has_its_derivative() {
    // before t*: x = 1 - exp(-t/tau), dx/dR = -t/(R tau) exp(-t/tau); after it dx/dR = x t/(R tau) with x falling. The row right after the
    // jump is compared like any other. The row at t* itself has the two sides of the event and is left out. The rows of the first 0.25 ms
    // are too: the first step of a run is of first order, and its error is above 1e-4 of a derivative that starts from 0.
    let result = GradientRun::new("rc_rows").by(&["GradientRc.series.r"]).finish();
    let edge = result.value(DroppedSource::EDGE);
    let (times, column) = (result.column("time"), result.column("d(GradientRc.cap)/d(GradientRc.series.r)"));
    let mut after = Vec::new();
    for (time, actual) in times.into_iter().zip(column) {
        let factor = time / (1e3 * TIME_CONSTANT);
        let expected = if time < edge { -factor * (-time / TIME_CONSTANT).exp() } else { factor * DroppedSource::falling(time) };
        if time < 0.25e-3 || (time - edge).abs() <= 2.0 * GradientRun::TICK {
            continue;
        }
        if time > edge {
            after.push(time);
        }
        ToleranceContract::GRADIENT.assert(&Point::new("rc_rows", "d(cap)/d(series.r)", Coordinate::Time(time)), expected, actual);
    }
    assert!(after.first().is_some_and(|first| first - edge < 1e-6), "the row right after the jump, a tenth of a step past it, was compared: {after:?}");
}

#[test]
fn a_sample_at_a_moving_instant() {
    // C17: at 1 ms, fixed: 1 - exp(-ts/tau), so -ts/(R tau) exp(-ts/tau) by R and 1 - exp(-1) by dc
    let (r, dc, vth) = ("GradientSample.series.r", "GradientSample.source.dc", "GradientSample.comparator.vth");
    let result = GradientRun::new("sample").by(&[r, dc, vth]).finish();
    let (fixed, crossed) = (RealField::new("GradientSample.fixed", "held", "value"), RealField::new("GradientSample.crossed", "held", "value"));
    let decay = (-1.0_f64).exp();
    result.holds(fixed, r, -decay / 1e3);
    result.holds(fixed, dc, 1.0 - decay);
    // at the crossing the sample is the threshold: 1 by vth and 0 by R and by dc, where the two halves of rule 4a cancel. The design
    // compares the two zeros on the scale of the source, 1 V: `s_R R` and `s_dc dc` beside 0, which a bound relative to 0 cannot hold
    result.holds(crossed, vth, 1.0);
    let place = |quantity| Point::new("sample", quantity, Coordinate::OperatingPoint);
    ToleranceContract::DC_VOLTAGE.assert(&place("R d(crossed)/dR"), 0.0, 1e3 * result.derivative(crossed, r));
    ToleranceContract::DC_VOLTAGE.assert(&place("dc d(crossed)/d(dc)"), 0.0, result.derivative(crossed, dc));
    // a tangent that is lost is 0 too: the same reaction holds the instant, t* = -tau ln(1 - vth/dc), which moves by all three, 5.1082562e-7 by R,
    // -6.6666667e-4 by dc and 1.6666667e-3 by vth
    let instant = RealField::new("GradientSample.crossed", "held", "instant");
    let left = 1.0_f64 - 0.4;
    result.holds(instant, r, -TIME_CONSTANT * left.ln() / 1e3);
    result.holds(instant, dc, -TIME_CONSTANT * 0.4 / left);
    result.holds(instant, vth, TIME_CONSTANT / left);
}

#[test]
fn a_source_that_reads_the_time_moves_with_the_instant() {
    // no param asked for reaches the sine, yet its value at t* = vth/k moves: w cos(w t*)/k. The capacitor charges at (sin(w t*) - x)/tau there,
    // with x(t) = (sin(w t) - w tau cos(w t) + w tau exp(-t/tau))/(1 + (w tau)^2), and after the drop x(T) = x(t*) exp(-(T - t*)/tau), whose
    // derivative by t* is sin(w t*) exp(-(T - t*)/tau)/tau. By k every one is times -vth/k instead of 1: dt*/dk = -vth/k^2
    let (vth, k) = ("GradientSine.vth", "GradientSine.clock.k");
    let result = GradientRun::new("sine").by(&[vth, k]).finish();
    let (edge, omega) = (0.6 / SLOPE, TAU * 250.0);
    let (sine, cosine, turn) = ((omega * edge).sin(), (omega * edge).cos(), omega * TIME_CONSTANT);
    let charged = (sine - turn * cosine + turn * (-edge / TIME_CONSTANT).exp()) / (1.0 + turn * turn);
    let rates = [
        ("rail", "value", omega * cosine),
        ("cap", "value", (sine - charged) / TIME_CONSTANT),
        ("end", "x", sine * (-(END - edge) / TIME_CONSTANT).exp() / TIME_CONSTANT),
    ];
    for (stream, name, rate) in rates {
        let field = RealField::new("GradientSine", stream, name);
        result.holds(field, vth, rate / SLOPE);
        result.holds(field, k, -rate * 0.6 / (SLOPE * SLOPE));
    }
}

#[test]
fn a_run_that_crosses_events_agrees_with_the_finite_difference() {
    // C20: `gradient_swap.msl` in order, the crossing at 0.4 ms and the timer at 0.7 ms: -2.0189651800e-1 V/V and 1.3626589652e2 V/s, by the closed
    // form and by whole runs. The runs are pinned at 0.1 us: the step after a jump is a tenth of the one before it and of first order, and
    // its length moves with the event, which is the noise of the difference (5e-7 V at 10 us, 5e-11 V here).
    let (vth, late, end) = ("GradientSwap.comparator.vth", "GradientSwap.late", RealField::new("GradientSwap", "end", "x"));
    let level = SwitchedLevel { first: 0.4 / SLOPE, second: 0.7e-3, constant: TIME_CONSTANT };
    let pinned = GradientRun::new("swap").pinned(1e-7);
    let result = pinned.clone().by(&[vth, late]).finish();
    result.holds(end, vth, level.by_first() / SLOPE);
    result.holds(end, late, level.by_second());
    // a crossing lands within the tolerance of the potential over the slope of the ramp, and a tick; the output moves by dx/dt1 with it
    let landing = GradientRun::PINNED_POTENTIAL / SLOPE + GradientRun::TICK;
    let noise = GradientRun::PINNED_RELATIVE * result.value(end).abs() + landing * level.by_first().abs();
    for (param, value) in [(vth, 0.4), (late, 0.7e-3)] {
        let difference = FiniteDifference::of(value, noise, |moved| pinned.clone().with(param, moved).finish().value(end));
        difference.holds("swap", param, result.derivative(end, param));
    }
}

#[test]
fn a_step_that_reads_a_jump_and_ends_on_another_event() {
    // the second crossing 0.03 us after the first, inside the step of 0.05 us that reads its jump, at tau/10000. It fires at the end of that step, 0.02 us
    // late. dt1/dvth1 = dt2/dvth2 = 1/k, and dt/dk = -t/k moves both
    let (first, second, k) = ("GradientClose.first.vth", "GradientClose.second.vth", "GradientClose.source.k");
    let result = GradientRun::new("close").by(&[first, second, k]).finish();
    let end = RealField::new("GradientClose", "end", "x");
    let event = RealField::new("GradientClose", "second", "t");
    assert!((result.value(event) - 0.40255e-3).abs() < 1e-11, "the step that reads the jump passes the crossing: {:e}", result.value(event));
    result.holds(event, second, 1.0 / SLOPE);
    result.holds(event, k, -0.40253e-3 / SLOPE);
    assert_eq!(result.derivative(event, first), 0.0);
    let level = SwitchedLevel { first: 0.4025e-3, second: 0.40253e-3, constant: 10.0 * TIME_CONSTANT };
    result.holds(end, first, level.by_first() / SLOPE);
    result.holds(end, second, level.by_second() / SLOPE);
    result.holds(end, k, -(level.by_first() * level.first + level.by_second() * level.second) / SLOPE);
}

#[test]
fn a_timer_at_a_fixed_time_right_after_a_jump() {
    // the same two instants with the second a timer: it does not move with vth, and the motion the jump's step starts with ends in it
    let (vth, late) = ("GradientSwap.comparator.vth", "GradientSwap.late");
    let result = GradientRun::new("swap").stepped(5e-6).with(vth, 0.4025).with(late, 0.4026e-3).by(&[vth, late]).finish();
    let end = RealField::new("GradientSwap", "end", "x");
    let level = SwitchedLevel { first: 0.4025e-3, second: 0.4026e-3, constant: TIME_CONSTANT };
    result.holds(end, vth, level.by_first() / SLOPE);
    result.holds(end, late, level.by_second());
}

#[test]
fn two_commits_at_one_tick_that_move_apart() {
    // t(left) = first + left, t(right) = first + right
    let params = ["GradientTie.first", "GradientTie.left", "GradientTie.right"];
    let (left, right) = (RealField::new("GradientTie", "left", "t"), RealField::new("GradientTie", "right", "t"));
    let apart = GradientRun::new("tie").by(&params).finish();
    for (field, row) in [(left, [1.0, 1.0, 0.0]), (right, [1.0, 0.0, 1.0])] {
        for (param, expected) in params.into_iter().zip(row) {
            match expected {
                0.0 => assert_eq!(apart.derivative(field, param), 0.0, "{field:?} by {param}"),
                _ => apart.holds(field, param, expected),
            }
        }
    }
    // both due at 0.3 ms: `first` moves them together and keeps its derivative; `left` or `right` alone puts one before the other
    let tied = GradientRun::new("tie").with("GradientTie.right", 100e-6).by(&params).finish();
    for field in [left, right] {
        tied.holds(field, params[0], 1.0);
        for param in &params[1..] {
            EventNames::appears(tied.missing(field, param), "GradientTie");
        }
    }
}

#[test]
fn a_param_whose_value_is_zero() {
    // x = k t - k R C (1 - exp(-t/(R C))) at C = 0: dx/dC = -k R = -1e6 V/F, so the cube of x = 1 V gives 3 x^2 dx/dC = -3e6 and the crossing of 0.6 V
    // moves by R = 1e3 s/F. A difference over 1e-6 F would move x by 1 V and give ((1-1)^3 - (1+1)^3)/2e-6 = -4e6 for the cube
    let (stray, offset, wait) = ("GradientZero.stray.c", "GradientZero.offset", "GradientZero.wait");
    let result = GradientRun::new("zero").by(&[stray, offset, wait]).finish();
    let field = |stream, name| RealField::new("GradientZero", stream, name);
    result.holds(field("sum", "value"), stray, -1e6);
    result.holds(field("cube", "value"), stray, -3e6);
    result.holds(field("edge", "t"), stray, 1e3);
    result.holds(field("sum", "value"), offset, 1.0);
    result.holds(field("late", "t"), wait, 1.0);
    // what a param does not reach is a true 0
    assert_eq!(result.derivative(field("cube", "value"), offset), 0.0);
    assert_eq!(result.derivative(field("late", "t"), stray), 0.0);
}

#[test]
fn a_timer_a_param_takes_off_the_tick_of_another_is_e0808() {
    // `at(1m)` and `at(1m + tied)` at `tied = 0`: one instant, of which one timer moves
    let tied = "GradientZero.tied";
    let result = GradientRun::new("zero").by(&[tied]).finish();
    EventNames::appears(result.missing(RealField::new("GradientZero", "tied", "t"), tied), "GradientZero");
}

/// The ramp of `gradient_transition.msl`: from 0 at `START` to `LEVEL` in `RISE`, through `rout + r = 1k` into `1u`.
struct ConverterRamp;

impl ConverterRamp {
    /// The instant of the edge, seconds.
    const START: f64 = 0.3e-3;
    /// The rise time, seconds.
    const RISE: f64 = 0.4e-3;
    /// The level the ramp ends at, volts.
    const LEVEL: f64 = 2.0;
    /// The params, in the order of the derivatives below: the instant, the level and the rise time.
    const PARAMS: [&'static str; 3] = ["GradientTransition.start", "GradientTransition.supply.dc", "GradientTransition.converter.tr"];

    /// The derivatives of the capacitor's voltage on the ramp, `x = s (u - tau (1 - exp(-u/tau)))` with `s = LEVEL/RISE` and `u` since the edge: the
    /// voltage is a function of `u`, times `LEVEL`, over `RISE`.
    fn capacitor_on_the_ramp(since: f64) -> [f64; 3] {
        let slope = ConverterRamp::LEVEL / ConverterRamp::RISE;
        let filled = 1.0 - (-since / TIME_CONSTANT).exp();
        let voltage = slope * (since - TIME_CONSTANT * filled);
        [-slope * filled, voltage / ConverterRamp::LEVEL, -voltage / ConverterRamp::RISE]
    }

    /// The derivatives of the source behind `rout` on the ramp, `e = s u`.
    fn source_on_the_ramp(since: f64) -> [f64; 3] {
        let slope = ConverterRamp::LEVEL / ConverterRamp::RISE;
        [-slope, since / ConverterRamp::RISE, -slope * since / ConverterRamp::RISE]
    }

    /// The derivatives of the capacitor's voltage after the ramp, `x = LEVEL - s tau (E1 - E0)`, `E1 = exp(-(u - RISE)/tau)`, `E0 = exp(-u/tau)`.
    fn capacitor_after_the_ramp(since: f64) -> [f64; 3] {
        let slope = ConverterRamp::LEVEL / ConverterRamp::RISE;
        let from_the_corner = (-(since - ConverterRamp::RISE) / TIME_CONSTANT).exp();
        let left = from_the_corner - (-since / TIME_CONSTANT).exp();
        let voltage = ConverterRamp::LEVEL - slope * TIME_CONSTANT * left;
        [-slope * left, voltage / ConverterRamp::LEVEL, slope * TIME_CONSTANT * left / ConverterRamp::RISE - slope * from_the_corner]
    }
}

#[test]
fn an_edge_through_a_converter_moves_with_its_instant_its_level_and_its_rise_time() {
    // on the ramp, 0.2 ms after the edge: -9.0634623e2 V/s, 4.6826883e-2 V/V and -2.3413441e2 V/s for the capacitor, and for the output of the `D2A`, which is
    // (r e + rout x)/(rout + r) = 0.9 e + 0.1 x: -4.5906346e3, 4.5468269e-1 and -2.2734134e3. After it, 1.2 ms after the edge: -7.4067376e2,
    // 6.2966312e-1 and -3.9496042e2. The rise time reaches the ramp through a param of type `Option<f64>` of the `transition` and the carrier `dt`,
    // and moves the far corner. Every one is a number: nothing in the contract refuses it
    let result = GradientRun::new("transition").by(&ConverterRamp::PARAMS).finish();
    let (on, after) = (0.5e-3 - ConverterRamp::START, 1.5e-3 - ConverterRamp::START);
    let capacitor = ConverterRamp::capacitor_on_the_ramp(on);
    let source = ConverterRamp::source_on_the_ramp(on);
    let settled = ConverterRamp::capacitor_after_the_ramp(after);
    for (index, param) in ConverterRamp::PARAMS.into_iter().enumerate() {
        let field = |stream, name| RealField::new("GradientTransition", stream, name);
        result.holds(field("on_ramp", "cap"), param, capacitor[index]);
        result.holds(field("on_ramp", "drive"), param, 0.9 * source[index] + 0.1 * capacitor[index]);
        result.holds(field("after_ramp", "cap"), param, settled[index]);
    }
}

/// The names a missing gradient gives: the path of the instance whose body holds the event, and what follows it is no guarantee (D42).
struct EventNames;

impl EventNames {
    /// Holds `reason` to `E0808` of an event of `instance`.
    fn appears(reason: &NoGradient, instance: &str) {
        assert_eq!(reason.code(), "E0808", "{reason}");
        match reason {
            NoGradient::EventAppears { event } => assert!(event.starts_with(instance), "{event}"),
            other => panic!("an event that appears, found {other:?}"),
        }
    }
}

/// `gradient_parabola.msl`: `e = eps - a (t - t0)^2` with `eps = 1 - vth`, `a = 1e8`, `t0 = 50 us`.
struct Parabola;

impl Parabola {
    /// The threshold.
    const THRESHOLD: &'static str = "GradientParabola.vth";
    /// The record of the crossing's time, made where it fires.
    const EDGE: RealField = RealField::new("GradientParabola", "edge", "t");
    /// The record of the carrier the crossing writes, made at 90 us whether it fired or not.
    const SEEN: RealField = RealField::new("GradientParabola", "seen", "value");

    /// The run with the threshold at `vth`.
    fn at(vth: f64) -> GradientRun {
        GradientRun::new("parabola").with(Parabola::THRESHOLD, vth).by(&[Parabola::THRESHOLD])
    }
}

#[test]
fn a_crossing_far_from_its_extremum_has_its_derivatives() {
    // t* = t0 - sqrt(eps/a) = 40 us; dt*/dvth = 1/(2 sqrt(eps a)) = 5e-4, by the peak its negative, by a sqrt(eps)/(2 a^1.5) = 5e-14, by t0 1
    let [peak, a, t0] = ["GradientParabola.source.peak", "GradientParabola.source.a", "GradientParabola.source.t0"];
    let result = GradientRun::new("parabola").by(&[Parabola::THRESHOLD, peak, a, t0]).finish();
    for field in [Parabola::EDGE, Parabola::SEEN] {
        for (param, expected) in [(Parabola::THRESHOLD, 5e-4), (peak, -5e-4), (a, 5e-14), (t0, 1.0)] {
            result.holds(field, param, expected);
        }
    }
}

#[test]
fn a_crossing_within_ttol_of_its_extremum_is_e0807() {
    // C24: vth = 0.9999 puts t* = 49 us at sqrt(1e-4/1e8) = 1 us from the peak
    let grazing = Parabola::at(0.9999).with("GradientParabola.ttol", 2e-6).finish();
    for field in [Parabola::EDGE, Parabola::SEEN] {
        let reason = grazing.missing(field, Parabola::THRESHOLD);
        assert_eq!(reason.code(), "E0807", "{reason}");
        match reason {
            // a crossing lands at most its `ttol` after the instant it is of
            NoGradient::Grazing { cross, time } => assert!(cross.starts_with("GradientParabola") && (48.999e-6..=51e-6).contains(time), "{cross} at {time:e}"),
            other => panic!("a grazing crossing, found {other:?}"),
        }
    }
    // with a ttol of 0.1 us it is a number: the crossing lands at 49.0 to 49.1 us, d = 1 to 0.9 us from the peak, where the derivative of the
    // computed instant is 1/(2 a d) = 5e-3 to 5.56e-3 s/V
    let steep = Parabola::at(0.9999).with("GradientParabola.ttol", 0.1e-6).finish();
    let actual = steep.derivative(Parabola::EDGE, Parabola::THRESHOLD);
    assert!((4.999e-3..=5.557e-3).contains(&actual), "{actual:e}");
}

#[test]
fn an_event_about_to_appear_or_to_swap_is_e0808() {
    // C25: the peak passes the threshold by 5e-7 V or misses it by as much, and vth moves by 1e-6. `vntol` is 1 nV, so that the crossing 71 ns before the
    // peak is located there and not accepted at the peak. The wave is over the threshold for 141 ns, so that steps of 50 ns see it there
    let near = |vth| Parabola::at(vth).stepped(5e-8).keys(|keys| keys.vntol = Some(1e-9)).finish();
    let vanishing = near(0.9999995);
    EventNames::appears(vanishing.missing(Parabola::EDGE, Parabola::THRESHOLD), "GradientParabola");
    EventNames::appears(vanishing.missing(Parabola::SEEN, Parabola::THRESHOLD), "GradientParabola");
    let appearing = near(1.0000005);
    assert!(appearing.records.iter().all(|record| record.stream != "edge"), "the crossing does not fire: {:?}", appearing.records);
    EventNames::appears(appearing.missing(Parabola::SEEN, Parabola::THRESHOLD), "GradientParabola");
    // 1e-5 V short of the threshold no such change makes it fire: the carrier stays 0, and its derivative is a true 0
    let absent = near(1.00001);
    assert!(absent.records.iter().all(|record| record.stream != "edge"), "{:?}", absent.records);
    assert_eq!(absent.derivative(Parabola::SEEN, Parabola::THRESHOLD), 0.0);
    // the crossing and the timer of `gradient_swap.msl` at the tick of 0.4 ms: vth is 1e-13 V under 0.4 V, a tenth of a tick of the ramp, so that the
    // step the timer ends is past the crossing
    let (vth, late) = ("GradientSwap.comparator.vth", "GradientSwap.late");
    let swapping = GradientRun::new("swap").with(vth, 0.3999999999999).with(late, 0.4e-3).by(&[vth, late]).finish();
    for param in [vth, late] {
        EventNames::appears(swapping.missing(RealField::new("GradientSwap", "end", "x"), param), "GradientSwap");
    }
}

/// `gradient_graze.msl`: 0 until 500 us, then `peak - a (t - t0)^2` with `a = 1e12`, whose first step after the jump ends 0.25 us later.
struct GrazingAfterAJump;

impl GrazingAfterAJump {
    /// The threshold.
    const THRESHOLD: &'static str = "GradientGraze.vth";
    /// The record of the carrier the crossing writes, made at 502.5 us whether it fired or not.
    const SEEN: RealField = RealField::new("GradientGraze", "seen", "value");

    /// The run with the peak at `peak_time` and the threshold at `vth`. `vntol` is 1 nV, so that a crossing is located and not accepted near its level.
    fn at(peak_time: f64, vth: f64) -> GradientRun {
        let run = GradientRun::new("graze").with("GradientGraze.source.t0", peak_time).with(GrazingAfterAJump::THRESHOLD, vth);
        run.by(&[GrazingAfterAJump::THRESHOLD]).keys(|keys| keys.vntol = Some(1e-9))
    }
}

#[test]
fn a_grazing_crossing_in_the_step_that_reads_a_jump_is_e0807() {
    // the wave meets the level 50 ns before its peak, on which the step ends. The curvature is 2 a = 2e12 V/s^2; read against the
    // slope of 0 the wave had before the jump it would be at most a quarter of that, and the crossing would pass for a steep one
    let grazing = GrazingAfterAJump::at(500.25e-6, 0.9975).with("GradientGraze.ttol", 100e-9).finish();
    let reason = grazing.missing(GrazingAfterAJump::SEEN, GrazingAfterAJump::THRESHOLD);
    assert_eq!(reason.code(), "E0807", "{reason}");
    match reason {
        NoGradient::Grazing { cross, time } => assert!(cross.starts_with("GradientGraze") && (500.199e-6..=500.301e-6).contains(time), "{cross} at {time:e}"),
        other => panic!("a grazing crossing, found {other:?}"),
    }
}

#[test]
fn a_crossing_that_is_not_located_has_the_slope_of_its_own_place() {
    // a step that reads a jump does not locate its crossings (part V, 17.3): the event is at the end of the step, 500.25 us. The crossing is where the wave
    // meets the level, sqrt(eps/a) = 50 ns before the peak, and its derivative 1/(2 sqrt(eps a)) = 1e-5 s/V wherever the peak is. The slope at the end of
    // the step is 0 for the first of these peaks, a fifth of the right one for the second, and 2 % off for the last
    let expected = 1.0 / (2.0 * (2.5e-3_f64 * 1e12).sqrt());
    for peak_time in [500.25e-6, 500.26e-6, 500.27e-6, 500.299e-6] {
        let steep = GrazingAfterAJump::at(peak_time, 0.9975).with("GradientGraze.ttol", 1e-9).finish();
        steep.holds(GrazingAfterAJump::SEEN, GrazingAfterAJump::THRESHOLD, expected);
    }
}

#[test]
fn a_peak_just_under_its_level_in_the_step_that_reads_a_jump_is_e0808() {
    // both peaks are inside the step from 500 to 500.25 us, one late and one early in it. They miss by 5e-7 V, and vth moves by 1e-6: the crossing would appear
    for peak_time in [500.22e-6, 500.15e-6] {
        let appearing = GrazingAfterAJump::at(peak_time, 1.0000005).finish();
        assert_eq!(appearing.value(GrazingAfterAJump::SEEN), 0.0, "the crossing does not fire: a peak at {peak_time:e}");
        EventNames::appears(appearing.missing(GrazingAfterAJump::SEEN, GrazingAfterAJump::THRESHOLD), "GradientGraze");
        // 1 mV short of the threshold no such change makes it fire: a true 0
        let absent = GrazingAfterAJump::at(peak_time, 1.001).finish();
        assert_eq!(absent.derivative(GrazingAfterAJump::SEEN, GrazingAfterAJump::THRESHOLD), 0.0, "a peak at {peak_time:e}");
    }
}

/// `gradient_jump.msl`: a carrier `read` that holds `level`, and two reals committed from it with a jump and with a corner at 0.5.
struct JumpAndCorner;

impl JumpAndCorner {
    /// The param.
    const LEVEL: &'static str = "GradientJump.level";

    /// The record of the carrier `name`.
    fn field(name: &'static str) -> RealField {
        RealField::new("GradientJump", name, "value")
    }

    /// The run with the param at `level`, whose carrier `read` has the slope 1 whatever the others have.
    fn at(level: f64) -> GradientResult {
        let result = GradientRun::new("jump").with(JumpAndCorner::LEVEL, level).by(&[JumpAndCorner::LEVEL]).finish();
        result.holds(JumpAndCorner::field("read"), JumpAndCorner::LEVEL, 1.0);
        result
    }
}

#[test]
fn a_commit_exactly_on_a_jump_or_on_a_corner_has_no_derivative() {
    // at 0.5 the jump differs by 1 over any step, 1e6 over the one of 5e-7 to each side, and the corner has 0 below and 1 above, 0.5 in the mean
    let on_it = JumpAndCorner::at(0.5);
    for (name, value) in [("side", 0.0), ("corner", 0.5)] {
        assert_eq!(on_it.value(JumpAndCorner::field(name)), value, "{name}");
        // no event appears or vanishes, so it is not `E0808`
        let reason = on_it.missing(JumpAndCorner::field(name), JumpAndCorner::LEVEL);
        assert_eq!(reason.code(), "P0010", "{name}: {reason}");
        let text = reason.to_string();
        assert!(text.contains("GradientJump") && text.contains("jumps or turns a corner"), "{name}: it names the instance and why: {text}");
    }
    // away from it both have the slope of their side
    for (level, side, corner) in [(0.25, 0.0, 0.0), (0.75, 0.0, 1.0)] {
        let beside = JumpAndCorner::at(level);
        beside.holds(JumpAndCorner::field("side"), JumpAndCorner::LEVEL, side);
        beside.holds(JumpAndCorner::field("corner"), JumpAndCorner::LEVEL, corner);
    }
}

/// `gradient_touches.msl`: `1 + k (t^3/3 - (a + b) t^2/2 + a b t)` from the jump at 500 us on, with a peak at `a` and a valley at `b`, both in the first step.
struct TwoTouches;

impl TwoTouches {
    /// The time of the peak since the jump, seconds.
    const A: f64 = 50e-9;
    /// The time of the valley since the jump, seconds.
    const B: f64 = 200e-9;
    /// The coefficient, volts per cubic second.
    const K: f64 = 1e21;
    /// The threshold.
    const THRESHOLD: &'static str = "GradientTouches.vth";
    /// The record of the carrier the crossing writes.
    const SEEN: RealField = RealField::new("GradientTouches", "seen", "value");

    /// The peak, `1 + k (a^2 b/2 - a^3/6)`: 1.229166667 V.
    fn peak() -> f64 {
        1.0 + TwoTouches::K * TwoTouches::A.powi(2) * (TwoTouches::B / 2.0 - TwoTouches::A / 6.0)
    }

    /// The valley, `1 + k (a b^2/2 - b^3/6)`: 0.666666667 V.
    fn lowest() -> f64 {
        1.0 + TwoTouches::K * TwoTouches::B.powi(2) * (TwoTouches::A / 2.0 - TwoTouches::B / 6.0)
    }

    /// The run with the threshold at `vth` and the wave at `before` until the jump, in which nothing crosses.
    fn at(vth: f64, before: f64) -> GradientResult {
        let run = GradientRun::new("touches").with(TwoTouches::THRESHOLD, vth).with("GradientTouches.source.before", before);
        let result = run.by(&[TwoTouches::THRESHOLD]).keys(|keys| keys.vntol = Some(1e-9)).finish();
        assert_eq!(result.value(TwoTouches::SEEN), 0.0, "nothing crosses {vth}");
        result
    }
}

#[test]
fn two_touches_in_the_step_that_reads_a_jump_are_each_e0808() {
    // `miss` is how far the level is outside the wave, over the peak or under the valley. 5e-7 V is within the 1e-6 of it `vth` moves by (1.2e-6 and 6.7e-7 V),
    // so a crossing would appear. 1 mV is not: the carrier stays 0, and its derivative is a true 0 though the wave turns
    // twice in the step
    let levels = |miss: f64| [(TwoTouches::peak() + miss, 0.0), (TwoTouches::lowest() - miss, 2.0)];
    for (vth, before) in levels(5e-7) {
        let near = TwoTouches::at(vth, before);
        let reason = near.missing(TwoTouches::SEEN, TwoTouches::THRESHOLD);
        assert_eq!(reason.code(), "E0808", "{vth}: {reason}");
        assert!(reason.to_string().contains("GradientTouches"), "{vth}: it names the instance: {reason}");
    }
    for (vth, before) in levels(1e-3) {
        assert_eq!(TwoTouches::at(vth, before).derivative(TwoTouches::SEEN, TwoTouches::THRESHOLD), 0.0, "{vth}");
    }
}

/// `gradient_pwm.msl`: a pulse of `vdd` from the start of each period to the crossing of a ramp of `vpk` with `vc`, into an RC of 20 us.
struct PulsedCapacitor;

impl PulsedCapacitor {
    /// The period, seconds.
    const PERIOD: f64 = 2e-6;
    /// The voltage the ramp ends at.
    const RAMP: f64 = 1.0;
    /// The voltage that ends the pulse.
    const LEVEL: f64 = 0.4;
    /// The voltage of the pulse.
    const SUPPLY: f64 = 5.0;
    /// The time constant, seconds.
    const TIME_CONSTANT: f64 = 20e-6;
    /// The records: the period each is in, counted from 1, and its stream.
    const RECORDS: [(u32, &'static str); 4] = [(1, "period_1"), (5, "period_5"), (25, "period_25"), (50, "period_50")];

    /// The voltage at 0.9 of the period `period`, and its derivative by the level: `vdd sum [exp(-(t - (k + D) T)/tau) - exp(-(t - k T)/tau)]` and
    /// `vdd T/(vpk tau) sum exp(-(t - (k + D) T)/tau)`, over `k = 0 .. period - 1`.
    fn at(period: u32) -> [f64; 2] {
        let left = |since: f64| (-since * PulsedCapacitor::PERIOD / PulsedCapacitor::TIME_CONSTANT).exp();
        // in periods since the end and since the start of each pulse
        let elapsed = (0..period).map(|earlier| f64::from(earlier) + 0.9);
        let (ends, starts) = elapsed.fold((0.0, 0.0), |(ends, starts), age| (ends + left(age - PulsedCapacitor::LEVEL / PulsedCapacitor::RAMP), starts + left(age)));
        [PulsedCapacitor::SUPPLY * (ends - starts), PulsedCapacitor::SUPPLY * PulsedCapacitor::PERIOD / (PulsedCapacitor::RAMP * PulsedCapacitor::TIME_CONSTANT) * ends]
    }

    /// Holds the run `run` of the module `top`, whose level is the param `level`, at each record by the level, the supply and the end of the ramp.
    fn holds(run: &'static str, top: &'static str, level: &str) {
        let [supply, ramp] = [format!("{top}.source.vdd"), format!("{top}.modulator.vpk")];
        let result = GradientRun::new(run).by(&[level, &supply, &ramp]).finish();
        let records: &'static str = if top == "GradientPwm" { "GradientPwm.records" } else { "GradientPwmReversed.records" };
        for (period, stream) in PulsedCapacitor::RECORDS {
            let field = RealField::new(records, stream, "cap");
            let [voltage, by_level] = PulsedCapacitor::at(period);
            result.holds(field, level, by_level);
            result.holds(field, &supply, voltage / PulsedCapacitor::SUPPLY);
            result.holds(field, &ramp, -PulsedCapacitor::LEVEL / PulsedCapacitor::RAMP * by_level);
        }
    }
}

#[test]
fn a_comparator_on_a_ramp_keeps_every_derivative_over_many_periods() {
    // by the level: 4.7561471e-1, 1.9665272, 4.5876632 and 4.9642416 in the four records; by the supply: 3.7298239e-2, 1.5421727e-1, 3.5976970e-1 and
    // 3.8930139e-1; by the end of the ramp -0.4 of the first. Every pulse begun by then is in each, 1 to 50 crossings, so a derivative lost or given up at one
    // crossing shows from there on
    PulsedCapacitor::holds("pwm", "GradientPwm", "GradientPwm.modulator.vc");
}

#[test]
fn a_second_watch_that_gives_the_circuit_nothing_changes_no_derivative() {
    // `vc - v(ramp)` crosses where the ramp starts again, a jump, and is near no level in between; its reaction counts, and the RC reads no count
    PulsedCapacitor::holds("pwm_reversed", "GradientPwmReversed", "GradientPwmReversed.vc");
}
