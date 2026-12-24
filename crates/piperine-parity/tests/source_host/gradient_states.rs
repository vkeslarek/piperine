//! The gradients of a transient through the states it keeps: a nonlinear device with charge, a charge across a jump and across a zero-width solve, an integral under a `reset`, and a commit that is due later than its value is read (`tests/e2e/gradients/`).

use crate::gradients::{FiniteDifference, GradientRun, RealField};

/// The time of every record held to a closed form here, seconds.
const END: f64 = 1e-3;

/// `GradientSwitched` and `GradientPassed`: `1k` from 1 V into a capacitance that is `1u` before the jump and `2u` after it.
struct SwitchedCharge;

impl SwitchedCharge {
    /// The resistance, ohms.
    const RESISTANCE: f64 = 1e3;
    /// The capacitance before the jump, farads.
    const LOW: f64 = 1e-6;
    /// The capacitance after it, farads.
    const HIGH: f64 = 2e-6;
    /// The time of the jump, seconds.
    const START: f64 = 0.4e-3;

    /// The full paths of the resistance, the two capacitances, the source and the time of the jump under the top `top`.
    fn params(top: &str) -> [String; 5] {
        ["series.r", "storage.low", "storage.high", "source.dc", "start"].map(|name| format!("{top}.{name}"))
    }

    /// The derivatives of `x(T) = V + (w - V) E` by the five, with `u = V (1 - B)` before the jump and `w = u C1/C2` after it: `B` moves by
    /// `B tj/(R C1)` and `E` by `E (T - tj)/(R C2)` for a relative change of their time constants.
    fn derivatives() -> [f64; 5] {
        let (before, after) = (SwitchedCharge::RESISTANCE * SwitchedCharge::LOW, SwitchedCharge::RESISTANCE * SwitchedCharge::HIGH);
        let (b, e) = ((-SwitchedCharge::START / before).exp(), (-(END - SwitchedCharge::START) / after).exp());
        let share = SwitchedCharge::LOW / SwitchedCharge::HIGH;
        let kept = (1.0 - b) * share;
        // for a relative change of R C1 and of R C2
        let by_before = -b * SwitchedCharge::START / before * share * e;
        let by_after = (kept - 1.0) * e * (END - SwitchedCharge::START) / after;
        [
            (by_before + by_after) / SwitchedCharge::RESISTANCE,
            (by_before + kept * e) / SwitchedCharge::LOW,
            (by_after - kept * e) / SwitchedCharge::HIGH,
            1.0 + (kept - 1.0) * e,
            b / before * share * e + (kept - 1.0) * e / after,
        ]
    }
}

#[test]
fn a_charge_is_kept_across_a_jump_of_its_capacitance() {
    let params = SwitchedCharge::params("GradientSwitched");
    let result = GradientRun::new("switched").by(&params.each_ref().map(String::as_str)).finish();
    for (param, expected) in params.iter().zip(SwitchedCharge::derivatives()) {
        result.holds(RealField::new("GradientSwitched", "end", "x"), param, expected);
    }
}

#[test]
fn a_charge_is_kept_through_a_zero_width_solve() {
    // the capacitance goes to 2u and back within one instant, so x = V (1 - exp(-T/(R C1))): dx/dR = -(T/(R C1)) B/R, dx/dC1 = -(T/(R C1)) B/C1 and
    // dx/dV = 1 - B with B = exp(-T/(R C1))
    let params = SwitchedCharge::params("GradientPassed");
    let field = RealField::new("GradientPassed", "end", "x");
    let result = GradientRun::new("passed").by(&params.each_ref().map(String::as_str)).finish();
    let elapsed = END / (SwitchedCharge::RESISTANCE * SwitchedCharge::LOW);
    let left = (-elapsed).exp();
    let [resistance, low, high, source, start] = params;
    result.holds(field, &resistance, -elapsed * left / SwitchedCharge::RESISTANCE);
    result.holds(field, &low, -elapsed * left / SwitchedCharge::LOW);
    result.holds(field, &source, 1.0 - left);
    // neither the value passed through nor its time moves anything: what is left, for a change of the whole param, is nothing beside the 1 V of the source
    for (param, whole) in [(high, SwitchedCharge::HIGH), (start, SwitchedCharge::START)] {
        let moved = result.derivative(field, &param) * whole;
        assert!(moved.abs() < 1e-6, "{param}: {moved:e} V");
    }
}

