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

/// The session of a design over a transient that sees one rising edge of `clk` at 100 ns.
struct WhereHost {
    session: Session,
}

impl WhereHost {
    /// The session of `design`, its `clk` driven low and then high at 100 ns.
    fn open(design: &str) -> WhereHost {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, design).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-7), max_step: Some(1e-8), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.drive("clk", ParamValue::Bool(false), 0.0).expect("drive clk low");
        session.drive("clk", ParamValue::Bool(true), 1e-7).expect("drive clk high");
        WhereHost { session }
    }

    /// The `set` of `path` to `value` is `E0802`.
    fn refused(&mut self, path: &str, value: f64) {
        match self.session.set_at(path, value, 0.0) {
            Err(Failure::Host { code: "E0802", .. }) => {}
            other => panic!("`{path}` = {value} is refused with E0802: {other:?}"),
        }
    }

    /// The fields of the `seen` record of the run.
    fn seen(&mut self) -> Vec<(String, ApiRecordField)> {
        let kept = Rc::new(RefCell::new(Kept::default()));
        self.session.run(kept.clone()).unwrap_or_else(|f| panic!("{f}"));
        let records = kept.borrow().0.clone();
        let seen = records.iter().filter(|record| record.stream == "seen").map(|record| record.fields.clone()).next();
        seen.unwrap_or_else(|| panic!("one rising edge: {records:?}"))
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
