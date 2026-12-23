//! Elaboration values run through `Session` (ELAB-06): a reference to a carrier that goes through the arms of a `match`, a function
//! with an early return or a `let`, and a call given as the argument of the same function; a `let` of an array of carriers; a
//! node a function gives. The values are computed by hand in each test.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// A design run through the host, written to a file of its own.
struct ValueDesign;

impl ValueDesign {
    /// `design` written in a new directory and opened as a project: the directory is kept while the project is.
    fn project(design: &str) -> (tempfile::TempDir, ApiProject) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("values.msl");
        std::fs::write(&file, design).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        (directory, project)
    }

    /// The fields, all real, of the one record a 2 us transient of `design` emits.
    fn emitted(design: &str) -> Vec<(String, f64)> {
        let (_directory, project) = Self::project(design);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
        let kept = Rc::new(RefCell::new(Kept(Vec::new())));
        session.run(kept.clone()).unwrap_or_else(|failure| panic!("{failure}"));
        let records = kept.borrow().0.clone();
        let [record] = records.as_slice() else { panic!("one record, found {records:?}") };
        let real = |name: &str, field: &ApiRecordField| match field {
            ApiRecordField::Real(value) => *value,
            other => panic!("a real `{name}`, found {other:?}"),
        };
        record.fields.iter().map(|(name, field)| (name.clone(), real(name, field))).collect()
    }
}

#[test]
fn a_reference_goes_through_a_match_a_call_and_an_early_return() {
    // T881 (C123): with `n` 3 `early(n, a, b)` returns `a` from its `if`, the guard `k > 2` of the `match` names `b`, and the outer
    // `early(1, ..)` gives its second argument, `b`, read as 20 before the commits of the same instant. The commits write `a` 11
    // and `b` 21.
    let design = "fn early(n: u8, x: Bit<u8>, y: Bit<u8>) -> Bit<u8> { if n > 2 { return x; } let z: Bit<u8> = y; z }\n\
                  fn matched(n: u8, x: Bit<u8>, y: Bit<u8>) -> Bit<u8> { match n { 0 => x, k if k > 2 => y, _ => x } }\n\
                  module Top() { signal n: Bit<u8> = 3; signal a: Bit<u8> = 10; signal b: Bit<u8> = 20; signal s: Bit<u8> = 0; }\n\
                  digital for Top {\n\
                  on at(1u) { let p: Bit<u8> = early(n, a, b); let q: Bit<u8> = match n { 0 => a, k if k > 2 => b, _ => a }; let r: Bit<u8> = early(1, early(n, a, b), matched(n, a, b)); p <- 11; q <- 21; s <- r; }\n\
                  on at(1500n) { emit(\"r\", a: a as f64, b: b as f64, s: s as f64); }\n}\n";
    assert_eq!(ValueDesign::emitted(design), [("a", 11.0), ("b", 21.0), ("s", 20.0)].map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_let_of_an_array_of_carriers_is_the_array_it_names() {
    // T881 (C123): `t` is `m`, so `t[1] <- 7` and `t[n - 1] <- 9` (`n` 3) write `m[1]` and `m[2]`: 1 + 10 * 7 + 100 * 9 = 971; `t`
    // read before the commits is 1 + 2 + 3 = 6 through its elements, `w`, its second row, commits `g[1][0]` = 5, and the choice a
    // const makes names `m`, whose `[0]` stays 1
    let design = "const FIRST: bool = true;\n\
                  module Top() { signal n: Bit<u8> = 3; signal m: [Bit<u8>; 3] = [1, 2, 3]; signal o: [Bit<u8>; 3] = [4, 5, 6]; signal g: [[Bit<u8>; 2]; 2] = [[0, 0], [0, 0]]; signal s: Bit<u8> = 0; signal c: Bit<u8> = 0; }\n\
                  digital for Top {\n\
                  on at(1u) { let t: [Bit<u8>; 3] = m; let u: [Bit<u8>; 3] = t; let w: [Bit<u8>; 2] = g[1]; let f: [Bit<u8>; 3] = if FIRST { m } else { o }; s <- t[0] + u[1] + t[2]; c <- f[0]; t[1] <- 7; u[n - 1] <- 9; w[0] <- 5; }\n\
                  on at(1500n) { emit(\"r\", m: m[0] as f64 + 10.0 * (m[1] as f64) + 100.0 * (m[2] as f64), s: s as f64, w: g[1][0] as f64, c: c as f64); }\n}\n";
    assert_eq!(ValueDesign::emitted(design), [("m", 971.0), ("s", 6.0), ("w", 5.0), ("c", 1.0)].map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_probe_of_the_node_a_function_gives_reads_the_node_chosen() {
    // T881 (C123): `a` is 3 V and `b` 5 V. `pick(k > 0.5, a, b)` is `a` at elaboration (`o` 3); `v(a) > 4.0` is false in the run, so
    // the outer `pick` gives the inner one, which gives `b` (`p` 5)
    let design = "fn pick(s: bool, x: Electrical, y: Electrical) -> Electrical { if s { return x; } let z = y; z }\n\
                  module Top() { signal a: Electrical; signal b: Electrical; signal o: Electrical; signal p: Electrical; k: f64 = 1.0; }\n\
                  analog for Top { v(a) +> 3.0; v(b) +> 5.0; v(o) +> v(pick(k > 0.5, a, b)); v(p) +> v(pick(v(a) > 4.0, a, pick(v(a) > 4.0, a, b))); }\n";
    let (_directory, project) = ValueDesign::project(design);
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["o".into(), "p".into()], ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
    let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|failure| panic!("{failure}"));
    for (name, wanted) in [("Top.o", 3.0), ("Top.p", 5.0)] {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text(name.into())).unwrap_or_else(|| panic!("no row {name} in {table:?}"));
        let TableCell::Real(found) = &row[1] else { panic!("a real cell, found {:?}", row[1]) };
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("elaboration values", name, Coordinate::OperatingPoint), wanted, *found);
    }
}
