//! LF-F7 and LF-F9 to LF-F11: what a fast run says of itself, and the requests no fast run answers.

use piperine_api::{Failure, RequestOverrides};

use crate::circuit::Circuit;

#[test]
fn a_run_that_says_fast_reports_what_it_did_not_check() {
    let circuit = Circuit::BUCK;
    let ran = Circuit::finish(circuit.open_with(|overrides| overrides.fast = Some(true)));
    let report = ran.session.outcome().fast.clone().expect("a fast run leaves its report");
    // no step given: the stop time over 1000
    assert_eq!(report.step, circuit.stop / 1000.0);
    assert_eq!(ran.table_fast_step(), Some(report.step));
    let counts = ran.fast();
    assert_eq!((report.steps, report.untested_steps), (ran.steps().0, counts.untested_steps));
    assert!(report.untested_time > 0.0 && report.untested_time < 1.0, "a share of the run, {report:?}");
    assert_eq!(report.untested_time, counts.untested_time / circuit.stop);
    assert_eq!((report.worst_error, report.worst_time, report.raised_bounds, report.close_points, report.closest), (counts.worst_error, counts.worst_time, counts.raised_bounds, counts.close_points, counts.closest));
    // the state by its path: the current of the inductor
    assert_eq!(report.worst_state.as_deref(), Some("Buck.l1.b0.charge"), "{report:?}");
    let normal = circuit.run();
    assert!(normal.session.outcome().fast.is_none() && normal.table_fast_step().is_none());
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
    // the largest step itself is a fast step
    assert!(Circuit::BUCK.request(|asked| asked.fast_step = Some(stop / 100.0)).spec.is_ok());
}
