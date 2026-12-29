//! A sweep that is cancelled, or fails, part way.

use piperine_api::{CancelToken, Failure, RequestOverrides, SessionState, StopReason};

use crate::live_rows::sinks::Live;
use crate::live_rows::Bench;

#[test]
fn a_cancelled_sweep_ends_at_the_next_point_and_keeps_its_rows() {
    // LF-L3: every analysis with points that is no transient
    let bench = Bench::new();
    let logic = RequestOverrides { top: Some("Logic".into()), sweep: Some("s.n".into()), from: Some(0.0), to: Some(9.0), step: Some(1.0), print: Bench::print(&["y"]), ..RequestOverrides::default() };
    let sweeps = Bench::analyses().into_iter().filter(|(analysis, _)| ["dc", "ac", "noise", "sp"].contains(analysis));
    for (analysis, overrides) in sweeps.chain([("dc", logic)]) {
        let mut spec = bench.request(analysis, overrides);
        let whole = bench.open(&spec).run(&mut Live::default()).unwrap_or_else(|f| panic!("{analysis}: {f}"));
        assert!(whole.rows.len() > 4, "{analysis}");

        let token = CancelToken::new();
        let written = bench.directory.path().join("table.csv");
        spec.options.cancel = Some(token.clone());
        spec.options.table_file = Some(written.clone());
        let mut session = bench.open(&spec);
        let mut sink = Live { stop_at_row: Some((token.clone(), 3)), ..Live::default() };
        let stopped = session.run(&mut sink);
        assert!(matches!(stopped, Err(Failure::Cancelled)), "{analysis}: {stopped:?}");
        assert_eq!(sink.rows, whole.rows.to_vec()[..3], "{analysis}");
        assert_eq!(session.table().columns, whole.columns, "{analysis}");
        assert_eq!(session.table().rows, sink.rows, "{analysis}");
        assert!(matches!(session.state(), SessionState::Finished(_)), "{analysis}: {:?}", session.state());
        assert_eq!(session.table_file_rows(), Some(3), "{analysis}");
        assert_eq!(std::fs::read_to_string(&written).expect("the table file").lines().count(), 4, "{analysis}");

        token.reset();
        let mut session = bench.open(&spec);
        let mut sink = Live { stop_at_row: Some((token, 2)), ..Live::default() };
        let stop = session.run_until(&[], None, &mut sink).unwrap_or_else(|f| panic!("{analysis}: {f}"));
        assert_eq!((stop.reason, session.table().rows.len()), (StopReason::Cancelled, 2), "{analysis}");
    }
}

#[test]
fn a_sweep_that_fails_keeps_the_rows_it_made() {
    // `Session::table`: the rows made before the run failed, and the failure with its reason
    let bench = Bench::new();
    let overrides = RequestOverrides { sweep: Some("r1.r".into()), from: Some(2e3), to: Some(-1e3), step: Some(-1e3), print: Bench::print(&["b"]), ..RequestOverrides::default() };
    let mut session = bench.open(&bench.request("dc", overrides));
    let mut sink = Live::default();
    let failure = session.run(&mut sink).expect_err("r = 0 is refused").to_string();
    assert!(failure.contains("E0802") && failure.contains("Top.r1.r"), "{failure}");
    assert_eq!((sink.rows.len(), &session.table().rows), (2, &sink.rows.clone().into()));
    assert_eq!(session.state(), SessionState::Failed);
}
