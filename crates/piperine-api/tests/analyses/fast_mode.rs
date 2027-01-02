//! LF-F1 to LF-F12: what a fast transient keeps of the normal one, what it saves, where it still steps under its fast step,
//! what it says of itself, and the requests no fast run answers. The circuits are a buck stage with a PWM in logic, a ring
//! of five MOS1 inverters and an LC tank of 1 MHz; their normal runs are held to the exact steps, rejections, table and
//! records of the commit before the fast transient.

mod circuit;

use piperine_api::{Failure, HostValue, RequestOverrides};
use piperine_solver::prelude::Seconds;

use circuit::{Circuit, Ran};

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
fn a_fast_buck_keeps_its_mean_and_instants_and_reports_what_it_did_not_check() {
    let circuit = Circuit::BUCK;
    // no step given: the stop time over 1000
    let (normal, fast) = (circuit.run(), Circuit::finish(circuit.open_with(|asked| asked.fast = Some(true))));
    assert!(fast.steps().0 * 5 <= normal.steps().0, "{:?} against {:?}", fast.steps(), normal.steps());
    let from = 0.75 * circuit.stop;
    Within::check(Wave::of(&fast).mean_from(from), Wave::of(&normal).mean_from(from), 0.01);
    // twenty edges of the pulse, at the same instants: the discrete side of a fast run is that of the normal one
    let instants = |ran: &Ran| ran.records.iter().map(|record| record.time.map(f64::to_bits)).collect::<Vec<_>>();
    assert_eq!(instants(&fast), instants(&normal));
    assert!(instants(&fast).len() >= 19);
    let (report, counts) = (fast.session.outcome().fast.clone().expect("a fast run leaves its report"), fast.fast());
    assert_eq!((report.step, fast.table_fast_step()), (circuit.default_fast_step(), Some(circuit.default_fast_step())));
    assert_eq!((report.steps, report.untested_steps), (fast.steps().0, counts.untested_steps));
    assert!(report.untested_steps > 0 && report.untested_steps <= report.steps, "{report:?}");
    assert_eq!(report.untested_time, counts.untested_time / circuit.stop);
    assert!(report.untested_time > 0.0 && report.untested_time < 1.0, "a share of the run, {report:?}");
    // no step under the fast step is proposed: the closest points are the landing 1 ns after an edge, where the ramp ends
    assert!(report.close_points > 0 && (report.closest - 1e-9).abs() < 1e-12, "{report:?}");
    // every pulse of this run is longer than the fast step: an edge goes and stays
    assert_eq!((report.pulses, &report.first_pulse, report.warning()), (0, &None, None));
}

#[test]
fn a_fast_run_counts_a_pulse_shorter_than_its_fast_step() {
    // the buck with a pulse of 100 ns, a fifth of the default fast step
    let narrow = Circuit::finish(Circuit::BUCK.open_with(|asked| {
        asked.fast = Some(true);
        asked.params = vec![("pulse.high".into(), HostValue::Real(100e-9))];
    }));
    let report = narrow.session.outcome().fast.clone().expect("a fast run leaves its report");
    let (time, node) = report.first_pulse.clone().expect("the first pulse");
    // one a period and a node at most: ten periods
    assert!(report.pulses >= 9 && node.starts_with("Buck.") && time < 60e-6, "{report:?}");
    let pulses = report.pulses;
    assert_eq!(report.warning(), Some(format!("{pulses} pulses shorter than the fast step, first at {} on {node}", Seconds(time))));
}

#[test]
fn a_fast_ring_keeps_its_frequency() {
    let circuit = Circuit::RING;
    let (normal, fast) = (circuit.run(), circuit.run_at(circuit.default_fast_step()));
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
    let fast = circuit.run_at(circuit.default_fast_step());
    Within::check(Wave::of(&fast).largest_from(last_period), normal, 0.01);
    // nothing happens in a tank: no step under the fast step is asked for, but the one that lands on the stop
    assert!(fast.fast().close_points <= 1, "{:?}", fast.fast());
    // four steps a period: the amplitude falls, it does not ring on
    let coarse = Wave::of(&circuit.run_at(250e-9)).largest_from(last_period);
    assert!(coarse < 0.7 * normal, "{coarse} of {normal}");
    // a write of the host restarts the integration at the fast step: only the landing on the write may lie closer
    let written = circuit.run_writing(circuit.default_fast_step(), "r1.r", 2.0, 10e-6);
    assert!(written.fast().close_points <= 1, "{:?}", written.fast());
}

