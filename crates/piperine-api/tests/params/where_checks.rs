//! A `set` a `where` refuses (docs/spec part VIII §23.1 rule 6): the param's own, the `where` of a composite param set by
//! a leaf and the `where` of the module that reads it are each `E0802`, and a refused write changes nothing.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Failure, ParamValue, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A module whose `where` orders two params, a scalar with a `where` and a composite with one, each read by a reaction
/// that emits what it holds.
const DESIGN: &str = "#[derive(Repr, PartialEq)]\nstruct Gains { a: u8, b: f64 }\n\
module Top(in clk: Bit) where low < high {\n    low: f64 = 1.0;\n    high: f64 = 2.0;\n    r: f64 = 1.0 where r > 0.0;\n    g: Gains = Gains { a: 3, b: 0.5 } where g.a < 10;\n}\n\
digital for Top {\n    on clk.rise() { emit(\"seen\", low: low, high: high, r: r, a: g.a); }\n}\n";

/// Modules with no port and no behaviour, so nothing but their `where` gives them a device: a param derived from the one
/// set, a param forwarded to a child, and one nothing reads.
const UNREAD: &str = "module Held() { r: f64 = 2.0 where r > 0.0; }\n\
module Middle() { g: f64 = 1.0 where g < 5.0; let held = Held() { r: g }; }\n\
module Lone() { k: f64 = 1.0 where k > 0.0; }\n\
module Top(in clk: Bit) { x: f64 = 1.0; let derived = Held() { r: x - 0.5 }; let middle = Middle(); let lone = Lone(); }\n\
digital for Top {\n    on clk.rise() { emit(\"seen\", x: x); }\n}\n";

/// One param of the top moves two params of a child that one `where` orders, and a third param another `where` caps.
const MOVED: &str = "module Band(in clk: Bit) { lo: f64 = 1.0; hi: f64 = 2.0 where lo < hi; }\n\
digital for Band { on clk.rise() { emit(\"band\", lo: lo, hi: hi); } }\n\
module Cap(in clk: Bit) { v: f64 = 1.0 where v < 8.0; }\n\
digital for Cap { on clk.rise() { emit(\"cap\", v: v); } }\n\
module Top(in clk: Bit) { x: f64 = 1.0; let band = Band(clk) { lo: x, hi: x + 1.0 }; let cap = Cap(clk) { v: x }; }\n\
digital for Top {\n    on clk.rise() { emit(\"seen\", x: x); }\n}\n";

/// The session of a design over a transient that sees one rising edge of `clk` at 100 ns.
struct WhereHost {
    session: Session,
}

impl WhereHost {
    /// The session of `design`, its `clk` driven low and then high at 100 ns.
    fn open(design: &str) -> WhereHost {
        WhereHost::given(design, &[]).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The session of `design` run with `params`, or why it does not open.
    fn given(design: &str, params: &[(&str, f64)]) -> Result<WhereHost, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, design).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let params = params.iter().map(|(path, value)| (path.to_string(), *value)).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-7), max_step: Some(1e-8), params, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.drive("clk", ParamValue::Bool(false), 0.0).expect("drive clk low");
        session.drive("clk", ParamValue::Bool(true), 1e-7).expect("drive clk high");
        Ok(WhereHost { session })
    }

    /// The `set` of `path` to `value` is `E0802`.
    fn refused(&mut self, path: &str, value: f64) {
        match self.session.set_at(path, value, 0.0) {
            Err(Failure::Host { code: "E0802", .. }) => {}
            other => panic!("`{path}` = {value} is refused with E0802: {other:?}"),
        }
    }

    /// The fields of the first record of each of `streams` in one run.
    fn records_of(&mut self, streams: &[&str]) -> Vec<Vec<(String, ApiRecordField)>> {
        let kept = Rc::new(RefCell::new(Kept::default()));
        self.session.run(kept.clone()).unwrap_or_else(|f| panic!("{f}"));
        let records = kept.borrow().0.clone();
        let first = |stream: &&str| records.iter().find(|record| record.stream == *stream).map(|record| record.fields.clone()).unwrap_or_else(|| panic!("no `{stream}` record: {records:?}"));
        streams.iter().map(first).collect()
    }

    /// The fields of the `seen` record of the run.
    fn seen(&mut self) -> Vec<(String, ApiRecordField)> {
        self.records_of(&["seen"]).remove(0)
    }
}

#[test]
fn chk01_ac4_host_set_gives_param_value_fails_where() {
    let mut host = WhereHost::open(DESIGN);
    // the param's own `where`, a composite's by one leaf, and the module's, from either side
    host.refused("Top.r", -1.0);
    host.refused("Top.g.a", 12.0);
    host.refused("Top.low", 5.0);
    host.refused("Top.high", 0.5);
    // a write the module's `where` holds for is made, and the next is judged against it
    host.session.set_at("Top.high", 10.0, 0.0).expect("high above low");
    host.session.set_at("Top.low", 5.0, 0.0).expect("low below the new high");
    host.refused("Top.high", 4.0);
    assert_eq!(
        host.seen(),
        [
            ("low".to_string(), ApiRecordField::Real(5.0)),
            ("high".to_string(), ApiRecordField::Real(10.0)),
            ("r".to_string(), ApiRecordField::Real(1.0)),
            ("a".to_string(), ApiRecordField::Integer(3)),
        ]
    );
}