#[test]
fn an_integral_takes_its_initial_value_under_a_reset() {
    // y = ic + 1000 k (T^2 - t0^2)/2 with t0 the end of the reset: 0.4 ms, which `start` and `hold` move alike, and 0.3 ms for the reset that rises and falls
    // within one instant, which `hold` does not reach
    const RATE: f64 = 1e3;
    let result = GradientRun::new("reset")
        .by(&["GradientReset.held.ic", "GradientReset.pulsed.ic", "GradientReset.source.k", "GradientReset.start", "GradientReset.hold"])
        .finish();
    for (name, own, other, reset_end, by_hold) in [("held", "GradientReset.held.ic", "GradientReset.pulsed.ic", 0.4e-3, -1.0), ("pulsed", "GradientReset.pulsed.ic", "GradientReset.held.ic", 0.3e-3, 0.0)] {
        let field = RealField::new("GradientReset", "end", name);
        let by_end = -1e3 * RATE * reset_end;
        result.holds(field, own, 1.0);
        assert_eq!(result.derivative(field, other), 0.0, "{name}");
        result.holds(field, "GradientReset.source.k", 1e3 * (END * END - reset_end * reset_end) / 2.0);
        result.holds(field, "GradientReset.start", by_end);
        match by_hold {
            // the instant the longer reset ends at moves, and a step of the other integral with it: what is left is the rounding of its two halves, beside
            // the 0.705 V of the integral itself and the -4e2 V/s of the one the reset holds: 1e-12 V for a change of the whole 0.1 ms
            0.0 => assert!((result.derivative(field, "GradientReset.hold") * 1e-4).abs() < 1e-12, "{name}"),
            _ => result.holds(field, "GradientReset.hold", by_end),
        }
    }
}

#[test]
fn a_commit_due_later_carries_the_value_it_was_given() {
    // k t is sampled at s = 0.3 ms and drives the RC from s + d = 0.5 ms on: x = k s (1 - E), E = exp(-(T - s - d)/tau). The value moves with the sample
    // and with the ramp, the time it lands at with the sample and the lag
    const RATE: f64 = 1e3;
    const SAMPLE: f64 = 0.3e-3;
    const TIME_CONSTANT: f64 = 1e-3;
    let params = ["GradientDelayed.source.k", "GradientDelayed.sample", "GradientDelayed.lag"];
    let result = GradientRun::new("delayed").by(&params).finish();
    let left = (-(END - SAMPLE - 0.2e-3) / TIME_CONSTANT).exp();
    let later = -RATE * SAMPLE * left / TIME_CONSTANT;
    let [held, x] = ["held", "x"].map(|name| RealField::new("GradientDelayed", "end", name));
    result.holds(held, params[0], SAMPLE);
    result.holds(held, params[1], RATE);
    assert_eq!(result.derivative(held, params[2]), 0.0);
    for (param, expected) in params.into_iter().zip([SAMPLE * (1.0 - left), RATE * (1.0 - left) + later, later]) {
        result.holds(x, param, expected);
    }
}

#[test]
fn an_exponential_discharge_has_its_closed_form() {
    // v = v0 - vt ln(1 + r T), r = is exp(v0/vt)/(C vt): the conductance goes over a factor of 11 in the run
    const CURRENT: f64 = 1e-14;
    const CAPACITANCE: f64 = 1e-6;
    const THERMAL: f64 = 25e-3;
    const INITIAL: f64 = 0.6;
    let params = ["GradientDischarge.load.is", "GradientDischarge.storage.c", "GradientDischarge.load.vt"];
    let result = GradientRun::new("discharge").pinned(1e-6).by(&params).finish();
    let grown = CURRENT * (INITIAL / THERMAL).exp() / (CAPACITANCE * THERMAL) * END;
    let part = grown / (1.0 + grown);
    let expected = [-THERMAL * part / CURRENT, THERMAL * part / CAPACITANCE, -(1.0 + grown).ln() + part * (1.0 + INITIAL / THERMAL)];
    for (param, expected) in params.into_iter().zip(expected) {
        result.holds(RealField::new("GradientDischarge", "end", "v"), param, expected);
    }
}

#[test]
fn a_diode_with_charge_agrees_with_the_finite_difference() {
    // the sine takes the diode from cut off to conducting 5 times in a millisecond, and its two charges hold as much as the resistor brings in 20 to 50 us
    const VOLTAGE: RealField = RealField::new("GradientJunction", "end", "v");
    const PARAMS: [(&str, f64); 6] = [
        ("GradientJunction.diode.is", 1e-14),
        ("GradientJunction.diode.tt", 5e-6),
        ("GradientJunction.diode.cj", 20e-9),
        ("GradientJunction.series.r", 1e3),
        ("GradientJunction.source.level", 0.5),
        ("GradientJunction.source.amplitude", 0.4),
    ];
    let pinned = GradientRun::new("junction").pinned(5e-7);
    let result = pinned.clone().by(&PARAMS.map(|(param, _)| param)).finish();
    let noise = GradientRun::PINNED_RELATIVE * result.value(VOLTAGE).abs();
    for (param, value) in PARAMS {
        let difference = FiniteDifference::of(value, noise, |moved| pinned.clone().with(param, moved).finish().value(VOLTAGE));
        difference.holds("junction", param, result.derivative(VOLTAGE, param));
    }
}
