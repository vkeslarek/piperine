//! A transient suspended and gone on with.

use piperine_api::{CancelToken, Failure, RequestOverrides, SessionState};

use crate::live_rows::sinks::Live;
use crate::live_rows::Bench;

#[test]
fn a_transient_suspended_twice_gives_the_run_never_suspended() {
    // LF-L4: the table, the rows handed and the records, a print grid and every step, normal and fast; a fast run also
    // counts what it did not check as the run never suspended does
    let bench = Bench::new();
    for (print_step, fast_step) in [(Some(50e-9), None), (None, None), (Some(50e-9), Some(20e-9)), (None, Some(20e-9))] {
        let overrides = RequestOverrides { stop: Some(2e-6), print_step, fast_step, print: Bench::print(&["b", "clk"]), ..RequestOverrides::default() };
        let mut spec = bench.request("transient", overrides);
        let mut whole = Live::default();
        let mut unsuspended = bench.open(&spec);
        let table = unsuspended.run(&mut whole).unwrap_or_else(|f| panic!("{f}"));
        let report = unsuspended.outcome().fast.clone();
        assert_eq!(report.as_ref().map(|report| report.untested_steps > 0), fast_step.map(|_| true), "{report:?}");
        assert_eq!(whole.columns, vec![table.columns.clone()]);
        assert_eq!(whole.rows, table.rows);
        assert!(whole.records.len() > 8, "{} records", whole.records.len());

        let token = CancelToken::new();
        spec.options.cancel = Some(token.clone());
        let mut session = bench.open(&spec);
        let mut sink = Live { stop_at_record: Some((token.clone(), vec![3, 7])), ..Live::default() };
        for _ in 0..2 {
            let stopped = session.run(&mut sink);
            assert!(matches!(stopped, Err(Failure::Cancelled)), "{stopped:?}");
            assert!(matches!(session.state(), SessionState::Suspended(_)), "{:?}", session.state());
            assert_eq!(session.table().rows, sink.rows);
            token.reset();
        }
        let resumed = session.run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(resumed, table);
        assert_eq!((resumed.fast_step, &session.outcome().fast), (fast_step, &report));
        assert_eq!((sink.rows, sink.records, sink.columns), (whole.rows, whole.records, whole.columns));
    }
}
