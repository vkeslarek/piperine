//! The gradients through what a design may read a moving value by: a settle reaction, a delay, a slew, a limit, an `Option`, a `Logic`, and a controller in another float (`tests/e2e/gradients/src/gradient_reads.msl`).

use crate::gradients::{GradientRun, RealField};

/// The time of the records, seconds.
const END: f64 = 1e-3;
/// The time of the sample, seconds.
const SAMPLE: f64 = 0.4e-3;
/// The slope of the ramp, volts per second.
const SLOPE: f64 = 1e3;

#[test]
fn a_commit_of_the_settle_phase_carries_the_instant_it_is_made_in() {
    // x(T) = k s (1 - E), E = exp(-(T - s)/tau), tau = 1 ms
    let (time, slope) = ("GradientSettled.at_time", "GradientSettled.source.k");
    let result = GradientRun::new("settled").by(&[time, slope]).finish();
    let end = RealField::new("GradientSettled", "end", "x");
    let left = (-(END - SAMPLE) / 1e-3).exp();
    result.holds(end, slope, SAMPLE * (1.0 - left));
    result.holds(end, time, SLOPE * (1.0 - left) - SLOPE * SAMPLE * left / 1e-3);
}

#[test]
fn a_delay_of_a_moving_potential_moves_by_the_slope_it_had() {
    // y(T) = k (T - td), td = 0.2 ms
    let (lag, slope) = ("GradientLagged.follower.td", "GradientLagged.source.k");
    let result = GradientRun::new("lagged").by(&[lag, slope]).finish();
    let end = RealField::new("GradientLagged", "end", "y");
    result.holds(end, slope, END - 0.2e-3);
    result.holds(end, lag, -SLOPE);
}

#[test]
fn a_potential_of_limited_slope_has_no_derivative_after_it_leaves_its_input() {
    // y(T) = r T - r^2/(2 a), a = 1e6 V/s^2 and r = 400.3 V/s: it leaves the parabola at 0.4003 ms, between two points of the grid
    let (rise, square) = ("GradientSlewed.follower.rise", "GradientSlewed.source.a");
    let result = GradientRun::new("slewed").by(&[rise, square]).finish();
    let end = RealField::new("GradientSlewed", "end", "y");
    result.holds(RealField::new("GradientSlewed", "before", "y"), square, 0.3e-3 * 0.3e-3 / 2.0);
    // while the output follows the input their difference is 0, the level the crossing of the catch-up waits for: whether it touches that at the corner
    // cannot be told, and what the crossing writes is lost. The derivatives would be T - r/a and r^2/(2 a^2)
    for param in [rise, square] {
        let reason = result.missing(end, param);
        assert!(["E0807", "E0808"].contains(&reason.code()), "{param}: {reason}");
        // `cross(gap_back)` of `slew`, after the two crossings of each `above` and `cross(gap)`
        assert!(reason.to_string().contains("GradientSlewed.follower.cross:5"), "{param}: {reason}");
    }
}

#[test]
fn a_limited_potential_has_the_derivative_of_the_potential() {
    // k T = v + R I(v): dv/dk = T/(1 + R g) and dv/dR = -I/(1 + R g), with I = (k T - v)/R and g = (I + is)/vt
    let (slope, resistance) = ("GradientLimited.source.k", "GradientLimited.series.r");
    let result = GradientRun::new("limited").by(&[slope, resistance]).finish();
    let end = RealField::new("GradientLimited", "end", "v");
    let current = (SLOPE * END - result.value(end)) / 1e3;
    let divided = 1.0 + 1e3 * (current + 1e-14) / 25e-3;
    result.holds(end, slope, END / divided);
    result.holds(end, resistance, -current / divided);
}

#[test]
fn a_real_a_logic_chooses_keeps_its_derivative_and_one_in_an_option_is_refused() {
    // both are k s; a real in a variant of an enum carries no derivative, and is never 0 for it
    let (time, slope) = ("GradientWrapped.at_time", "GradientWrapped.source.k");
    let result = GradientRun::new("wrapped").by(&[time, slope]).finish();
    let chosen = RealField::new("GradientWrapped", "chosen", "x");
    result.holds(chosen, slope, SAMPLE);
    result.holds(chosen, time, SLOPE);
    for param in [time, slope] {
        let reason = result.missing(RealField::new("GradientWrapped", "held", "x"), param);
        assert_eq!(reason.code(), "P0010", "{param}: {reason}");
        assert!(reason.to_string().contains("GradientWrapped.held"), "{reason}");
    }
}

#[test]
fn a_controller_in_another_float_has_no_derivative_and_the_plant_beside_it_has() {
    // the true derivative is 2 s (1 - E) = 3.6e-4 s, and never 0
    for (run, top) in [("narrow", "GradientNarrow"), ("wide", "GradientWide")] {
        let slope = format!("{top}.source.k");
        let result = GradientRun::new(run).by(&[&slope]).finish();
        let reason = result.missing(RealField::new(top, "end", "x"), &slope);
        assert_eq!(reason.code(), "P0010", "{run}: {reason}");
        result.holds(RealField::new(top, "rail", "x"), &slope, END);
    }
}