#[test]
fn a_fast_run_raises_a_bound_and_still_locates_each_crossing() {
    let circuit = Circuit::WATCHED_TANK;
    let fast = circuit.run_at(circuit.default_fast_step());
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
fn a_fast_run_goes_under_the_fast_step_for_newton_and_not_for_the_truncation_error() {
    let circuit = Circuit::STEEP;
    let coarse = circuit.run_at(circuit.stop / 100.0);
    let (accepted, _, rejected_newton) = coarse.steps();
    assert!(rejected_newton > 0 && coarse.fast().close_points > 0, "{rejected_newton} {:?}", coarse.fast());
    assert_eq!(coarse.wave().len(), accepted + 1);
    assert_eq!(coarse.wave().last().map(|(time, _)| *time), Some(circuit.stop));
    // the circuit has no event and no landing before its stop: only Newton or the stop could put two points closer
    let fine = circuit.run_at(circuit.default_fast_step());
    assert!(fine.steps().1 > 0, "a step longer than the fast step is rejected, {:?}", fine.steps());
    assert_eq!(fine.fast().close_points, 0, "{:?}", fine.fast());
}

#[test]
fn a_step_asked_at_the_floor_is_not_tested_late_in_a_run() {
    let circuit = Circuit::LATE_SINE;
    // the floor is the fast step
    let fast = circuit.run_at(930e-9);
    assert_eq!(fast.wave().last().map(|(time, _)| *time), Some(circuit.stop));
    // the floor is `dt_min`
    let precise = Circuit::finish(circuit.open_with(|asked| asked.dt_min = Some(50e-9)));
    assert_eq!(precise.wave().last().map(|(time, _)| *time), Some(circuit.stop));
}

#[test]
fn a_run_that_cannot_be_fast_is_refused_before_it_starts() {
    let stop = Circuit::BUCK.stop;
    let cases: [(&str, fn(&mut RequestOverrides, f64)); 8] = [
        ("fast_step", |asked, _| (asked.analysis, asked.stop, asked.fast_step) = (Some("op".into()), None, Some(1e-6))),
        ("fast", |asked, _| (asked.analysis, asked.stop, asked.fast) = (Some("op".into()), None, Some(true))),
        ("fast_step", |asked, _| (asked.fast_step, asked.gradients) = (Some(1e-6), vec!["r1.r".into()])),
        ("fast_step", |asked, _| asked.fast_step = Some(-1e-6)),
        ("fast_step", |asked, stop| asked.fast_step = Some(stop / 50.0)),
        ("fast_step", |asked, _| (asked.fast_step, asked.dt_min) = (Some(1e-9), Some(2e-9))),
        ("fast", |asked, stop| (asked.fast, asked.max_step) = (Some(true), Some(stop / 5000.0))),
        ("fast", |asked, _| (asked.fast, asked.fast_step) = (Some(false), Some(1e-6))),
    ];
    for (key, ask) in cases {
        let refusal = Circuit::BUCK.request(|asked| ask(asked, stop)).spec.err();
        assert!(matches!(&refusal, Some(Failure::Host { code: "P0010", message }) if message.contains(&format!("`{key}`"))), "{key}: {refusal:?}");
    }
    // the largest step itself is a fast step, also where the division by 100 leaves it an ulp under the number written
    for (stop, fast_step) in [(stop, stop / 100.0), (100e-9, 1e-9)] {
        assert!(Circuit::BUCK.request(|asked| (asked.stop, asked.fast_step) = (Some(stop), Some(fast_step))).spec.is_ok());
    }
}
