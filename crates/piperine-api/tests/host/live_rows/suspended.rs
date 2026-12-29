//! A transient suspended and gone on with.

use piperine_api::{CancelToken, Failure, RequestOverrides, SessionState};

use super::sinks::Live;
use super::Bench;

#[test]
fn a_transient_suspended_twice_gives_the_run_never_suspended() {
    // LF-L4: the table, the rows handed and the records, a print grid and every step
    let bench = Bench::new();
    for print_step in [Some(50e-9), None] {
        let overrides = RequestOverrides { stop: Some(2e-6), print_step, print: Bench::print(&["b", "clk"]), ..RequestOverrides::default() };
        let mut spec = bench.request("transient", overrides);
        let mut whole = Live::default();
        let table = bench.open(&spec).run(&mut whole).unwrap_or_else(|f| panic!("{f}"));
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
        assert_eq!((sink.rows, sink.records, sink.columns), (whole.rows, whole.records, whole.columns));
    }
}
