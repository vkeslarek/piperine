//! Small-signal analyses over an operating point that does not go quiet: `ac` fails with the code of the loop that never ends and the net that kept
//! changing, and gives no row.

use piperine_api::{Failure, Project, RequestOverrides, RunSink, TableCell};
use piperine_conformance::suite_designs::SuiteDesigns;
use piperine_parity::compile_cache::CompileCache;

/// A comparator that takes its own input away: each solve of the operating point changes the level the next one reads.
const ENDLESS_ROUNDS: &str = "\
module Source(p: Electrical) {}
analog for Source { v(p) +> 1.0 + ac_stim(1.0); }
module Chatter(a: Electrical, y: Electrical) { signal high: Bit = false; signal over: Tracked; signal under: Tracked; }
analog for Chatter {
    v(y) +> if high { 0.0 } else { v(a) };
    potential(over) +> v(y) - 0.5;
    potential(under) +> 0.5 - v(y);
}
digital for Chatter {
    on above(over) { high <- true; }
    on above(under) { high <- false; }
}
module Unsettled() {
    signal stimulus: Electrical;
    signal output: Electrical;
    let source = Source(stimulus);
    let chatter = Chatter(stimulus, output);
}
";

/// A carrier that inverts itself with no delay, choosing the load of a node: the loop of one instant has no end.
const ENDLESS_MICROSTEPS: &str = "\
module Source(p: Electrical) {}
analog for Source { v(p) +> 1.0 + ac_stim(1.0); }
module Ring(out ring: Bit = false) {}
digital for Ring { on ring.changed() { ring <- !ring; } }
module Load(p: Electrical, in closed: Bit) {}
analog for Load { i(p) +> if closed { v(p) / 1k } else { v(p) / 2k }; }
module Unsettled() {
    signal stimulus: Electrical;
    signal ring: Bit;
    let source = Source(stimulus);
    let oscillator = Ring(ring);
    let load = Load(stimulus, ring);
}
";

/// The rows a run handed its host.
#[derive(Default)]
struct CountedRows {
    /// How many.
    rows: usize,
}

impl RunSink for CountedRows {
    fn row(&mut self, _: &[TableCell]) {
        self.rows += 1;
    }
}

impl CountedRows {
    /// The failure of `ac` over `source` and the rows it gave before.
    fn of_failed_ac(source: &str) -> (Failure, usize) {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("unsettled.msl");
        std::fs::write(&file, source).expect("write the model");
        let overrides = RequestOverrides {
            analysis: Some("ac".into()),
            top: Some("Unsettled".into()),
            from: Some(1e3),
            to: Some(1e6),
            per_decade: Some(1),
            print: vec!["stimulus".into()],
            ..RequestOverrides::default()
        };
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = SuiteDesigns::shared().session(&project, &spec, CompileCache::shared()).unwrap_or_else(|failure| panic!("{failure}"));
        let mut counted = CountedRows::default();
        match session.run(&mut counted) {
            Ok(table) => panic!("`ac` gave {} rows over a point that never settles", table.rows.len()),
            Err(failure) => (failure, counted.rows),
        }
    }
}

#[test]
fn ac_after_an_operating_point_that_never_settles_gives_no_row() {
    for (source, code, net) in [(ENDLESS_ROUNDS, "E0506", "Unsettled.chatter.high"), (ENDLESS_MICROSTEPS, "E0501", "Unsettled.ring")] {
        let (failure, rows) = CountedRows::of_failed_ac(source);
        assert_eq!(failure.code().map(|given| given.as_str()), Some(code), "{failure}");
        assert!(failure.to_string().contains(net), "the net that kept changing is named: {failure}");
        assert_eq!(rows, 0, "{failure}");
    }
}
