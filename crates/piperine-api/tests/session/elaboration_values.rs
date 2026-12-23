//! Elaboration values run through `Session` (ELAB-06): a reference to a carrier that goes through the arms of a `match`, a function
//! with an early return or a `let`, and a call given as the argument of the same function; a `let` of an array of carriers; a
//! node a function gives; ranges and iterators as values. The values are computed by hand in each test.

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

    /// Asserts the operating point of `design`: each potential of `expected`, by its name in the table.
    fn assert_operating_point(design: &str, expected: &[(&str, f64)]) {
        let (_directory, project) = ValueDesign::project(design);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: expected.iter().map(|(name, _)| name.trim_start_matches("Top.").to_string()).collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|failure| panic!("{failure}"));
        for (name, wanted) in expected {
            let row = table.rows.iter().find(|row| row[0] == TableCell::Text((*name).into())).unwrap_or_else(|| panic!("no row {name} in {table:?}"));
            let TableCell::Real(found) = &row[1] else { panic!("a real cell, found {:?}", row[1]) };
            ToleranceContract::DC_VOLTAGE.assert(&Point::new("elaboration values", name, Coordinate::OperatingPoint), *wanted, *found);
        }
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
    ValueDesign::assert_operating_point(design, &[("Top.o", 3.0), ("Top.p", 5.0)]);
}

