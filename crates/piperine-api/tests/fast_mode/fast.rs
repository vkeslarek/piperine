//! LF-F1 to LF-F5 and LF-F12: what a fast run keeps of the normal one, what it saves, and where it still steps under
//! its fast step.

use crate::circuit::{Circuit, Ran};

/// What is read off the wave of a run.
struct Wave(Vec<(f64, f64)>);

impl Wave {
    /// The wave of `ran`.
    fn of(ran: &Ran) -> Wave {
        Wave(ran.wave())
    }

    /// The mean over time from `from` to the end, each step weighted by its length.
    fn mean_from(&self, from: f64) -> f64 {
        let tail: Vec<_> = self.0.iter().filter(|(time, _)| *time >= from).collect();
        let area: f64 = tail.windows(2).map(|pair| (pair[1].0 - pair[0].0) * (pair[0].1 + pair[1].1) / 2.0).sum();
        area / (tail[tail.len() - 1].0 - tail[0].0)
    }

    /// The largest magnitude from `from` to the end.
    fn largest_from(&self, from: f64) -> f64 {
        self.0.iter().filter(|(time, _)| *time >= from).fold(0.0, |worst, (_, value)| value.abs().max(worst))
    }

    /// The frequency of the rising crossings of the middle level from `from` to the end.
    fn frequency_from(&self, from: f64) -> f64 {
        let tail: Vec<_> = self.0.iter().filter(|(time, _)| *time >= from).copied().collect();
        let (low, high) = tail.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), (_, value)| (value.min(low), value.max(high)));
        let level = (low + high) / 2.0;
        let rises: Vec<f64> = tail
            .windows(2)
            .filter(|pair| pair[0].1 < level && pair[1].1 >= level)
            .map(|pair| pair[0].0 + (level - pair[0].1) * (pair[1].0 - pair[0].0) / (pair[1].1 - pair[0].1))
            .collect();
        (rises.len() - 1) as f64 / (rises[rises.len() - 1] - rises[0])
    }
}

/// Holds `value` within `share` of `reference`.
struct Within;

impl Within {
    /// Fails unless `value` is within `share` of `reference`.
    fn check(value: f64, reference: f64, share: f64) {
        assert!((value - reference).abs() <= share * reference.abs(), "{value} is not within {share} of {reference}");
    }
}

#[test]
fn a_fast_buck_takes_few_steps_and_keeps_its_mean_and_instants() {
    let circuit = Circuit::BUCK;
    let (normal, fast) = (circuit.run(), circuit.run_at(Some(circuit.default_fast_step())));
    assert!(fast.steps().0 * 5 <= normal.steps().0, "{:?} against {:?}", fast.steps(), normal.steps());
    let from = 0.75 * circuit.stop;
    Within::check(Wave::of(&fast).mean_from(from), Wave::of(&normal).mean_from(from), 0.01);
    // twenty edges of the pulse, at the same instants: the discrete side of a fast run is that of the normal one
    let instants = |ran: &Ran| ran.records.iter().map(|record| record.time.map(f64::to_bits)).collect::<Vec<_>>();
    assert_eq!(instants(&fast), instants(&normal));
    assert!(instants(&fast).len() >= 19);
    // what was not checked is counted
    let counts = fast.fast();
    assert!(counts.untested_steps > 0 && counts.untested_steps <= fast.steps().0, "{counts:?}");
    assert!(counts.untested_time > 0.0 && counts.untested_time <= circuit.stop, "{counts:?}");
    // no step under the fast step is proposed: the closest points are the landing 1 ns after an edge, where the ramp ends
    assert!(counts.close_points > 0 && (counts.closest - 1e-9).abs() < 1e-12, "{counts:?}");
    assert!(counts.worst_error > 1.0 && counts.worst_state.is_some() && counts.worst_time > 0.0, "{counts:?}");
    assert_eq!(normal.fast(), Default::default(), "a normal run counts nothing");
}

#[test]
fn a_fast_ring_keeps_its_frequency() {
    let circuit = Circuit::RING;
    let (normal, fast) = (circuit.run(), circuit.run_at(Some(circuit.default_fast_step())));
    let from = 0.5 * circuit.stop;
    Within::check(Wave::of(&fast).frequency_from(from), Wave::of(&normal).frequency_from(from), 0.01);
    assert!(fast.steps().0 < normal.steps().0);
}

#[test]
fn a_fast_oscillator_keeps_what_its_steps_see_and_loses_the_rest() {
    let circuit = Circuit::TANK;
    let last_period = circuit.stop - 1e-6;
    let normal = Wave::of(&circuit.run()).largest_from(last_period);
    // the default step is a fiftieth of the period
    let fast = circuit.run_at(Some(circuit.default_fast_step()));
    Within::check(Wave::of(&fast).largest_from(last_period), normal, 0.01);
    // nothing happens in a tank: no step under the fast step is asked for, but the one that lands on the stop
    assert!(fast.fast().close_points <= 1, "{:?}", fast.fast());
    // four steps a period: the amplitude falls, it does not ring on
    let coarse = Wave::of(&circuit.run_at(Some(250e-9))).largest_from(last_period);
    assert!(coarse < 0.7 * normal, "{coarse} of {normal}");
}

#[test]
fn a_fast_run_raises_a_bound_and_still_locates_each_crossing() {
    let circuit = Circuit::WATCHED_TANK;
    let fast = circuit.run_at(Some(circuit.default_fast_step()));
    // the model asks for a step of 1 ns, 20 000 steps to the stop: a fast run takes the fast step
    assert!(fast.fast().raised_bounds > 0 && fast.steps().0 < 2000, "{:?} {:?}", fast.steps(), fast.fast());
    assert!(fast.records.len() >= 19, "a record a period, {}", fast.records.len());
    // a step of 20 ns moves the node by 15 V; a located crossing is within a picosecond of the zero
    for record in fast.records.iter().filter(|record| record.time != Some(0.0)) {
        let at_the_instant = fast.wave().iter().find(|(time, _)| Some(*time) == record.time).map(|(_, value)| *value);
        assert!(at_the_instant.is_some_and(|value| value.abs() < 0.01), "{:?} {at_the_instant:?}", record.time);
    }
}

#[test]
fn a_fast_run_restarts_at_the_fast_step_after_a_host_write() {
    let circuit = Circuit::TANK;
    let ran = circuit.run_writing(circuit.default_fast_step(), "r1.r", 2.0, 10e-6);
    // the one point that may lie closer than the fast step is the landing on the write
    assert!(ran.fast().close_points <= 1, "{:?}", ran.fast());
}

#[test]
fn a_fast_run_steps_under_the_fast_step_where_newton_fails() {
    let circuit = Circuit::STEEP;
    let ran = circuit.run_at(Some(circuit.stop / 100.0));
    let (accepted, _, rejected_newton) = ran.steps();
    assert!(rejected_newton > 0 && ran.fast().close_points > 0, "{rejected_newton} {:?}", ran.fast());
    assert_eq!(ran.wave().len(), accepted + 1);
    assert_eq!(ran.wave().last().map(|(time, _)| *time), Some(circuit.stop));
}

#[test]
fn a_fast_run_retakes_a_rejected_step_no_shorter_than_the_fast_step() {
    let circuit = Circuit::STEEP;
    let ran = circuit.run_at(Some(circuit.default_fast_step()));
    let (_, rejected_truncation, _) = ran.steps();
    assert!(rejected_truncation > 0, "{:?}", ran.steps());
    // the circuit has no event and no landing before its stop: only Newton or the stop could put two points closer
    assert_eq!(ran.fast().close_points, 0, "{:?}", ran.fast());
}