#[test]
fn chk01_ac4_host_set_reaches_where_of_param_no_device_reads() {
    let mut host = WhereHost::open(UNREAD);
    // a param derived from the one set
    host.refused("Top.x", 0.25);
    // a param forwarded to a child: the child's `where`, then the parent's own
    host.refused("Top.middle.g", -1.0);
    host.refused("Top.middle.g", 9.0);
    // a param nothing reads
    host.refused("Top.lone.k", -1.0);
    // each accepts a value its `where`s hold for
    host.session.set_at("Top.middle.g", 4.0, 0.0).expect("g below 5, the child's r above 0");
    host.session.set_at("Top.lone.k", 2.0, 0.0).expect("k above 0");
    host.session.set_at("Top.x", 3.0, 0.0).expect("the derived r is above 0");
    host.refused("Top.x", 0.5);
    assert_eq!(host.seen(), [("x".to_string(), ApiRecordField::Real(3.0))]);
}

/// The real fields `values` of a record.
struct Reals;

impl Reals {
    /// The fields a record of `values` holds.
    fn of(values: &[(&str, f64)]) -> Vec<(String, ApiRecordField)> {
        values.iter().map(|(name, value)| (name.to_string(), ApiRecordField::Real(*value))).collect()
    }
}

#[test]
fn two_params_given_together_are_judged_on_their_final_values() {
    // §23.1 rule 6: `low < high` holds for the pair, in either order, though `low = 5` alone is false against `high = 2`
    for params in [[("Top.low", 5.0), ("Top.high", 10.0)], [("Top.high", 10.0), ("Top.low", 5.0)]] {
        let mut host = WhereHost::given(DESIGN, &params).unwrap_or_else(|f| panic!("{params:?}: {f}"));
        let seen = host.seen();
        assert_eq!(seen[..2], Reals::of(&[("low", 5.0), ("high", 10.0)]), "{params:?}");
    }
}

#[test]
fn params_false_together_are_refused_naming_the_where_and_each_entry() {
    match WhereHost::given(DESIGN, &[("Top.low", 5.0), ("Top.high", 3.0)]) {
        Err(Failure::Host { code: "E0802", message }) => {
            assert!(message.contains("module Top") && message.contains("`Top.low` = 5") && message.contains("`Top.high` = 3"), "{message}");
        }
        other => panic!("E0802, found {:?}", other.map(|_| "a session")),
    }
    // two `set`s are two writes: `high = 3` holds, and `low = 5` is then false by itself
    let mut host = WhereHost::open(DESIGN);
    host.session.set_at("Top.high", 3.0, 0.0).expect("high above low");
    match host.session.set_at("Top.low", 5.0, 0.0) {
        Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("`Top.low` refuses the value 5") && !message.contains("`Top.high`"), "{message}"),
        other => panic!("E0802, found {other:?}"),
    }
}

#[test]
fn one_set_that_moves_two_derived_params_is_judged_on_both_new_values() {
    // `x = 5` gives `lo = 5`, false against the old `hi = 2`, and `hi = 6`: the final values hold
    let mut host = WhereHost::open(MOVED);
    host.session.set_at("Top.x", 5.0, 0.0).expect("lo = 5 below hi = 6, v = 5 below 8");
    assert_eq!(
        host.records_of(&["seen", "band", "cap"]),
        [Reals::of(&[("x", 5.0)]), Reals::of(&[("lo", 5.0), ("hi", 6.0)]), Reals::of(&[("v", 5.0)])]
    );
}

#[test]
fn a_refused_write_undoes_every_param_it_moves() {
    // `x = 10` moves `lo`, `hi` and `v`; `v < 8` is false, so not even `x` changes
    let mut host = WhereHost::open(MOVED);
    match host.session.set_at("Top.x", 10.0, 0.0) {
        Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("`Top.x`") && message.contains("Top.cap.v"), "{message}"),
        other => panic!("E0802, found {other:?}"),
    }
    assert_eq!(
        host.records_of(&["seen", "band", "cap"]),
        [Reals::of(&[("x", 1.0)]), Reals::of(&[("lo", 1.0), ("hi", 2.0)]), Reals::of(&[("v", 1.0)])]
    );
}

/// A signal whose `where` reads a param of the top: its initial value holds over the default, 200.
const STARTED: &str = "module Top(in clk: Bit) { max: u8 = 200; signal code: Bit<u8> = 100 where code <= max; }\n\
digital for Top {\n    on clk.rise() { emit(\"seen\", code: code); }\n}\n";

#[test]
fn chk01_ac3_host_value_that_an_initial_value_fails_ends_the_run() {
    // §5.1.11, §23.1 rule 6: the initial value is the first commit of an analysis, judged over the value the host gave
    let failure = |mut host: WhereHost| match host.session.run(Rc::new(RefCell::new(Kept::default()))) {
        Ok(_) => panic!("the initial value 100 is above 50"),
        Err(failure) => failure.to_string(),
    };
    let set_after = {
        let mut host = WhereHost::open(STARTED);
        host.session.set_at("Top.max", 50.0, 0.0).expect("no `where` of a param reads `max`");
        host
    };
    for text in [failure(WhereHost::given(STARTED, &[("Top.max", 50.0)]).unwrap_or_else(|f| panic!("{f}"))), failure(set_after)] {
        for part in ["E0231", "code` is false at the initial value", "for the value 100"] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }
    // a value it holds for runs
    let mut host = WhereHost::given(STARTED, &[("Top.max", 100.0)]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(host.seen(), [("code".to_string(), ApiRecordField::Integer(100))]);
}