#[test]
fn ranges_and_iterators_are_values_of_their_types() {
    // T882 (C123): `n` is 4. A call's range 1..4 sums to 6 and the closed 0..=4 to 10. `odd(7)` is 1, 3, 5: numbered after its
    // filter, 0 * 1 + 1 * 3 + 2 * 5 = 13, and 3 elements. The choice takes the reversed array 9, 8, 7: 0 * 9 + 1 * 8 + 2 * 7 = 22. The
    // fields: 4 * (1 + 2 + 3) = 24, and 100 for a range 2..5 that holds 4 and not 5. The zip pairs what passed, 1 * 10 + 3 * 20 = 70.
    let design = "fn span(n: u32) -> Range<u32> { 1u32..n }\n\
                  fn closed(n: u32) -> Range<u32> { if n > 2 { 0u32..=n } else { 5u32..5u32 } }\n\
                  fn odd(n: u32) -> Iterator<u32> { (0u32..n).filter(|x| x % 2 == 1) }\n\
                  fn total(i: Iterator<u32>) -> u32 { i.sum() }\n\
                  struct Plan { span: Range<u32>, steps: Iterator<u32> }\n\
                  module Top() { signal n: Bit<u32> = 4; signal o: [Bit<u32>; 6] = [0; 6]; }\n\
                  digital for Top {\n\
                  on at(1u) { let r = span(n); o[0] <- r.sum(); let t = 0u32; for x in closed(n) { t += x; } o[1] <- t;\n\
                  let odds = odd(n + 3); o[2] <- odds.enumerate().fold(0u32, |a, (k, x)| a + (k as u32) * x) + 100 * (odds.count() as u32);\n\
                  let chosen = if n > 5 { (0u32..2).map(|x| x) } else { [7u32, 8, 9].iter().rev() }; o[3] <- chosen.enumerate().fold(0u32, |a, (k, x)| a + (k as u32) * x);\n\
                  let plan = Plan { span: 2u32..5, steps: [1u32, 2, 3].iter().map(|x| x * n) }; o[4] <- total(plan.steps) + if plan.span.contains(4) && !plan.span.contains(5) { 100 } else { 0 };\n\
                  o[5] <- odd(7).zip([10u32, 20]).fold(0u32, |a, (x, y)| a + x * y); }\n\
                  on at(1500n) { emit(\"r\", span: o[0] as f64, closed: o[1] as f64, odd: o[2] as f64, chosen: o[3] as f64, plan: o[4] as f64, zip: o[5] as f64); }\n}\n";
    let wanted = [("span", 6.0), ("closed", 10.0), ("odd", 313.0), ("chosen", 22.0), ("plan", 124.0), ("zip", 70.0)];
    assert_eq!(ValueDesign::emitted(design), wanted.map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_range_assigned_or_reading_an_assigned_local_holds_its_own_value() {
    // T882 (C123): `w` assigned 1..4 sums to 6. `scaled` captures `k` 2 before it is 100: 0 + 2 + 4 = 6, and 100 more. The `match` on
    // `n` 4 gives 0..3, whose sum is 3. `closed(4)` is not empty and `closed(1)`, 5..5, is: 10
    let design = "fn closed(n: u32) -> Range<u32> { if n > 2 { 0u32..=n } else { 5u32..5u32 } }\n\
                  module Top() { signal n: Bit<u32> = 4; signal o: [Bit<u32>; 4] = [0; 4]; }\n\
                  digital for Top {\n\
                  on at(1u) { let w = 0u32..2; w = 1u32..n; o[0] <- w.sum(); let k = 2u32; let scaled = (0u32..3).map(|x| x * k); k = 100; o[1] <- scaled.sum() + k;\n\
                  let m = match n { 4 => 0u32..3, _ => 0u32..9 }; o[2] <- m.sum(); o[3] <- (closed(n).is_empty() as u32) + 10 * (closed(1).is_empty() as u32); }\n\
                  on at(1500n) { emit(\"r\", assigned: o[0] as f64, captured: o[1] as f64, matched: o[2] as f64, empty: o[3] as f64); }\n}\n";
    let wanted = [("assigned", 6.0), ("captured", 106.0), ("matched", 3.0), ("empty", 10.0)];
    assert_eq!(ValueDesign::emitted(design), wanted.map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_filtered_sequence_is_numbered_by_one_walk() {
    // T884 (H.7 rule 4). `n` is 4. `other`: 1, 2, 3 with the 1, 3, 5 that pass, 1 + 6 + 15 = 22. `both`: 0, 2, 4 with 1, 3, 5, 0 + 6 + 20 =
    // 26, where the second ends. `first`: 1, 3, 5 with 10, 20, 30, numbered 0, 1, 2: 1 * 3 * 20 + 2 * 5 * 30 = 360. `known`: 6 and 8 of the
    // array, gathered in one: 0 * 6 + 1 * 8 = 8. `blocks`: the 150 even numbers below 300, more than two arrays of 64: the sum of
    // 2 * k * k for k below 150, 2 * (149 * 150 * 299 / 6) = 2227550. `zipped`: 1, 3, 5 with 0, 2, 4 given by position, 0 + 6 + 20 = 26
    let design = "fn numbered(a: u32) -> Iterator<(usize, u32)> { [a + 1, 6, 7, 8].iter().filter(|x| x % 2 == 0).enumerate() }\n\
                  fn evens(n: u32) -> Iterator<(usize, u32)> { (0u32..n).filter(|x| x % 2 == 0).enumerate() }\n\
                  fn pairs(n: u32) -> Iterator<(u32, u32)> { (0u32..n).filter(|x| x % 2 == 1).zip((0u32..n).filter(|x| x % 2 == 0)) }\n\
                  module Top() { signal n: Bit<u32> = 4; signal o: [Bit<u32>; 6] = [0; 6]; }\n\
                  digital for Top {\n\
                  on at(1u) { let t = 0u32; for (x, y) in (1u32..n).zip((0u32..9).filter(|y| y % 2 == 1)) { t += x * y; } o[0] <- t;\n\
                  o[1] <- (0u32..10).filter(|x| x % 2 == 0).zip((0u32..6).filter(|y| y % 2 == 1)).fold(0u32, |a, (x, y)| a + x * y);\n\
                  o[2] <- (0u32..6).filter(|x| x % 2 == 1).zip([10u32, 20, 30, 40]).enumerate().fold(0u32, |a, (k, (x, y))| a + (k as u32) * x * y);\n\
                  o[3] <- numbered(n).fold(0u32, |a, (k, x)| a + (k as u32) * x); o[4] <- evens(75 * n).fold(0u32, |a, (k, x)| a + (k as u32) * x);\n\
                  o[5] <- pairs(n + 2).fold(0u32, |a, (x, y)| a + x * y); }\n\
                  on at(1500n) { emit(\"r\", other: o[0] as f64, both: o[1] as f64, first: o[2] as f64, known: o[3] as f64, blocks: o[4] as f64, zipped: o[5] as f64); }\n}\n";
    let wanted = [("other", 22.0), ("both", 26.0), ("first", 360.0), ("known", 8.0), ("blocks", 2227550.0), ("zipped", 26.0)];
    assert_eq!(ValueDesign::emitted(design), wanted.map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_const_iterator_is_read_in_the_run() {
    // T885 (H.7 rule 1): `ODD` is 1, 3, 5, 7 and `n` is 4. Mapped: 4 * 16 = 64. Numbered: 0 + 3 + 10 + 21 = 34. The `for` adds 1 + 3 + 5 +
    // 7 = 16, and 4 more. Passed to a function and zipped with 10, 20: 1 * 10 + 3 * 20 = 70. `NONE` has no element: n = 4 stays
    let design = "const ODD: Iterator<u32> = (0u32..8).filter(|x| x % 2 == 1);\nconst NONE: Iterator<u32> = (0u32..8).filter(|x| x > 9);\n\
                  fn zipped(i: Iterator<u32>) -> u32 { i.zip([10u32, 20]).fold(0u32, |a, (x, y)| a + x * y) }\n\
                  module Top() { signal n: Bit<u32> = 4; signal o: [Bit<u32>; 5] = [0; 5]; }\n\
                  digital for Top {\n\
                  on at(1u) { o[0] <- ODD.map(|x| x * n).sum(); o[1] <- ODD.enumerate().fold(n - 4, |a, (k, x)| a + (k as u32) * x);\n\
                  let t = n; for x in ODD { t += x; } o[2] <- t; o[3] <- zipped(if n > 3 { ODD } else { NONE }); o[4] <- NONE.fold(n, |a, x| a + x); }\n\
                  on at(1500n) { emit(\"r\", mapped: o[0] as f64, numbered: o[1] as f64, looped: o[2] as f64, zipped: o[3] as f64, none: o[4] as f64); }\n}\n";
    let wanted = [("mapped", 64.0), ("numbered", 34.0), ("looped", 20.0), ("zipped", 70.0), ("none", 4.0)];
    assert_eq!(ValueDesign::emitted(design), wanted.map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_bundle_the_run_chooses_is_read_field_by_field() {
    // T883 (C123): `a.data` is 11, `b.data` 21, both valid, and `n` is 4. `c` is `a` (11); `d` is `b`: 21 + 11 = 32; `first(n > 3, ..)`
    // is `a`, whose method gives 11; `e` is `d`: 21 + 1 = 22; `first(n > 5, c, e)` is `e`: 21 * 2 = 42
    let design = "struct Word { out valid: Bit, out data: Bit<u8> }\nimpl Word { fn taken(self) -> u8 { if self.valid { self.data } else { 0 } } }\n\
                  fn first(s: bool, a: Word, b: Word) -> Word { if s { return a; } b }\n\
                  module Top() { signal a: Word; signal b: Word; signal n: Bit<u8> = 4; signal o: [Bit<u8>; 5] = [0; 5]; a.valid = true; a.data = 11; b.valid = true; b.data = 21; }\n\
                  digital for Top {\n\
                  on at(1u) { let c = a; let d = if n > 5 { a } else { b }; o[0] <- c.data; o[1] <- d.data + c.data; o[2] <- first(n > 3, a, b).taken();\n\
                  let e = if n > 3 { d } else { c }; o[3] <- e.taken() + 1; let f = first(n > 5, c, e); o[4] <- f.data * 2; }\n\
                  on at(1500n) { emit(\"r\", bound: o[0] as f64, chosen: o[1] as f64, returned: o[2] as f64, again: o[3] as f64, passed: o[4] as f64); }\n}\n";
    let wanted = [("bound", 11.0), ("chosen", 32.0), ("returned", 11.0), ("again", 22.0), ("passed", 42.0)];
    assert_eq!(ValueDesign::emitted(design), wanted.map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_probe_through_a_bundle_the_run_chooses_reads_the_nodes_chosen() {
    // T883 (C123): `a` stands at 3 V over 1 V and `b` at 5 V over 1 V. `d` is `a` at elaboration (`o` 3 - 1 = 2); `v(a.p) > 4.0` is false
    // in the run, so `r` is `b`: `p` is 5 - 1 + 5 = 9, and `q` the 4 V of the pair the function gives
    let design = "struct Pair { p: Electrical, n: Electrical }\nfn volts(b: Pair) -> f64 { v(b.p, b.n) }\n\
                  fn first(s: bool, a: Pair, b: Pair) -> Pair { if s { return a; } b }\n\
                  module Top() { signal a: Pair; signal b: Pair; signal o: Electrical; signal p: Electrical; signal q: Electrical; k: f64 = 1.0; }\n\
                  analog for Top { v(a.p) +> 3.0; v(a.n) +> 1.0; v(b.p) +> 5.0; v(b.n) +> 1.0; let d = if k > 0.5 { a } else { b }; let r = if v(a.p) > 4.0 { a } else { b };\n\
                  v(o) +> volts(d); v(p) +> v(r.p, r.n) + v(r.p); v(q) +> volts(first(v(a.p) > 4.0, a, b)); }\n";
    ValueDesign::assert_operating_point(design, &[("Top.o", 2.0), ("Top.p", 9.0), ("Top.q", 4.0)]);
}
