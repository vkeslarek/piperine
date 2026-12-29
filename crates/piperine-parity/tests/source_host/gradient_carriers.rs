//! The gradients through real carriers no partial of an `analog` body stands for, an element of an array and `others()`, and through `prev()` in a reaction (`tests/e2e/gradients/`).

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

use crate::gradients::{GradientResult, GradientRun, RealField};

/// The time constant of the RC of every fixture here, `1k` by `1u`, seconds.
const TIME_CONSTANT: f64 = 1e-3;

/// The value of a record, held beside its derivatives: a read of the wrong thing is a wrong value too.
struct Reading;

impl Reading {
    /// Holds the value of `field` in the run `fixture`, a voltage a source sets, to `expected`.
    fn holds(result: &GradientResult, fixture: &str, field: RealField, expected: f64) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(fixture, field.name, Coordinate::OperatingPoint), expected, result.value(field));
    }
}

/// `gradient_array.msl`: `bank = [0.25, a b, a^2]` from `start` on, read by a constant index and by an index the run changes.
struct Bank;

impl Bank {
    /// The first factor of the levels.
    const A: f64 = 1.5;
    /// The second.
    const B: f64 = 2.0;
    /// The instant the bank is written, seconds.
    const START: f64 = 0.3e-3;
    /// The instant the index moves from the element `a b` to the element 0.25, seconds.
    const MOVED: f64 = 1e-3;
    /// The params, in the order of the derivatives below.
    const PARAMS: [&'static str; 3] = ["GradientArray.a", "GradientArray.b", "GradientArray.start"];

    /// The derivatives of the capacitor's voltage `a b (1 - exp(-(t - start)/tau))` while the index is on `a b`.
    fn charging(time: f64) -> [f64; 3] {
        let left = (-(time - Bank::START) / TIME_CONSTANT).exp();
        [Bank::B * (1.0 - left), Bank::A * (1.0 - left), -Bank::A * Bank::B * left / TIME_CONSTANT]
    }

    /// The same once the index is on 0.25, whose own derivative is 0: what was there at the move decays.
    fn released(time: f64) -> [f64; 3] {
        Bank::charging(Bank::MOVED).map(|derivative| derivative * (-(time - Bank::MOVED) / TIME_CONSTANT).exp())
    }

    /// Holds the derivatives of the field `name` of the record `stream`, by the three params.
    fn holds(result: &GradientResult, stream: &'static str, name: &'static str, expected: [f64; 3]) {
        for (param, expected) in Bank::PARAMS.into_iter().zip(expected) {
            result.holds(RealField::new("GradientArray", stream, name), param, expected);
        }
    }
}

#[test]
fn an_element_of_an_array_of_carriers_carries_its_own_slope() {
    // the constant index reads a^2: 2 a = 3 by a, and 0 by b and by the instant, which are not in a^2. The other index reads a b, then 0.25
    let result = GradientRun::new("array").by(&Bank::PARAMS).finish();
    for (stream, chosen) in [("before", 3.0), ("after", 0.25)] {
        Reading::holds(&result, "array", RealField::new("GradientArray", stream, "fixed"), 2.25);
        Reading::holds(&result, "array", RealField::new("GradientArray", stream, "chosen"), chosen);
        Bank::holds(&result, stream, "fixed", [2.0 * Bank::A, 0.0, 0.0]);
    }
    // 0.9 ms: 9.0237673e-1, 6.7678255e-1 and -1.6464349e3 for the capacitor
    Bank::holds(&result, "before", "chosen", [Bank::B, Bank::A, 0.0]);
    Bank::holds(&result, "before", "cap", Bank::charging(0.9e-3));
    // 1.5 ms: the element is the number 0.25, so its derivative is 0 in the closed form, and the capacitor still has 6.1067290e-1, 4.5800467e-1 and
    // -9.0358264e2 of what it was charged with
    Bank::holds(&result, "after", "chosen", [0.0; 3]);
    Bank::holds(&result, "after", "cap", Bank::released(1.5e-3));
}

#[test]
fn the_previous_value_of_an_element_that_stopped_moving_keeps_its_slope() {
    // the element 1 goes 0, a b, 0.25 and the element 0 goes 0, 0.25, a b. At 1.5 ms the element 1 has the slope 0 and its previous value a b has b and a;
    // the element 0 has b and a and its previous value 0.25 has 0. At 0.9 ms both previous values are the initial 0
    let params = ["GradientPrevious.source.a", "GradientPrevious.source.b"];
    let result = GradientRun::new("previous").by(&params).finish();
    let (moving, still) = ([2.0, 1.5], [0.0, 0.0]);
    let expected = [
        ("before", [("present", 3.0, moving), ("fixed", 0.0, still), ("low", 0.0, still), ("high", 0.0, still)]),
        ("after", [("present", 0.25, still), ("fixed", 3.0, moving), ("low", 0.25, still), ("high", 3.0, moving)]),
    ];
    for (stream, fields) in expected {
        for (name, value, slopes) in fields {
            let field = RealField::new("GradientPrevious", stream, name);
            Reading::holds(&result, "previous", field, value);
            for (param, slope) in params.into_iter().zip(slopes) {
                result.holds(field, param, slope);
            }
        }
    }
}

#[test]
fn a_previous_value_in_an_analog_body_is_refused_when_the_element_moves() {
    // the true derivative of v(previous) by a is b = 2 at 1.5 ms, and none is kept there: the run says so, and never gives 0
    GradientRun::new("previous_block").finish();
    let (code, message) = GradientRun::new("previous_block").by(&["GradientPreviousBlock.source.a"]).refusal();
    assert_eq!(code, "P0010", "{message}");
    assert!(message.contains("bank"), "it names the array: {message}");
    // the source beside it moves no element: the same read is then a true 0, and its own voltage has 1
    let beside = "GradientPreviousBlock.beside.dc";
    let result = GradientRun::new("previous_block").by(&[beside]).finish();
    result.holds(RealField::new("GradientPreviousBlock", "after", "plain"), beside, 1.0);
    result.holds(RealField::new("GradientPreviousBlock", "after", "previous"), beside, 0.0);
}

/// `gradient_others.msl`: a net that adds up `steady`, `late^2` from the instant on, and the reader's own drive.
struct AddedDrives;

impl AddedDrives {
    /// The root of the late drive.
    const LATE: f64 = 1.5;
    /// The time from the change of the late drive to the record, seconds.
    const SINCE: f64 = 1.2e-3 - 0.3e-3;
    /// The params, in the order of the derivatives below: the steady drive, the root of the late one, the reader's own drive and the instant.
    const PARAMS: [&'static str; 4] = ["GradientOthers.steady.level", "GradientOthers.late.level", "GradientOthers.reader.own", "GradientOthers.late.start"];

    /// The derivatives of the capacitor's voltage `steady + late^2 (1 - exp(-SINCE/tau))`.
    fn capacitor() -> [f64; 4] {
        let left = (-AddedDrives::SINCE / TIME_CONSTANT).exp();
        [1.0, 2.0 * AddedDrives::LATE * (1.0 - left), 0.0, -AddedDrives::LATE * AddedDrives::LATE * left / TIME_CONSTANT]
    }
}

#[test]
fn what_the_other_drives_resolve_to_carries_their_slopes() {
    // others() is 0.5 + 1.5^2 = 2.75 and leaves the reader's 4 out, so its derivative by it is 0; the whole net is 6.75, and there it is 1. The
    // capacitor has 1, 1.7802910, 0 and -9.1478173e2
    let result = GradientRun::new("others").by(&AddedDrives::PARAMS).finish();
    let field = |name| RealField::new("GradientOthers", "end", name);
    let slope = 2.0 * AddedDrives::LATE;
    for (name, value) in [("rest", 2.75), ("whole", 6.75)] {
        Reading::holds(&result, "others", field(name), value);
    }
    for (name, expected) in [("rest", [1.0, slope, 0.0, 0.0]), ("whole", [1.0, slope, 1.0, 0.0]), ("cap", AddedDrives::capacitor())] {
        for (param, expected) in AddedDrives::PARAMS.into_iter().zip(expected) {
            result.holds(field(name), param, expected);
        }
    }
}

/// A value and its derivatives by the gain, by the reference and by the resistance.
#[derive(Clone, Copy)]
struct Carried {
    /// The value.
    value: f64,
    /// The three derivatives.
    slopes: [f64; 3],
}

impl Carried {
    /// A constant.
    const ZERO: Carried = Carried { value: 0.0, slopes: [0.0; 3] };
}

/// A loop of `gradient_integrator.msl` on paper: the level after the sample `n` is the level of `reach` samples before it plus `ki (reference - x)`, and
/// the voltage `x` of the RC goes to the level with `tau = R C`.
struct SampledLoop {
    /// How many samples back the level added to is: 1 for the integral, 2 for the one that reads `prev()` before its commit.
    reach: usize,
}

impl SampledLoop {
    /// The gain.
    const GAIN: f64 = 0.4;
    /// The voltage the loop is held at.
    const REFERENCE: f64 = 1.0;
    /// The resistance, ohms.
    const RESISTANCE: f64 = 1e3;
    /// The time between two samples, seconds.
    const PERIOD: f64 = 0.25e-3;
    /// The time from the fifth sample to the record, seconds.
    const AFTER: f64 = 1.4e-3 - 5.0 * SampledLoop::PERIOD;

