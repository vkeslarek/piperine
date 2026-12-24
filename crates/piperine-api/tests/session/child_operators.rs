//! What a parent reads through a `let` of a placed child that places an operator, a module with a result, inside a larger expression
//! (part III §8.2.8): the operator is the child's own, whatever it holds, a committed signal, an explicit node or a left-out operand,
//! read at one level and at two. Beside it, a time a `let` works out by assignments, given to `at` or to a definition by the reader. Every value and
//! every instant is worked out from the source.
#![cfg(unix)]

use piperine_api::{Project, Record, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// `x` is the ramp 0.1 V/ns: 0.8 V at 8 ns, where the values are read, and past the 0.5 V of `later` at 5 ns.
const SOURCE: &str = "\
module Ramp(p: Electrical, n: Electrical) { }
analog for Ramp { v(p, n) +> now() / 1e-8; }
module after_it(b: u8) -> f64 { signal m: Bit<u8> = 0; (m + b) as f64 }
digital for after_it { on at(3n) { m <- 7; } }
module scaled(a: Electrical) -> f64 { signal m: Tracked; potential(m) + 1.0 }
analog for scaled { potential(m) +> 3.0 * v(a); }
module optional(b: u8, k: Option<u8>) -> f64 { signal m: Bit<u8> = 1; k.unwrap_or(9) as f64 + b as f64 + m as f64 }
module Child(x: Electrical) {
    delay: f64 = 2n;
    signal b: Bit<u8> = 3;
    signal later: Tracked;
    pub let alone = after_it(b);
    pub let within = 1.0 + after_it(b);
    pub let both = after_it(b) * 100.0 + after_it(0);
    pub let node_alone = scaled(x);
    pub let node_within = 0.5 + scaled(x);
    pub let left_alone = optional(b);
    pub let left_within = 0.5 + optional(b);
    pub let given = 0.5 + optional(b, 5);
    pub let passed = above(later);
    pub let worked = { let d = delay; d = 3.0 * d; d };
}
analog for Child {
    potential(later) +> v(x) - 0.5;
    let due = delay;
    if delay > 1n { due = 2.0 * delay; }
    let time = due;
    due = 9.0 * delay;
}
module Mid(x: Electrical) { pub let c0 = Child(x) { delay: 3n }; }
module Top() {
    delay: f64 = 5n;
    signal x: Electrical;
    let ramp = Ramp(x, gnd);
    let child = Child(x);
    let mid = Mid(x);
    for i in 0..2 { let row = Child(x) { delay: 1n }; }
    let own = { let d = delay; d = 2.0 * d; d };
    signal driven: Bit<f64>;
    driven = child.analog.time * 1e9;
}
digital for Top {
    on at(8n) {
        emit(\"near\", alone: child.alone, within: child.within, both: child.both, node_alone: child.node_alone, node_within: child.node_within,
            left_alone: child.left_alone, left_within: child.left_within, given: child.given);
        emit(\"far\", alone: mid.c0.alone, within: mid.c0.within, both: mid.c0.both, node_alone: mid.c0.node_alone, node_within: mid.c0.node_within,
            left_alone: mid.c0.left_alone, left_within: mid.c0.left_within, given: mid.c0.given);
    }
    on child.passed { emit(\"passed\", t: now()); }
    on mid.c0.passed { emit(\"far_passed\", t: now()); }
    on row[1].passed { emit(\"row_passed\", t: now()); }
    on at(child.worked) { emit(\"worked\", t: now()); }
    on at(mid.c0.worked) { emit(\"far_worked\", t: now()); }
    on at(child.analog.time) { emit(\"time\", t: now()); }
    on at(mid.c0.analog.time) { emit(\"far_time\", t: now()); }
    on at(8n) { emit(\"level\", value: driven); }
    on at(own) { emit(\"own\", t: now()); }
}
";

/// The records of a transient of 20 ns over [`SOURCE`].
struct ReadChildren {
    /// What the run emitted.
    kept: Kept,
}

impl ReadChildren {
    /// Runs the design.
    fn run() -> ReadChildren {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("operators.msl");
        std::fs::write(&file, SOURCE).expect("write the design");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(20e-9), print: vec!["x".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        ReadChildren { kept }
    }

    /// The records of `stream`, in order.
    fn of_stream(&self, stream: &str) -> Vec<&Record> {
        self.kept.0.iter().filter(|record| record.stream == stream).collect()
    }

    /// The real field `field` of `record`.
    fn real(record: &Record, field: &str) -> f64 {
        match record.fields.iter().find(|(name, _)| name == field) {
            Some((_, RecordField::Real(value))) => *value,
            other => panic!("a real `{field}`, found {other:?}"),
        }
    }

    /// Asserts that `stream` is written once, with each field of `wanted` at its value.
    fn assert_reads(&self, stream: &str, wanted: &[(&str, f64)]) {
        let records = self.of_stream(stream);
        assert_eq!(records.len(), 1, "one record of `{stream}`");
        for (field, value) in wanted {
            let found = Self::real(records[0], field);
            assert!((found - value).abs() < 1e-6, "`{field}` of `{stream}` is {found}, wanted {value}");
        }
    }

    /// Asserts that the run writes `stream` at `wanted` seconds and at no other instant.
    fn assert_fires(&self, stream: &str, wanted: f64) {
        let found: Vec<f64> = self.of_stream(stream).into_iter().map(|record| Self::real(record, "t")).collect();
        assert!(found.len() == 1 && (found[0] - wanted).abs() < 1e-12, "`{stream}` at {found:?}, wanted {wanted}");
    }
}

#[test]
fn a_parent_reads_the_operator_a_child_places_in_an_expression() {
    let run = ReadChildren::run();
    // `m` is 7 since 3 ns and `b` is 3; `scaled` is 3 · 0.8 + 1; an operand left out is 9, and `m` of `optional` is 1
    let wanted = [
        ("alone", 10.0),
        ("within", 11.0),
        ("both", 1007.0),
        ("node_alone", 3.4),
        ("node_within", 3.9),
        ("left_alone", 13.0),
        ("left_within", 13.5),
        ("given", 9.5),
    ];
    run.assert_reads("near", &wanted);
    run.assert_reads("far", &wanted);
}

#[test]
fn a_parent_watches_the_event_an_operator_of_a_child_gives() {
    let run = ReadChildren::run();
    for stream in ["passed", "far_passed", "row_passed"] {
        run.assert_fires(stream, 5e-9);
    }
}

#[test]
fn a_time_worked_out_by_assignments_is_waited_for_wherever_it_is_named() {
    let run = ReadChildren::run();
    run.assert_fires("worked", 6e-9);
    run.assert_fires("far_worked", 9e-9);
    run.assert_fires("time", 4e-9);
    run.assert_fires("far_time", 6e-9);
    run.assert_fires("own", 10e-9);
    run.assert_reads("level", &[("value", 4.0)]);
}
