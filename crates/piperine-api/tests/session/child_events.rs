//! The event a `let` of a placed child names, watched and read by its parent (part III §8.2.8, part IV §11 rule 6 and §13 rules 3, 8 and
//! 22): one of its body and one of its `analog` block, of a child, of a child of a child and of an element of an array of children.
//! Every instant is worked out from the source.
#![cfg(unix)]

use piperine_api::{Project, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// Children watched by their parent, each head with a record of its instants. The ramp crosses the 0.5 V of `later` at 5 ns. The `analog`
/// timer waits for twice the delay of its child, which the block assigns before it and again after it.
const SOURCE: &str = "\
module Ramp(p: Electrical, n: Electrical) { }
analog for Ramp { v(p, n) +> now() / 1e-8; }
module both(d: f64) -> (Event, Event) { (at(d), at(2.0 * d)) }
module Child(x: Electrical) {
    delay: f64 = 2n;
    signal later: Tracked;
    pub let c = cross(later);
    pub let t = at(delay);
    pub let pair = (at(delay), at(3.0 * delay));
    pub let beat = every(delay, 10n);
    for i in 0..2 { pub let e = at(delay * (i as f64 + 1.0)); }
}
analog for Child {
    potential(later) +> v(x) - 0.5;
    let crossed = cross(later);
    let due = delay;
    if delay > 1n { due = 2.0 * delay; potential(later) +> 0.0; }
    let timer = at(due);
    due = 9.0 * delay;
}
module Mid(x: Electrical) { pub let c0 = Child(x) { delay: 3n }; }
module Top() {
    signal x: Electrical;
    signal open: Bit = false;
    let ramp = Ramp(x, gnd);
    let child = Child(x);
    let mid = Mid(x);
    for i in 0..2 { let row = Child(x) { delay: (i as f64 + 1.0) * 7n }; }
    for i in 0..2 { let own = at(11n * (i as f64 + 1.0)); }
    let named = child.analog.timer;
    let taken = both(3n);
    let (first, second) = taken;
}
digital for Top {
    on at(1n) { open <- true; }
    on child.analog.crossed { emit(\"block_cross\", t: now()); }
    on child.analog.timer { emit(\"block_timer\", t: now()); }
    on child.c { emit(\"body_cross\", t: now()); }
    on child.t { emit(\"body_timer\", t: now()); }
    on child.pair.1 { emit(\"part\", t: now()); }
    on child.beat { emit(\"beat\", t: now()); }
    on child.e[1] { emit(\"element\", t: now()); }
    on mid.c0.analog.crossed { emit(\"nested_block_cross\", t: now()); }
    on mid.c0.analog.timer { emit(\"nested_block_timer\", t: now()); }
    on mid.c0.c { emit(\"nested_body_cross\", t: now()); }
    on mid.c0.t { emit(\"nested_body_timer\", t: now()); }
    on mid.c0.beat { emit(\"nested_beat\", t: now()); }
    on row[1].analog.timer { emit(\"row_block_timer\", t: now()); }
    on row[1].t { emit(\"row_body_timer\", t: now()); }
    on child.analog.timer && open { emit(\"open\", t: now()); }
    on child.analog.timer && !open { emit(\"closed\", t: now()); }
    on named { emit(\"named\", t: now()); }
    on own[1] { emit(\"own_element\", t: now()); }
    on second { emit(\"taken\", t: now()); }
    on at(4n) || at(8n) { if child.analog.timer { emit(\"fired\", t: now()); } }
}
";

/// The records of a transient of 30 ns over [`SOURCE`].
struct WatchedChildren {
    /// What the run emitted.
    kept: Kept,
}

impl WatchedChildren {
    /// Runs the design.
    fn run() -> WatchedChildren {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("children.msl");
        std::fs::write(&file, SOURCE).expect("write the design");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(30e-9), print: vec!["open".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        WatchedChildren { kept }
    }

    /// Asserts that the run writes `stream` at `wanted` seconds and at no other instant.
    fn assert_fires(&self, stream: &str, wanted: &[f64]) {
        let of_stream = self.kept.0.iter().filter(|record| record.stream == stream);
        let found: Vec<f64> = of_stream
            .map(|record| match record.fields.iter().find(|(name, _)| name == "t") {
                Some((_, RecordField::Real(time))) => *time,
                other => panic!("a real `t`, found {other:?}"),
            })
            .collect();
        let same = found.len() == wanted.len() && found.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() < 1e-12);
        assert!(same, "`{stream}` at {found:?}, wanted {wanted:?}");
    }
}

#[test]
fn a_parent_watches_the_events_the_lets_of_a_child_name() {
    let run = WatchedChildren::run();
    run.assert_fires("block_cross", &[5e-9]);
    run.assert_fires("block_timer", &[4e-9]);
    run.assert_fires("body_cross", &[5e-9]);
    run.assert_fires("body_timer", &[2e-9]);
    run.assert_fires("part", &[6e-9]);
    // the counter `every` holds is the child's own
    run.assert_fires("beat", &[2e-9, 12e-9, 22e-9]);
}

#[test]
fn a_parent_watches_the_events_of_a_child_of_a_child_and_of_an_array_of_children() {
    let run = WatchedChildren::run();
    run.assert_fires("nested_block_cross", &[5e-9]);
    run.assert_fires("nested_block_timer", &[6e-9]);
    run.assert_fires("nested_body_cross", &[5e-9]);
    run.assert_fires("nested_body_timer", &[3e-9]);
    run.assert_fires("nested_beat", &[3e-9, 13e-9, 23e-9]);
    run.assert_fires("row_block_timer", &[28e-9]);
    run.assert_fires("row_body_timer", &[14e-9]);
}

#[test]
fn the_event_of_a_child_is_guarded_named_and_read_as_any_other() {
    let run = WatchedChildren::run();
    run.assert_fires("open", &[4e-9]);
    run.assert_fires("closed", &[]);
    run.assert_fires("named", &[4e-9]);
    // whether it fired, read at 4 ns and at 8 ns
    run.assert_fires("fired", &[4e-9]);
}

#[test]
fn a_body_let_names_an_event_made_in_generation_or_taken_out_of_a_result() {
    let run = WatchedChildren::run();
    run.assert_fires("element", &[4e-9]);
    run.assert_fires("own_element", &[22e-9]);
    run.assert_fires("taken", &[6e-9]);
}
