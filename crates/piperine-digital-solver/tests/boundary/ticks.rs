//! Integer time of the ABI engine (ABI §8.6): the tick count, the session resolution, the nearest
//! tick of a delay and the three ways a delay is not a time (E0502, E0435,
//! `+inf`).

use piperine_digital_solver::tick::{Due, TickResolution, DigitalTick};
use piperine_digital_solver::error::DigitalError;

#[test]
fn the_default_tick_is_one_femtosecond() {
    assert_eq!(TickResolution::default().seconds_per_tick, 1e-15);
}

#[test]
fn a_delay_is_due_at_the_nearest_tick() {
    // C1: a tick of 1 s makes the half-tick boundary exact.
    let r = TickCounts::ticks(1.0);
    let now = DigitalTick(10);
    assert_eq!(r.due(now, 0.4), Ok(Due::NextMicrostep), "below half a tick rounds to no advance");
    assert_eq!(r.due(now, 0.5), Ok(Due::At(DigitalTick(11))), "half a tick rounds up");
    assert_eq!(r.due(now, 0.6), Ok(Due::At(DigitalTick(11))), "above half a tick");
    assert_eq!(r.due(now, 2.4), Ok(Due::At(DigitalTick(12))));
    assert_eq!(r.due(now, 2.6), Ok(Due::At(DigitalTick(13))));
    // the default resolution: 3 ns is 3_000_000 femtoseconds
    assert_eq!(TickResolution::default().due(DigitalTick(5), 3e-9), Ok(Due::At(DigitalTick(5 + 3_000_000))));
}

#[test]
fn a_non_advancing_delay_is_the_next_microstep() {
    let r = TickCounts::ticks(1e-9);
    let now = DigitalTick(7);
    assert_eq!(r.due(now, 0.0), Ok(Due::NextMicrostep));
    assert_eq!(r.due(now, -3e-9), Ok(Due::NextMicrostep));
    assert_eq!(r.due(now, f64::NEG_INFINITY), Ok(Due::NextMicrostep));
    assert_eq!(r.due(now, 0.25e-9), Ok(Due::NextMicrostep), "a quarter of a tick");
}

#[test]
fn a_negative_time_on_a_half_tick_goes_to_the_later_tick() {
    // §15 T2: -2.5 s is between the ticks -3 and -2, and 2.5 s between 2 and 3
    let r = TickCounts::ticks(1.0);
    assert_eq!(r.tick_of(-2.5), Ok(DigitalTick(-2)));
    assert_eq!(r.tick_of(-2.6), Ok(DigitalTick(-3)));
    assert_eq!(r.tick_of(2.5), Ok(DigitalTick(3)));
}

#[test]
fn a_time_outside_the_tick_range_is_e0502() {
    let r = TickResolution::default();
    assert_eq!(r.tick_of(2.0e-15), Ok(DigitalTick(2)));
    for seconds in [1e30, -1e30, f64::NAN, f64::INFINITY] {
        match r.tick_of(seconds) {
            Err(DigitalError::TickRange { code, .. }) => assert_eq!(code, "E0502"),
            other => panic!("{seconds}: expected E0502, got {other:?}"),
        }
    }
    // a due instant that overflows the count, its time written as a person does
    match r.due(DigitalTick(i64::MAX - 1), 5e-15) {
        Err(error @ DigitalError::TickRange { code: "E0502", .. }) => assert!(error.to_string().starts_with("E0502: 5 fs is outside the range of the tick count"), "{error}"),
        other => panic!("expected E0502, got {other:?}"),
    }
}

#[test]
fn a_whole_second_is_its_own_tick_past_2_to_the_52() {
    // §15 T2: 7 s and 8 s over the f64 nearest 1e-15 are one tick short
    for seconds in 1..=9_i64 {
        assert_eq!(TickResolution::default().tick_of(seconds as f64), Ok(DigitalTick(seconds * 1_000_000_000_000_000)));
    }
    // a tick that is no whole part of a second
    assert_eq!(TickCounts::ticks(3.0).tick_of(3.0 * 2.0_f64.powi(51)), Ok(DigitalTick(1 << 51)));
}

#[test]
fn a_nan_delay_is_e0435() {
    match TickResolution::default().due(DigitalTick(0), f64::NAN) {
        Err(DigitalError::NanDelay { code, .. }) => assert_eq!(code, "E0435"),
        other => panic!("expected E0435, got {other:?}"),
    }
}

#[test]
fn an_infinite_delay_never_comes_due() {
    assert_eq!(TickResolution::default().due(DigitalTick(0), f64::INFINITY), Ok(Due::Never));
}

/// The tick counts the time tests use.
struct TickCounts;

impl TickCounts {
    /// The ticks helper `ticks`.
    fn ticks(seconds_per_tick: f64) -> TickResolution {
        TickResolution { seconds_per_tick, discrete_alone: false }
    }
}

#[test]
fn the_time_of_a_tick_is_the_number_nearest_it() {
    let r = TickResolution::default();
    // the number names its tick again under 2^50 ticks; past them numbers are half a tick apart and more, and the count of
    // one may round to another tick within that spacing (GAPS V46): around 2^52, the tick beside
    for tick in (0..1_000_000_i64).map(|k| k * 1_000_003) {
        assert_eq!(r.tick_of(r.seconds_of(tick)), Ok(DigitalTick(tick)));
    }
    for tick in (-500..500).map(|k| (1_i64 << 52) + k) {
        let named = r.tick_of(r.seconds_of(tick)).expect("in range").0;
        assert!((tick - 1..=tick + 1).contains(&named), "{tick}: {named}");
    }
    // a whole number of nanoseconds is told as it is written
    assert!((0..1_000_000_i64).all(|k| r.seconds_of(k * 1_000_000) == k as f64 / 1e9));
}