    /// The new level `S + ki e` with `e = reference - x`: `dS - ki dx`, with `e` more by the gain and `ki` more by the reference.
    fn sampled(before: Carried, voltage: Carried) -> Carried {
        let error = SampledLoop::REFERENCE - voltage.value;
        let mut slopes = [0.0; 3];
        for (index, own) in [error, SampledLoop::GAIN, 0.0].into_iter().enumerate() {
            slopes[index] = before.slopes[index] - SampledLoop::GAIN * voltage.slopes[index] + own;
        }
        Carried { value: before.value + SampledLoop::GAIN * error, slopes }
    }

    /// `S + (x - S) E` a time `span` later, `E = exp(-span/(R C))`: `dS (1 - E) + dx E`, and `(x - S) E span/(R^2 C)` more by the resistance.
    fn settled(level: Carried, voltage: Carried, span: f64) -> Carried {
        let left = (-span / TIME_CONSTANT).exp();
        let by_resistance = (voltage.value - level.value) * left * span / (SampledLoop::RESISTANCE * TIME_CONSTANT);
        let mut slopes = [0.0; 3];
        for (index, own) in [0.0, 0.0, by_resistance].into_iter().enumerate() {
            slopes[index] = level.slopes[index] * (1.0 - left) + voltage.slopes[index] * left + own;
        }
        Carried { value: level.value + (voltage.value - level.value) * left, slopes }
    }

    /// The level and the voltage at the record, five samples in.
    fn end(&self) -> [Carried; 2] {
        let mut levels = vec![Carried::ZERO];
        let mut voltage = Carried::ZERO;
        for sample in 1..=5_usize {
            let level = SampledLoop::sampled(levels[sample.saturating_sub(self.reach)], voltage);
            levels.push(level);
            voltage = SampledLoop::settled(level, voltage, if sample == 5 { SampledLoop::AFTER } else { SampledLoop::PERIOD });
        }
        [levels[5], voltage]
    }

    /// Holds the derivatives of the loop `name` of a run, by its own three params, to those of this one.
    fn holds(&self, name: &'static str) {
        let params = [format!("GradientIntegrator.{name}.ki"), format!("GradientIntegrator.{name}.reference"), format!("GradientIntegrator.{name}_series.r")];
        let result = GradientRun::new("integrator").by(&params.each_ref().map(String::as_str)).finish();
        for (field, expected) in ["level", "cap"].into_iter().zip(self.end()) {
            for (param, slope) in params.iter().zip(expected.slopes) {
                result.holds(RealField::new("GradientIntegrator", name, field), param, slope);
            }
        }
    }
}

#[test]
fn an_integral_through_its_previous_value_has_the_slopes_of_the_integral() {
    // the level: 2.4018272 by ki, 1.4540999 by the reference and 3.5574694e-4 by R; the capacitor: 1.4687399, 7.3299726e-1 and -3.5393881e-4. After the
    // commit `prev()` is the level before the sample, so the restated loop is the direct one
    for name in ["direct", "restated"] {
        SampledLoop { reach: 1 }.holds(name);
    }
}

#[test]
fn a_previous_value_read_before_the_commit_is_one_sample_older() {
    // `integral <- integral.prev() + ki e` in the sample itself adds to the level of two samples back (part II, 5.3.7): 2.0290754, 9.9515202e-1 and
    // 1.2149904e-4 for the level, 9.6490487e-1, 4.5067577e-1 and -2.3363836e-4 for the capacitor
    SampledLoop { reach: 2 }.holds("prior");
}
