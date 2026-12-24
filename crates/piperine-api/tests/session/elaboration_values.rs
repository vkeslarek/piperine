//! Elaboration values run through `Session`: a reference to a carrier that goes through the arms of a `match`, a function
//! with an early return or a `let`, and a call given as the argument of the same function; a `let` of an array of carriers; a
//! node a function gives; ranges and iterators as values; and the forms the front end's tests only elaborate, each run here to its
//! value: guards, definitions, limits, references, chosen closures, texts, nodes, events and templates, and chains of `let`s. The
//! values are computed by hand in each test.

use piperine_api::{Project, Record, RecordField, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// A design run through the host, written to a file of its own.
struct ValueDesign;

impl ValueDesign {
    /// `design` written in a new directory and opened as a project: the directory is kept while the project is.
    fn project(design: &str) -> (tempfile::TempDir, Project) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("values.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        (directory, project)
    }

    /// The records a 2 us transient of `design` emits, in order.
    fn records(design: &str) -> Vec<Record> {
        let (_directory, project) = Self::project(design);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
        let mut kept = Kept(Vec::new());
        session.run(&mut kept).unwrap_or_else(|failure| panic!("{failure}"));
        kept.0
    }

    /// The fields, all real, of the one record a 2 us transient of `design` emits.
    fn emitted(design: &str) -> Vec<(String, f64)> {
        let records = Self::records(design);
        let [record] = records.as_slice() else { panic!("one record, found {records:?}") };
        let real = |name: &str, field: &RecordField| match field {
            RecordField::Real(value) => *value,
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
        let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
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
fn an_iteration_over_a_range_without_a_bound_stops_the_run() {
    // H.6 rule 3: `Range<u32>` names a range with any bounds, and one without an end yields no count of its elements
    let design = "fn total(r: Range<u32>) -> u32 { let s = 0u32; for x in r { s += x; } s }\n\
                  module Top() { signal o: Bit<u32> = 0; }\n\
                  digital for Top { on at(1u) { o <- total(3u32..); } }\n";
    let (_directory, project) = ValueDesign::project(design);
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
    let run = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore));
    let failure = run.expect_err("the iteration has no end").to_string();
    assert!(failure.contains("without a lower or an upper bound"), "{failure}");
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
fn a_bundle_a_loop_gives_is_read_field_by_field() {
    // §7 rule 9, §1.8.10: `a.data` is 11, `b.data` 21 and `n` is 4. `c` leaves its loop as `b` (21); the one given to `data` as `a` (11);
    // `d` is `c` once `k` is 5: 21 + 5 = 26; the field is read of a loop itself: 11 + 1 = 12
    let design = "struct Word { out valid: Bit, out data: Bit<u8> }\nfn data(w: Word) -> u8 { w.data }\n\
                  module Top() { signal a: Word; signal b: Word; signal n: Bit<u8> = 4; signal o: [Bit<u8>; 4] = [0; 4]; a.valid = true; a.data = 11; b.valid = true; b.data = 21; }\n\
                  digital for Top {\n\
                  on at(1u) { let c = loop { if n > 5 { break a; } else { break b; } }; o[0] <- c.data; o[1] <- data(loop { if n > 3 { break a; } else { break b; } });\n\
                  let k = 0u8; let d: Word = loop { k += 1; if k > n { break c; } }; o[2] <- d.data + k; o[3] <- (loop { if n > 3 { break a; } else { break b; } }).data + 1; }\n\
                  on at(1500n) { emit(\"r\", bound: o[0] as f64, passed: o[1] as f64, again: o[2] as f64, read: o[3] as f64); }\n}\n";
    let wanted = [("bound", 21.0), ("passed", 11.0), ("again", 26.0), ("read", 12.0)];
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

#[test]
fn a_guard_that_is_a_match_admits_the_edge_its_arm_says() {
    // T270 (§13 rule 1, §1.8.3): the guard is the value of the arm `sel` takes, `false` for 0 and `true` otherwise, so the one
    // rising edge leaves `q` false with `sel` 0 and sets it with `sel` 1
    let design = r#"module Top() { signal clk: Bit = false; signal sel: Bit<u8> = SELECTED; signal q: Bit = false; }
digital for Top {
    on at(1u) { clk <- true; }
    on clk.rise() && match sel { 0u8 => false, _ => true } { q <- true; }
    on at(1500n) { emit("r", q: if q { 1.0 } else { 0.0 }); }
}
"#;
    for (selected, wanted) in [("0", 0.0), ("1", 1.0)] {
        assert_eq!(ValueDesign::emitted(&design.replace("SELECTED", selected)), [("q".to_string(), wanted)], "sel = {selected}");
    }
}

#[test]
fn every_value_form_gives_its_value_in_a_definition_and_in_a_guard() {
    // T269 (§1.7, §1.8): each form over `a`, with its value at 5 and at 0, drives `d`; the guard `form > 0` admits the one edge where
    // that value is not 0. The `while` adds `a` at `i` 1 and 3 (2 is skipped, 4 leaves), so 10 and 0; the `loop` leaves at `a + 1`;
    // `pick` returns 5 as it is and 0 + 1; the `for` adds 0 + 1 + 2 to `a`
    let design = r#"fn pick(x: u8) -> u8 { if x > 3u8 { return x; } x + 1u8 }
module Top() { signal clk: Bit = false; signal a: Bit<u8> = GIVEN; signal d: Bit<u8>; signal q: Bit = false; d = FORM; }
digital for Top {
    on at(1u) { clk <- true; }
    on clk.rise() && (FORM) > 0u8 { q <- true; }
    on at(1500n) { emit("r", d: d as f64, q: if q { 1.0 } else { 0.0 }); }
}
"#;
    for (form, at_five, at_zero) in [
        ("{ let x = a + 1u8; x }", 6.0, 1.0),
        ("{ let (x, y) = (a, 1u8); x + y }", 6.0, 1.0),
        ("if let Some(x) = if a > 3u8 { Some(a) } else { None } { x } else { 0u8 }", 5.0, 0.0),
        ("match a { 0u8 => 1u8, m if m > 4u8 => m, _ => 2u8 }", 5.0, 1.0),
        ("{ let i = 0u8; let s = 0u8; while i < 4u8 { i += 1u8; if i == 2u8 { continue; } if i == 4u8 { break; } s += a; } s }", 10.0, 0.0),
        ("{ let i = 0u8; loop { i += 1u8; if i > a { break i; } } }", 6.0, 1.0),
        ("pick(a)", 5.0, 1.0),
        ("{ let o: Option<u8> = Some(a); o.unwrap_or(0u8) }", 5.0, 0.0),
        ("{ let s = 0u8; for k in 0u8..3u8 { s += k; } s + a }", 8.0, 3.0),
    ] {
        for (given, wanted) in [("5", at_five), ("0", at_zero)] {
            let fired = if wanted > 0.0 { 1.0 } else { 0.0 };
            let found = ValueDesign::emitted(&design.replace("GIVEN", given).replace("FORM", form));
            assert_eq!(found, [("d".to_string(), wanted), ("q".to_string(), fired)], "a = {given}: {form}");
        }
    }
}

#[test]
fn a_reaction_reads_the_value_a_limit_holds_at_the_solution() {
    // T274 (§14.7.5): at the solution a `limit` is its input, so the reaction reads 1 V (above 0.5) and 0.25 V (below); the limiter
    // moves by 0.1 V an iterate, so the first value it lets through is on the other side of 0.5 for 1 V
    let design = r#"module Top() { signal clk: Bit = false; signal a: Electrical; signal o: Electrical; signal seen: Bit = false;
    let held = limit(a, |new, old| if new > old + 0.1 { old + 0.1 } else { new }, 0.0); }
analog for Top { v(a) +> DRIVEN; v(o) +> held; }
digital for Top {
    on at(1u) { clk <- true; }
    on clk.rise() { seen <- held > 0.5; }
    on at(1500n) { emit("r", seen: if seen { 1.0 } else { 0.0 }); }
}
"#;
    for (driven, wanted) in [("1.0", 1.0), ("0.25", 0.0)] {
        assert_eq!(ValueDesign::emitted(&design.replace("DRIVEN", driven)), [("seen".to_string(), wanted)], "v(a) = {driven}");
    }
}

#[test]
fn a_closure_over_carriers_runs_in_the_digital_block_that_calls_it() {
    // T478 (§1.4.7, §13 rule 1): `y` commits `a & en`, with `b` true from the start: true once `a` rises at 500 ns, and false once `b`
    // falls at 1 us
    let design = r#"module Gate<F: Fn(Bit, Bit) -> bool>(in a: Bit, in b: Bit, out y: Bit = false) { f: F; }
digital<F> for Gate<F> { on a.changed() || b.changed() { y <- f(a, b); } }
module Top() { signal a: Bit = false; signal b: Bit = true; signal y: Bit; signal first: Bit = false; let g = Gate(a, b, y) { f: |d: Bit, en: Bit| d & en }; }
digital for Top {
    on at(500n) { a <- true; }
    on at(750n) { first <- y; }
    on at(1u) { b <- false; }
    on at(1500n) { emit("r", both: if first { 1.0 } else { 0.0 }, one: if y { 1.0 } else { 0.0 }); }
}
"#;
    assert_eq!(ValueDesign::emitted(design), [("both".to_string(), 1.0), ("one".to_string(), 0.0)]);
}

#[test]
fn a_reference_read_where_a_value_stands_gives_the_value_of_its_carrier() {
    // T282 (§3.1.6): a reference to a discrete carrier is read where no reference type is named, so with `a` 7 each reaction commits
    // 7, and `a + a` 14
    let design = r#"fn id<T>(x: T) -> T { x }
module Top() { signal a: Bit<u8> = 7; signal d: Bit<u8> = 0; }
digital for Top { on at(1u) { REACTION } on at(1500n) { emit("r", d: d as f64); } }
"#;
    for (reaction, wanted) in [
        ("let c = a; let n: u8 = c; d <- n;", 7.0),
        ("let n: u8 = id(a); d <- n;", 7.0),
        ("d <- a + a;", 14.0),
        ("let pair = (a, a); let n: u8 = pair.0; d <- n;", 7.0),
        ("let list = [a, a]; let n: u8 = list[1]; d <- n;", 7.0),
        ("let held = Some(a); d <- held.unwrap_or(0);", 7.0),
        // §1.5.11: `..` has no bound, so it contains every value
        ("d <- if (..).contains(a) { 1 } else { 2 };", 1.0),
    ] {
        assert_eq!(ValueDesign::emitted(&design.replace("REACTION", reaction)), [("d".to_string(), wanted)], "{reaction}");
    }
}

#[test]
fn a_commit_through_a_reference_that_is_chosen_writes_the_carrier_chosen() {
    // T282 (§3.1.6, ELAB-07 AC 2): a `let` of the reference type keeps the reference, so the commit of `a` (7) goes to `d` when `s` holds
    // and to `e` when it does not; the other keeps 0
    let design = r#"fn pick(s: bool, c: Bit<u8>, e: Bit<u8>) -> Bit<u8> { if s { c } else { e } }
module Top() { signal s: Bit = CHOICE; signal a: Bit<u8> = 7; signal d: Bit<u8> = 0; signal e: Bit<u8> = 0; }
digital for Top { on at(1u) { let c: Bit<u8> = CHOSEN; c <- a; } on at(1500n) { emit("r", d: d as f64, e: e as f64); } }
"#;
    for chosen in ["if s { d } else { e }", "pick(s, d, e)"] {
        for (choice, d, e) in [("true", 7.0, 0.0), ("false", 0.0, 7.0)] {
            let found = ValueDesign::emitted(&design.replace("CHOICE", choice).replace("CHOSEN", chosen));
            assert_eq!(found, [("d".to_string(), d), ("e".to_string(), e)], "s = {choice}: {chosen}");
        }
    }
}

#[test]
fn a_closure_and_a_text_bound_assigned_and_passed_are_the_values_held() {
    // T279 (C123, ELAB-06 AC 1): the closure assigned last is `x * 3`, so `call` gives `3 * 1`; the text assigned last is "high", which
    // the `match` gives for `q` 1 (`name(true)`) and not for `q` 0 ("low")
    let design = r#"fn adder() -> fn(u8) -> u8 { |x: u8| x + 2 }
fn call<F: Fn(u8) -> u8>(f: F) -> u8 { f(1) }
fn name(c: bool) -> str { if c { "high" } else { "low" } }
module Top() { signal q: Bit<u8> = GIVEN; signal o: Bit<u8> = 9; }
digital for Top { on at(1u) { BODY } on at(1500n) { emit("r", o: o as f64); } }
"#;
    let closure = "let f = if q > 1 { adder() } else { |x: u8| x + q }; f = |x: u8| x * 3; let pair = (f, 1u8); o <- call(pair.0);";
    let text = "let s = name(q > 1); s = \"high\"; let pair = (s, 1u8); o <- (pair.0 == match q { 0 => \"low\", _ => name(true) }) as u8;";
    for (body, given, wanted) in [(closure, "0", 3.0), (closure, "2", 3.0), (text, "1", 1.0), (text, "0", 0.0)] {
        assert_eq!(ValueDesign::emitted(&design.replace("GIVEN", given).replace("BODY", body)), [("o".to_string(), wanted)], "q = {given}: {body}");
    }
}

#[test]
fn an_event_and_a_template_chosen_and_passed_are_the_ones_chosen() {
    // T279 (C123, ELAB-06 AC 1): the event is `clk.rise()` (500 ns) where `go` holds and `clk.fall()` (1 us) where it does not, so at 750 ns
    // `q` is 1 and 0, and at 1.5 us 1 in both
    let event = r#"fn other(e: Event) -> Event { e }
module Top() { signal clk: Bit = false; signal go: Bit = CHOICE; signal q: Bit<u8> = 0; signal first: Bit<u8> = 0; let pair = (clk.rise(), 1u8); }
digital for Top {
    on at(500n) { clk <- true; }
    on at(1u) { clk <- false; }
    on other(if go { pair.0 } else { clk.fall() }) { q <- 1; }
    on at(750n) { first <- q; }
    on at(1500n) { emit("r", risen: first as f64, fallen: q as f64); }
}
"#;
    for (choice, risen) in [("true", 1.0), ("false", 0.0)] {
        assert_eq!(ValueDesign::emitted(&event.replace("CHOICE", choice)), [("risen".to_string(), risen), ("fallen".to_string(), 1.0)], "go = {choice}");
    }
    // `pick(true)` is `Cell { cs: 2.0 }`, a conductance of 2 S: 1 A into it stands at 0.5 V (1 V with the default `cs`)
    let template = r#"module Cell(a: Electrical) { cs: f64 = 1.0; }
analog for Cell { i(a, gnd) +> cs * v(a); }
fn pick(big: bool) -> Cell { if big { Cell { cs: 2.0 } } else { Cell } }
module Top() { signal x: Electrical; let t = if true { pick(true) } else { Cell }; let c1 = t(x); }
analog for Top { i(x) +> -1.0; }
"#;
    ValueDesign::assert_operating_point(template, &[("Top.x", 0.5)]);
}

#[test]
fn a_group_of_closures_of_a_body_is_called_by_the_one_chosen() {
    // T691 (ELAB-02 AC 1): in a reaction with `q` 4, `k` is 5 and the closure gives 4 + 5; with `q` 2, `double` gives 4. In an `analog`
    // block at `x` 3 the closure gives 4 where `v(a)` is positive and `double` 6 where it is not
    let reaction = r#"fn double(x: u8) -> u8 { x * 2 }
module Top() { signal q: Bit<u8> = GIVEN; }
digital for Top { on at(1u) { let k = q + 1; let g = if q > 3 { |x: u8| x + k } else { double }; emit("r", g: g(q) as f64); } }
"#;
    for (given, wanted) in [("4", 9.0), ("2", 4.0)] {
        assert_eq!(ValueDesign::emitted(&reaction.replace("GIVEN", given)), [("g".to_string(), wanted)], "q = {given}");
    }
    let analog = r#"fn double(x: u8) -> u8 { x * 2 }
module Top() { signal a: Electrical; signal o: Electrical; }
analog for Top { v(a) +> DRIVEN; let g = if v(a) > 0.0 { |x: u8| x + 1 } else { double }; v(o) +> g(3) as f64; }
"#;
    for (driven, wanted) in [("1.0", 4.0), ("-1.0", 6.0)] {
        ValueDesign::assert_operating_point(&analog.replace("DRIVEN", driven), &[("Top.o", wanted)]);
    }
}

#[test]
fn a_probe_and_a_partial_through_a_node_the_run_chooses_read_that_node() {
    // T690 (ELAB-02 AC 1, §14.2.3): with `v(q)` 1 the node is `x`: `v(x)` 3 and `ddx(2 v(x), v(x))` 2, so 5; with `v(q)` 0 it is `p`:
    // `v(p)` 7 and `ddx(2 v(x), v(p))` 0, so 7
    let design = r#"module Top() { signal x: Electrical; signal p: Electrical; signal q: Electrical; signal o: Electrical; }
analog for Top { v(x) +> 3.0; v(p) +> 7.0; v(q) +> DRIVEN;
    v(o) +> v(match v(q) > 0.5 { true => x, false => p }) + ddx(2.0 * v(x), v(match v(q) > 0.5 { true => x, false => p })); }
"#;
    for (driven, wanted) in [("1.0", 5.0), ("0.0", 7.0)] {
        ValueDesign::assert_operating_point(&design.replace("DRIVEN", driven), &[("Top.o", wanted)]);
    }
}

#[test]
fn a_text_the_run_chooses_is_the_text_of_its_record() {
    // T690 (§22.9.1 rule 3): the field holds the text of the leaf the choice took: "pass" with `k` 1, "fail" with `k` 0
    let design = r#"module Top() { k: u8 = GIVEN; }
digital for Top { on at(1u) { emit("s", v: if k > 0 { "pass" } else { "fail" }); } }
"#;
    for (given, wanted) in [("1", "pass"), ("0", "fail")] {
        let records = ValueDesign::records(&design.replace("GIVEN", given));
        let fields: Vec<_> = records.iter().flat_map(|record| record.fields.iter()).collect();
        let [(name, RecordField::Text(text))] = fields.as_slice() else { panic!("one text, found {fields:?}") };
        assert_eq!((name.as_str(), text.as_str()), ("v", wanted), "k = {given}");
    }
}

#[test]
fn a_recursion_the_run_bounds_gives_its_value_in_an_analog_block() {
    // T268 (EVAL-07 AC 3): `v(a)` is 3.25, which is 3 as a `u8` whatever the last digit of the solve is: `tri` adds `x` three times,
    // 9.75, and `even(3, x)` ends in `odd(0, x)`, `-x`
    let design = r#"fn tri(n: u8, x: f64) -> f64 { if n == 0 { 0.0 } else { x + tri(n - 1, x) } }
fn even(n: u8, x: f64) -> f64 { if n == 0 { x } else { odd(n - 1, x) } }
fn odd(n: u8, x: f64) -> f64 { if n == 0 { -x } else { even(n - 1, x) } }
module Top() { signal a: Electrical; signal o: Electrical; signal p: Electrical; }
analog for Top { v(a) +> 3.25; v(o) +> tri(v(a) as u8, v(a)); v(p) +> even(3, v(a)); }
"#;
    ValueDesign::assert_operating_point(design, &[("Top.o", 9.75), ("Top.p", -3.25)]);
}

#[test]
fn a_module_body_closure_probes_where_it_is_called() {
    // T606 (ELAB-01): `c(1.0)` is `1 + v(p)` with `v(p)` 2
    let design = r#"module Top() { signal p: Electrical; signal o: Electrical; let c = |y: f64| y + v(p); let z = c(1.0); }
analog for Top { v(p) +> 2.0; v(o) +> z; }
"#;
    ValueDesign::assert_operating_point(design, &[("Top.o", 3.0)]);
}

#[test]
fn a_generic_struct_a_module_parameter_names_gives_its_fields_in_the_analog_block() {
    // T762 (§3.8.2): `m` draws `1e-3 (k[0][0] v(a) + k[1][1] v(b))` from `a`, where 10 mA enters and `v(b)` is 2. `make([1, 2])` has the
    // diagonal 1, 2: `v(a)` = 10 - 2 * 2 = 6; the literal has 1, 1: 10 - 2 = 8
    let design = r#"struct A<const N: usize> { k: [[f64; N]; N] }
fn make<const N: usize>(r: [f64; N]) -> A<N> { let k = [[0.0; N]; N]; for i in 0..N { k[i][i] = r[i]; } A { k: k } }
module M<const N: usize>(p: [Electrical; N]) where N >= 1 { r: [f64; N]; let approximation = VALUE; }
analog<N> for M<N> { READ let total = 0.0; for k in 0..N { total += modes[k][k] * v(p[k]); } i(p[0]) +> 1.0e-3 * total; }
module Top() { signal a: Electrical; signal b: Electrical; let m = M::<2> { r: [1.0, 2.0] }([a, b]); }
analog for Top { v(b) +> 2.0; i(a) +> -1.0e-2; }
"#;
    for (value, read, wanted) in [
        ("make(r)", "let modes = approximation.k;", 6.0),
        ("A::<N> { k: [[1.0; N]; N] }", "let modes = approximation.k;", 8.0),
        ("make(r)", "let whole = approximation; let modes = whole.k;", 6.0),
    ] {
        ValueDesign::assert_operating_point(&design.replace("VALUE", value).replace("READ", read), &[("Top.a", wanted)]);
    }
}

#[test]
fn a_parent_reads_the_last_binding_of_a_let_bound_twice() {
    // T779 (§21 rule 5): `c.analog.y` is the second `y`, the first plus 2: 3 + 2
    let design = r#"module Chain(a: Electrical) {}
analog for Chain { let y = 3.0; let y = y + 2.0; let z = v(a); i(a, gnd) +> z; }
module Top() { signal a: Electrical; signal o: Electrical; let c = Chain(a); }
analog for Top { potential(a) +> 1.0; potential(o) +> c.analog.y; }
"#;
    ValueDesign::assert_operating_point(design, &[("Top.o", 5.0)]);
}

#[test]
fn an_initial_value_given_through_a_value_input_is_where_the_signal_starts() {
    // T649 (§5.1.5): `s` starts at the initial value over what the placer gives `x`, with `k` 1: `k`, `2 k`, `2 k + 1` and, through the
    // callee's `let`, `k + 1`; nothing drives `s`, so the result reads it
    let design = r#"module Init(a: Electrical, x: f64) -> f64 { INITIAL s }
module Top() { k: f64 = 1.0; signal a: Electrical; signal o: Electrical; let m = Init(a, GIVEN); }
analog for Top { v(a) +> 0.0; v(o) +> m; }
"#;
    for (initial, given, wanted) in [
        ("signal s: Bit<f64> = x;", "k", 1.0),
        ("signal s: Bit<f64> = x;", "k * 2.0", 2.0),
        ("signal s: Bit<f64> = x * 2.0 + 1.0;", "k", 3.0),
        ("let y = x + 1.0; signal s: Bit<f64> = y;", "k", 2.0),
    ] {
        ValueDesign::assert_operating_point(&design.replace("INITIAL", initial).replace("GIVEN", given), &[("Top.o", wanted)]);
    }
}

#[test]
fn a_chain_of_differentiated_functions_has_its_closed_form_derivative() {
    // T757 (§14.2.3): `f3` is `x^2`, `f2` 0.75 of it and `f1` 0.75 of that: `0.5625 x^2`, whose derivative at 2 is `1.125 * 2`
    let design = r#"fn f1(x: f64) -> f64 { f2(x) * 0.5 + f2(x) * 0.25 }
fn f2(x: f64) -> f64 { f3(x) * 0.5 + f3(x) * 0.25 }
fn f3(x: f64) -> f64 { x * x }
module Top() { signal a: Electrical; signal o: Electrical; }
analog for Top { v(a) +> 2.0; v(o) +> ddx(f1(v(a)), v(a)); }
"#;
    ValueDesign::assert_operating_point(design, &[("Top.o", 2.25)]);
}

#[test]
fn a_loop_left_by_a_break_gives_the_local_of_the_pass_it_left() {
    // T776 (§1.8.10): from 1 V no pass passes 90, so `w` is `1.5^8` = 25.62890625; from 10 V the sixth pass gives `10 * 1.5^6` = 113.90625
    // and the seventh leaves before it multiplies. The charge has no `1e-12` here: under the bound of a voltage it would equal 0
    let design = r#"module Top() { signal a: Electrical; signal h0: Tracked; }
analog for Top { v(a) +> DRIVEN; let w = v(a); for k in 0..8 { if w > 90.0 { break; } w = w * 1.5; } potential(h0) +> w; }
"#;
    for (driven, wanted) in [("1.0", 25.62890625), ("10.0", 113.90625)] {
        ValueDesign::assert_operating_point(&design.replace("DRIVEN", driven), &[("Top.h0", wanted)]);
    }
}

#[test]
fn a_chain_of_body_lets_that_divide_gives_its_value_under_its_condition() {
    // T777: with `d` 2 every link is `(2 + 2) / 2` = 2, so the arm draws `2 v(a) + 2e-3` = 2.002 A from `o` at 1 V, against the 1 S
    // of the last contribution: `v(o)` is -2.002; at 0.25 V the arm is not taken and `v(o)` is 0
    let design = r#"module Top() { signal a: Electrical; signal o: Electrical; d: u32 = 2; let n0 = d; let n1 = (n0 + n0) / d; let n2 = (n1 + n1) / d; let n3 = (n2 + n2) / d; }
analog for Top { v(a) +> DRIVEN; if v(a) > 0.5 { i(o, gnd) +> (n3 as f64) * v(a); i(o, gnd) +> (n3 as f64) * 1.0e-3; } i(o, gnd) +> v(o); }
"#;
    for (driven, wanted) in [("1.0", -2.002), ("0.25", 0.0)] {
        ValueDesign::assert_operating_point(&design.replace("DRIVEN", driven), &[("Top.o", wanted)]);
    }
}

#[test]
fn a_chain_of_module_body_lets_drives_a_signal_with_its_value() {
    // T759: each of the ten links doubles `g`, 1: `2^10`
    let links: String = (1..=10).map(|link| format!(" let a{link} = a{previous} + a{previous};", previous = link - 1)).collect();
    let design = format!("module Top() {{ g: f64 = 1.0; let a0 = g;{links} signal y: Bit<f64>; y = a10; }}\ndigital for Top {{ on at(1u) {{ emit(\"r\", y: y); }} }}\n");
    assert_eq!(ValueDesign::emitted(&design), [("y".to_string(), 1024.0)]);
}

#[test]
fn a_function_left_without_a_node_takes_the_way_written_for_it() {
    // §3.2.8: `p` is at 5 V, `q` at 2 V and `r` at 1 V, so with the node given each function reads 5 - 2 = 3. Left out:
    // the `None` arm adds 100 to 5; `?` leaves with `None`, read as -1; the `else` block returns 7; `is_some` gives 9; and
    // `unwrap_or(c)` reads v(q, p) = 2 - 5 = -3 where the node is left out and v(q, r) = 2 - 1 = 1 where it is given.
    let design = "module Source(p: Electrical) { volts: f64; }\nanalog for Source { v(p) +> volts; }\n\
                  fn matched(a: Electrical, b: Electrical?) -> f64 { match b { Some(n) => v(a, n), None => v(a) + 100.0 } }\n\
                  fn early(a: Electrical, b: Electrical?) -> f64? { let n = b?; Some(v(a, n)) }\n\
                  fn fallen(a: Electrical, b: Electrical?) -> f64 { let Some(n) = b else { return 7.0; }; v(a, n) }\n\
                  fn asked(a: Electrical, b: Electrical?) -> f64 { if b.is_some() { v(a, b.unwrap()) } else { 9.0 } }\n\
                  fn other(a: Electrical, c: Electrical, b: Electrical?) -> f64 { v(a, b.unwrap_or(c)) }\n\
                  module Reads(p: Electrical, q: Electrical, r: Electrical, given: VSignal, left: VSignal, tried: VSignal, tried_left: VSignal, fell: VSignal, fell_left: VSignal, asks: VSignal, asks_left: VSignal, or_given: VSignal, or_left: VSignal) { }\n\
                  analog for Reads {\n\
                  potential(given) +> matched(p, q); potential(left) +> matched(p);\n\
                  potential(tried) +> early(p, q).unwrap_or(-1.0); potential(tried_left) +> early(p).unwrap_or(-1.0);\n\
                  potential(fell) +> fallen(p, q); potential(fell_left) +> fallen(p);\n\
                  potential(asks) +> asked(p, q); potential(asks_left) +> asked(p);\n\
                  potential(or_given) +> other(q, p, r); potential(or_left) +> other(q, p);\n}\n\
                  module Top() { signal p: Electrical; signal q: Electrical; signal r: Electrical; signal given: VSignal; signal left: VSignal; signal tried: VSignal; signal tried_left: VSignal; signal fell: VSignal; signal fell_left: VSignal; signal asks: VSignal; signal asks_left: VSignal; signal or_given: VSignal; signal or_left: VSignal;\n\
                  let sp = Source(p) { volts: 5.0 }; let sq = Source(q) { volts: 2.0 }; let sr = Source(r) { volts: 1.0 };\n\
                  let reads = Reads(p, q, r, given, left, tried, tried_left, fell, fell_left, asks, asks_left, or_given, or_left); }\n";
    ValueDesign::assert_operating_point(
        design,
        &[("Top.given", 3.0), ("Top.left", 105.0), ("Top.tried", 3.0), ("Top.tried_left", -1.0), ("Top.fell", 3.0), ("Top.fell_left", 7.0), ("Top.asks", 3.0), ("Top.asks_left", 9.0), ("Top.or_given", 1.0), ("Top.or_left", -3.0)],
    );
}

#[test]
fn nothing_after_the_exit_of_a_node_left_out_reads_the_node() {
    // §1.5.16, §3.2.8: `p` is at 5 V and `q` at 2 V, so v(p, q) is 3. Left out, each body leaves with 7 before it reads the node; given, it
    // goes on: 3 as the tail, 3 + 1 = 4 where it adds 1, 3 + 3 = 6 where it reads the node twice and 3 * 3 = 9 over three passes. With the
    // exit in an operand: 1 + 3 = 4, 3 * 2 = 6, 5 + 3 + 3 = 11, 10 * 3 + 3 = 33, max(3, 1) = 3, and 7 + 3 = 10 after a block that sets 7.
    let bodies = [
        ("if b.is_none() { return 7.0; } v(a, b.unwrap())", 3.0),
        ("if b.is_none() { return 7.0; }; let n = b.unwrap(); v(a, n)", 3.0),
        ("if b.is_some() { } else { return 7.0; } let x = v(a, b.unwrap()); x + 1.0", 4.0),
        ("match b { None => { return 7.0; } Some(_) => {} } v(a, b.unwrap())", 3.0),
        ("let n = match b { Some(n) => n, None => return 7.0 }; v(a, n)", 3.0),
        ("let n = if let Some(n) = b { n } else { return 7.0; }; v(a, n) + v(a, b.unwrap())", 6.0),
        ("let x = match b { Some(n) => v(a, n), None => return 7.0 }; x + v(a, b.unwrap())", 6.0),
        // the exit in a block whose value a `let` or an assignment takes
        ("let y = { if b.is_none() { return 7.0; } v(a, b.unwrap()) }; y + 1.0", 4.0),
        ("let y = { let Some(n) = b else { return 7.0; }; v(a, n) }; y + 1.0", 4.0),
        ("let y = 0.0; y = { if b.is_none() { return 7.0; } v(a, b.unwrap()) }; y", 3.0),
        // after an exit the run decides, in an arm of the run and in a loop
        ("if v(a) > 100.0 { return 1.0; } if b.is_none() { return 7.0; } v(a, b.unwrap())", 3.0),
        ("if v(a) > 100.0 { return 1.0; } let Some(n) = b else { return 7.0; }; v(a, n)", 3.0),
        ("if v(a) > 1.0 { if b.is_none() { return 7.0; } return v(a, b.unwrap()); } 0.0", 3.0),
        ("let s = 0.0; for k in 0..3 { if b.is_none() { return 7.0; } s += v(a, b.unwrap()); } s", 9.0),
        // the exit in an operand: of an operator, of a call, of a method, of a condition, of a `match` and of an argument a call lifts
        ("1.0 + { if b.is_none() { return 7.0; } v(a, b.unwrap()) }", 4.0),
        ("({ if b.is_none() { return 7.0; } v(a, b.unwrap()) }) * 2.0", 6.0),
        ("v(a) + { if b.is_none() { return 7.0; } v(a, b.unwrap()) } + v(a, b.unwrap())", 11.0),
        ("scaled({ if b.is_none() { return 7.0; } v(a, b.unwrap()) }, v(a, b.unwrap()))", 33.0),
        ("({ if b.is_none() { return 7.0; } v(a, b.unwrap()) }).max(1.0)", 3.0),
        ("if ({ if b.is_none() { return 7.0; } v(a, b.unwrap()) > 1.0 }) { v(a, b.unwrap()) } else { 0.0 }", 3.0),
        ("match ({ if b.is_none() { return 7.0; } Some(v(a, b.unwrap())) }) { Some(x) => x + v(a, b.unwrap()), None => 0.0 }", 6.0),
        ("or_zero(1.0 + { if b.is_none() { return 7.0; } v(a, b.unwrap()) })", 4.0),
        // after an exit the run decides, after an operand that assigns what the exit gives, and in the condition of a loop (0, 1.5, 3)
        ("1.0 + { if v(a) > 100.0 { return 1.0; } if b.is_none() { return 7.0; } v(a, b.unwrap()) }", 4.0),
        ("let s = 1.0; ({ s = 7.0; s }) + { if b.is_none() { return s; } v(a, b.unwrap()) }", 10.0),
        ("let s = 0.0; while ({ if b.is_none() { return 7.0; } s < v(a, b.unwrap()) }) { s += 1.5; } s", 3.0),
        // a `break`, and the `return` of a closure, which leaves the closure alone (1 + 6 = 7)
        ("let s = 1.0; loop { s = 1.0 + { if b.is_none() { s = 7.0; break; } v(a, b.unwrap()) }; break; } s", 4.0),
        ("let g = |x: f64| x + { if b.is_none() { return x + 6.0; } v(a, b.unwrap()) }; g(1.0)", 4.0),
    ];
    let count = bodies.len();
    let functions: String = bodies.iter().enumerate().map(|(at, (body, _))| format!("fn read{at}(a: Electrical, b: Electrical?) -> f64 {{ {body} }}\n")).collect();
    let reads: String = (0..count).map(|at| format!("potential(given[{at}]) +> read{at}(p, q); potential(left[{at}]) +> read{at}(p);\n")).collect();
    let design = format!(
        "module Source(p: Electrical) {{ volts: f64; }}\nanalog for Source {{ v(p) +> volts; }}\n\
         fn scaled(x: f64, y: f64) -> f64 {{ 10.0 * x + y }}\nfn or_zero(x: f64?) -> f64 {{ x.unwrap_or(0.0) }}\n{functions}\
         module Reads(p: Electrical, q: Electrical, given: [VSignal; {count}], left: [VSignal; {count}]) {{ }}\nanalog for Reads {{\n{reads}}}\n\
         module Top() {{ signal p: Electrical; signal q: Electrical; signal given: [VSignal; {count}]; signal left: [VSignal; {count}];\n\
         let sp = Source(p) {{ volts: 5.0 }}; let sq = Source(q) {{ volts: 2.0 }}; let reads = Reads(p, q, given, left); }}\n"
    );
    let wanted: Vec<(String, f64)> = bodies.iter().enumerate().flat_map(|(at, (_, given))| [(format!("Top.given[{at}]"), *given), (format!("Top.left[{at}]"), 7.0)]).collect();
    ValueDesign::assert_operating_point(&design, &wanted.iter().map(|(name, value)| (name.as_str(), *value)).collect::<Vec<_>>());
}

#[test]
fn a_literal_an_exit_gives_has_the_type_the_closure_or_the_loop_gives() {
    // §1.4.4, §1.8.8, §1.8.11: a literal of an early `return`, or of a `break`, takes the type of the other values, before it or after it.
    // Each reads what is written: the literal where its exit runs and the argument where it does not.
    let reads = [
        ("|x: f64| { if x > 1.0 { return 7.0; } x }", [("g(2.0)", 7.0), ("g(0.5)", 0.5)]),
        ("|x: f64| { if x > 1.0 { return x; } 7.0 }", [("g(2.0)", 2.0), ("g(0.5)", 7.0)]),
        ("|x: f64| { if x > 1.0 { return 7.0; } 1.0 }", [("g(2.0)", 7.0), ("g(0.5)", 1.0)]),
        ("|x: f64| { if x > 1.0 { return -7.0; } if x > 0.25 { return x; } 1.0 }", [("g(2.0)", -7.0), ("g(0.5)", 0.5)]),
        ("|x: f32| { if x > 1.0 { return 7.0; } x }", [("g(2.0) as f64", 7.0), ("g(0.5) as f64", 0.5)]),
        ("|x: u8| { if x > 1 { return 7; } x }", [("g(2) as f64", 7.0), ("g(1) as f64", 1.0)]),
        ("|x: u8| { if x > 1 { return x; } 7 }", [("g(2) as f64", 2.0), ("g(1) as f64", 7.0)]),
        ("|x: u8| { if x > 1 { return 7; } 3 }", [("g(2) as f64", 7.0), ("g(1) as f64", 3.0)]),
        ("|x: u8| { if x > 1 { return Some(7); } Some(x) }", [("g(2).unwrap() as f64", 7.0), ("g(1).unwrap() as f64", 1.0)]),
        ("|x: u8| { if x > 1 { return (7, 1.5); } (x, 2.5) }", [("g(2).0 as f64", 7.0), ("g(1).1", 2.5)]),
        ("|x: f64| loop { if x > 1.0 { break 7.0; } break x; }", [("g(2.0)", 7.0), ("g(0.5)", 0.5)]),
        ("|x: u8| loop { if x > 1 { break x; } break 7; }", [("g(2) as f64", 2.0), ("g(1) as f64", 7.0)]),
    ];
    let count = 2 * reads.len();
    let mut lines = String::new();
    let mut wanted: Vec<(String, f64)> = Vec::new();
    for (at, (closure, calls)) in reads.iter().enumerate() {
        for (offset, (call, value)) in calls.iter().enumerate() {
            let place = 2 * at + offset;
            lines.push_str(&format!("potential(x[{place}]) +> {{ let g = {closure}; {call} }};\n"));
            wanted.push((format!("Top.x[{place}]"), *value));
        }
    }
    let design = format!("module Reads(x: [VSignal; {count}]) {{ }}\nanalog for Reads {{\n{lines}}}\nmodule Top() {{ signal x: [VSignal; {count}]; let reads = Reads(x); }}\n");
    ValueDesign::assert_operating_point(&design, &wanted.iter().map(|(name, value)| (name.as_str(), *value)).collect::<Vec<_>>());
}

#[test]
fn a_panic_for_a_node_left_out_stops_the_run_with_its_text() {
    // §1 rule 11, §1.5.16: the body has no `return`, and what follows its `panic` reads the node nowhere
    for body in ["if b.is_none() { panic(\"no node\"); } v(a, b.unwrap())", "let Some(n) = b else { panic(\"no node\") }; v(a, n)"] {
        let design = format!("fn read(a: Electrical, b: Electrical?) -> f64 {{ {body} }}\nmodule Top() {{ signal p: Electrical; signal x: VSignal; }}\nanalog for Top {{ v(p) +> 5.0; potential(x) +> read(p); }}\n");
        let (_directory, project) = ValueDesign::project(&design);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["x".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{body}: {failure}"));
        let Err(failure) = session.run(&mut Ignore) else { panic!("{body}: the run gave a value") };
        let report = failure.to_string();
        assert!(report.contains("E0105") && report.contains("no node"), "{body}: {report}");
    }
}

#[test]
fn the_methods_and_the_closures_over_a_node_a_function_may_be_left_without_run_for_the_node_given() {
    // §3.2.8, §3 rule 7, H.4: `p` is at 5 V, `q` at 2 V and `r` at 1 V. `map` gives v(q) + 1 = 3 and, with the node left out, 9; with a
    // function named it gives 2 * 2 = 4. `and_then` gives v(q) = 2, above 1.5, and None, read as -1, for `r`. `or(c)` reads v(p, q) = 3
    // where `q` is given and v(p, r) = 4 where it is not. The closure `g` takes the optional node: 2 + 1 = 3, or 100 + 1 = 101. The
    // `while let` adds v(q) three times, 6, and never runs for a node left out, 0. The enum holds the node of v(p, q) = 3 or the 4 beside
    // it. `h` of the block names `p` and takes the other node: v(p, q) + v(p, r) = 3 + 4 = 7. A closure that
    // reads nothing of the node says whether it is given, 1 or 2.
    let design = "module Source(p: Electrical) { volts: f64; }\nanalog for Source { v(p) +> volts; }\n\
                  enum Result<T, E> { Ok(T), Err(E) }\n\
                  fn twice(n: Electrical) -> f64 { 2.0 * v(n) }\n\
                  fn mapped(b: Electrical?) -> f64 { b.map(|n| v(n) + 1.0).unwrap_or(9.0) }\n\
                  fn named(b: Electrical?) -> f64 { b.map(twice).unwrap_or(9.0) }\n\
                  fn given(b: Electrical?) -> f64 { b.map(|_| 1.0).unwrap_or(2.0) }\n\
                  fn chained(b: Electrical?) -> f64 { b.and_then(|n| if v(n) > 1.5 { Some(v(n)) } else { None }).unwrap_or(-1.0) }\n\
                  fn either(a: Electrical, c: Electrical, b: Electrical?) -> f64 { v(a, b.or(c)) }\n\
                  fn taken(b: Electrical?) -> f64 { let g = |m: Electrical?| match m { Some(n) => v(n), None => 100.0 }; g(b) + 1.0 }\n\
                  fn summed(b: Electrical?) -> f64 { let s = 0.0; let k = 0; while let Some(n) = b { s = s + v(n); k = k + 1; if k == 3 { break; } } s }\n\
                  fn settled(a: Electrical, w: Result<Electrical, f64>) -> f64 { match w { Result::Ok(n) => v(a, n), Result::Err(x) => x } }\n\
                  module Reads(p: Electrical, q: Electrical, r: Electrical, o: [VSignal; 16]) { }\n\
                  analog for Reads {\n\
                  potential(o[0]) +> mapped(q); potential(o[1]) +> mapped(); potential(o[2]) +> named(q);\n\
                  potential(o[3]) +> chained(q); potential(o[4]) +> chained(r);\n\
                  potential(o[5]) +> either(p, r, q); potential(o[6]) +> either(p, r);\n\
                  potential(o[7]) +> taken(q); potential(o[8]) +> taken();\n\
                  potential(o[9]) +> summed(q); potential(o[10]) +> summed();\n\
                  potential(o[11]) +> settled(p, Result::Ok(q)); potential(o[12]) +> settled(p, Result::Err(4.0));\n\
                  let h = |m: Electrical| v(p, m); potential(o[13]) +> h(q) + h(r);\n\
                  potential(o[14]) +> given(q); potential(o[15]) +> given();\n}\n\
                  module Top() { signal p: Electrical; signal q: Electrical; signal r: Electrical; signal o: [VSignal; 16];\n\
                  let sp = Source(p) { volts: 5.0 }; let sq = Source(q) { volts: 2.0 }; let sr = Source(r) { volts: 1.0 }; let reads = Reads(p, q, r, o); }\n";
    let wanted = [3.0, 9.0, 4.0, 2.0, -1.0, 3.0, 4.0, 3.0, 101.0, 6.0, 0.0, 3.0, 4.0, 7.0, 1.0, 2.0];
    let names: Vec<String> = (0..wanted.len()).map(|at| format!("Top.o[{at}]")).collect();
    ValueDesign::assert_operating_point(design, &names.iter().map(String::as_str).zip(wanted).collect::<Vec<_>>());
}

#[test]
fn a_closure_of_a_function_reads_the_node_its_call_was_given() {
    // §1.5.14, §3 rule 7: `p` is at 5 V, `q` at 2 V and `r` at 1 V. `summed(p)` is (1 + 5) + (2 + 5) = 13 and `summed(q)` 3 + 4 = 7;
    // `passed(p)` is 2 * 5 and, at the operating point, where `ddt` is 0, 1: 11. `chosen(p, q)` takes the closure that captures, 3 * 5,
    // for v(q) is above 1.5, and `chosen(p, r)` the first, 3. `across` is 2 * v(p, q) = 6, and `nested(p, q)` 2 + summed(p) - 2 = 13
    let design = "module Source(p: Electrical) { volts: f64; }\nanalog for Source { v(p) +> volts; }\n\
                  fn apply<F: Fn(f64) -> f64>(g: F, x: f64) -> f64 { g(x) }\n\
                  fn summed(a: Electrical) -> f64 { let f = |x: f64| x + v(a); f(1.0) + f(2.0) }\n\
                  fn passed(a: Electrical) -> f64 { apply(|x: f64| x * v(a), 2.0) + apply(|x: f64| ddt(a) + x, 1.0) }\n\
                  fn chosen(a: Electrical, b: Electrical) -> f64 { let f = |x: f64| x; if v(b) > 1.5 { f = |x: f64| x * v(a); } f(3.0) }\n\
                  fn across(n: [Electrical; 2]) -> f64 { let m = n; let d = |s: f64| s * v(m[0], n[1]); d(2.0) }\n\
                  fn nested(a: Electrical, b: Electrical) -> f64 { let f = |x: f64| x + summed(a); let g = |m: Electrical| f(v(m)) - v(b); g(b) }\n\
                  module Reads(p: Electrical, q: Electrical, r: Electrical, o: [VSignal; 7]) { }\n\
                  analog for Reads {\n\
                  potential(o[0]) +> summed(p); potential(o[1]) +> summed(q); potential(o[2]) +> passed(p); potential(o[3]) +> chosen(p, q);\n\
                  potential(o[4]) +> chosen(p, r); potential(o[5]) +> across([p, q]); potential(o[6]) +> nested(p, q);\n}\n\
                  module Top() { signal p: Electrical; signal q: Electrical; signal r: Electrical; signal o: [VSignal; 7];\n\
                  let sp = Source(p) { volts: 5.0 }; let sq = Source(q) { volts: 2.0 }; let sr = Source(r) { volts: 1.0 }; let reads = Reads(p, q, r, o); }\n";
    let wanted = [13.0, 7.0, 11.0, 15.0, 3.0, 6.0, 13.0];
    let names: Vec<String> = (0..wanted.len()).map(|at| format!("Top.o[{at}]")).collect();
    ValueDesign::assert_operating_point(design, &names.iter().map(String::as_str).zip(wanted).collect::<Vec<_>>());
}

#[test]
fn an_inner_array_the_run_picks_whole_is_read_and_committed_element_by_element() {
    // §3.1.6, §5.1.8. `n` is 1 at 1 us, so `w[n]` is `k` = [5, 6] and `g[n]` is [9, 10]. Read: 5 + 10 * 6 = 65 and, through `total`, 11 and
    // 19; `r` keeps the `k` it was bound to while `at` goes to 0, so its elements are 5 and 6. Then `w[n]` takes [21, 22], `g[n]` through `s`
    // [31, 32]. At 1200n `t` is `w[0]`, whose first element is `x`: 41, and `y` stays 2. `c[n][at]`, `at` 0, is `m`: [51, 52]. `v[at - 1]`,
    // `at` 1, is the `w[n]` that `v` was bound with, `k`: [61, 62]
    let design = "fn total(r: [Bit<u8>; 2]) -> u8 { r[0] + r[1] }\n\
                  module Top() { signal n: Bit<usize> = 1; signal x: Bit<u8> = 1; signal y: Bit<u8> = 2; signal k: [Bit<u8>; 2] = [5, 6]; signal m: [Bit<u8>; 2] = [3, 4];\n\
                  signal g: [[Bit<u8>; 2]; 2] = [[7, 8], [9, 10]]; signal o: [Bit<u8>; 5] = [0; 5]; }\n\
                  digital for Top {\n\
                  on at(1u) { let w: [[Bit<u8>; 2]; 2] = [[x, y], k]; let whole = w[n]; let at: usize = n; let r: [Bit<u8>; 2] = w[at]; let s: [Bit<u8>; 2] = g[at]; at = 0;\n\
                  o[0] <- whole[0] + 10 * whole[1]; o[1] <- total(w[n]); o[2] <- total(g[n]); o[3] <- r[0]; o[4] <- r[1 - at]; w[n] <- [21, 22]; s <- [31, 32]; }\n\
                  on at(1200n) { emit(\"r\", a: x as f64, b: y as f64, c: k[0] as f64, d: k[1] as f64, e: g[0][0] as f64, f: g[1][0] as f64, g: g[1][1] as f64);\n\
                  emit(\"r\", a: o[0] as f64, b: o[1] as f64, c: o[2] as f64, d: o[3] as f64, e: o[4] as f64);\n\
                  let w: [[Bit<u8>; 2]; 2] = [[x, y], k]; let at: usize = 0; let t: [Bit<u8>; 2] = w[at]; t[at] <- 41;\n\
                  let c: [[[Bit<u8>; 2]; 2]; 2] = [w, [m, k]]; c[n][at] <- [51, 52]; let v: [[Bit<u8>; 2]; 2] = [w[n], m]; at = 1; v[at - 1] <- [61, 62]; }\n\
                  on at(1500n) { emit(\"r\", a: x as f64, b: y as f64, c: m[0] as f64, d: m[1] as f64, e: k[0] as f64, f: k[1] as f64); }\n}\n";
    let wanted: [&[f64]; 3] = [&[1.0, 2.0, 21.0, 22.0, 7.0, 31.0, 32.0], &[65.0, 11.0, 19.0, 5.0, 6.0], &[41.0, 2.0, 51.0, 52.0, 61.0, 62.0]];
    let records = ValueDesign::records(design);
    assert_eq!(records.len(), wanted.len(), "{records:?}");
    for (record, wanted) in records.iter().zip(wanted) {
        let found: Vec<f64> = record.fields.iter().map(|(name, field)| match field {
            RecordField::Real(value) => *value,
            other => panic!("a real `{name}`, found {other:?}"),
        }).collect();
        assert_eq!(found, wanted);
    }
}

#[test]
fn a_closure_over_a_node_that_the_run_chooses_reads_the_node_of_each_call() {
    // §3 rule 7, §14.2.1: `p` rises 1 V a microsecond, so the arm changes at 1 us. `through` gives v(p) = 0.5, then 2e-6 * ddt(p) =
    // 2e-6 * 1e6 = 2. `h` is 100 * 0.5 = 50, then 10 * 1.5 = 15. `chosen` gives 1, then v(q), the 15 of `h`, or 7 with the node left
    // out. `named` is 0.5, then `twice`, 2 * 1.5 = 3
    let design = "fn twice(n: Electrical) -> f64 { 2.0 * v(n) }\n\
                  fn through(m: Electrical, c: f64) -> f64 { let g = |n: Electrical| v(n); if c > 1.0 { g = |n: Electrical| 2.0e-6 * ddt(n); } g(m) }\n\
                  fn chosen(a: Electrical, b: Electrical?) -> f64 { let g = |m: Electrical?| 1.0; if v(a) > 1.0 { g = |m: Electrical?| match m { Some(n) => v(n), None => 7.0 }; } g(b) }\n\
                  fn named(m: Electrical) -> f64 { let g = |n: Electrical| v(n); if v(m) > 1.0 { g = twice; } g(m) }\n\
                  module Top() { signal p: Electrical; signal o: Electrical; signal q: Electrical; signal r: Electrical; signal s: Electrical; signal t: Electrical; }\n\
                  analog for Top { v(p) +> 1.0e6 * now(); let h = if v(p) > 1.0 { |n: Electrical| 10.0 * v(n) } else { |n: Electrical| 100.0 * v(n) };\n\
                  v(o) +> through(p, v(p)); v(q) +> h(p); v(r) +> chosen(p, q); v(s) +> chosen(p); v(t) +> named(p); }\n\
                  digital for Top { on at(500n) { emit(\"r\", o: v(o), q: v(q), r: v(r), s: v(s), t: v(t)); } on at(1500n) { emit(\"r\", o: v(o), q: v(q), r: v(r), s: v(s), t: v(t)); } }\n";
    let records = ValueDesign::records(design);
    assert_eq!(records.len(), 2, "{records:?}");
    for (record, (time, wanted)) in records.iter().zip([(0.5e-6, [0.5, 50.0, 1.0, 1.0, 0.5]), (1.5e-6, [2.0, 15.0, 15.0, 7.0, 3.0])]) {
        for ((name, field), wanted) in record.fields.iter().zip(wanted) {
            let RecordField::Real(found) = field else { panic!("a real `{name}`, found {field:?}") };
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("elaboration values", name, Coordinate::Time(time)), wanted, *found);
        }
    }
}

#[test]
fn a_reference_to_a_carrier_that_is_left_out_is_none() {
    // §3.2.8: given `b`, the function adds what it holds, 10 + 20 = 30; left out, `b` is `None` and `unwrap_or` gives 1: 10 + 1 = 11
    let design = "fn sum(x: Bit<u8>, y: Bit<u8>?) -> u8 { x + y.unwrap_or(1) }\n\
                  module Top() { signal a: Bit<u8> = 10; signal b: Bit<u8> = 20; }\n\
                  digital for Top { on at(1u) { emit(\"r\", given: sum(a, b) as f64, left: sum(a) as f64); } }\n";
    assert_eq!(ValueDesign::emitted(design), [("given", 30.0), ("left", 11.0)].map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_reference_a_loop_gives_and_one_of_a_resolved_net_are_committed() {
    // T279 (§3.1.6, §5.2.15): `w` holds, so the loop leaves with `b`, read as 20 and then written 7, and `a` stays 10. The net chosen
    // is `x`: its one drive falls, so the wired AND of `x` is false (0) and that of `y`, still driven true, is 1.
    let design = "nature AndWire; impl Discrete<bool> for AndWire {}\n\
                  impl Resolve<bool> for AndWire { fn resolve<const N: usize>(d: [bool; N]) -> bool { d.iter().fold(true, |acc, x| acc && x) } }\n\
                  module Top() { signal w: Bit = true; signal a: Bit<u8> = 10; signal b: Bit<u8> = 20; signal s: Bit<u8> = 0; signal x: AndWire = true; signal y: AndWire = true; }\n\
                  digital for Top {\n\
                  on at(1u) { let r: Bit<u8> = loop { if w { break b; } else { break a; } }; s <- r; r <- 7; let net: AndWire = if w { x } else { y }; net <- false; }\n\
                  on at(1500n) { emit(\"r\", a: a as f64, b: b as f64, s: s as f64, x: if x { 1.0 } else { 0.0 }, y: if y { 1.0 } else { 0.0 }); }\n}\n";
    assert_eq!(ValueDesign::emitted(design), [("a", 10.0), ("b", 7.0), ("s", 20.0), ("x", 0.0), ("y", 1.0)].map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_commit_through_an_array_of_carriers_written_in_place_writes_the_carrier_it_names() {
    // §3.1.6: `r` stands for `[x, y]` and `n` is 1. At 1 us `r[1]` is `y`, read as 6; `r[n]` is `y` too, and `r[n - 1]` is `x`, read as
    // 5. The commits of that instant write `x` 7 and `y` 8, so at 1.5 us they are read back; `prev` of `r[n]` is then the 6 before.
    let design = "module Top() { signal n: Bit<usize> = 1; signal x: Bit<u8> = 5; signal y: Bit<u8> = 6; signal s: Bit<u8> = 0; signal t: Bit<u8> = 0; }\n\
                  digital for Top {\n\
                  on at(1u) { let r: [Bit<u8>; 2] = [x, y]; s <- r[1]; t <- r[n] + r[n - 1]; r[0] <- 7; r[n] <- 8; }\n\
                  on at(1500n) { let r: [Bit<u8>; 2] = [x, y]; emit(\"r\", x: x as f64, y: y as f64, s: s as f64, t: t as f64, before: r[n].prev() as f64); }\n}\n";
    assert_eq!(ValueDesign::emitted(design), [("x", 7.0), ("y", 8.0), ("s", 6.0), ("t", 11.0), ("before", 6.0)].map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn the_elements_of_an_array_written_in_place_are_references_of_every_form() {
    // §3.1.6, §5.1.8, with `n` 1. `q` holds an element of `m` and a choice, both made where `q` is bound: `q[0]` is `m[1]` and `q[n]` is
    // `x`, for `n` is above 0. `w` nests two arrays: `w[n][0]` is `k[0]`. The whole array `[x, y]` takes its two values at once, and
    // `f[n].b` is the field `b` of `d` alone, whose `a` stays 3.
    let design = "#[derive(Repr)] struct Pair { a: u8, b: u8 }\n\
                  module Top() { signal n: Bit<usize> = 1; signal x: Bit<u8> = 0; signal y: Bit<u8> = 0; signal m: [Bit<u8>; 2] = [0, 0]; signal k: [Bit<u8>; 2] = [0, 0];\n\
                  signal c: Bit<Pair> = Pair { a: 1, b: 2 }; signal d: Bit<Pair> = Pair { a: 3, b: 4 }; }\n\
                  digital for Top {\n\
                  on at(1u) { let q: [Bit<u8>; 2] = [m[n], if n > 0 { x } else { y }]; q[0] <- 11; q[n] <- 12;\n\
                  let w: [[Bit<u8>; 2]; 2] = [m, k]; w[n][0] <- 13; w[1][n] <- 14; let f: [Bit<Pair>; 2] = [c, d]; f[n].b <- 9; }\n\
                  on at(1200n) { emit(\"first\", m0: m[0] as f64, m1: m[1] as f64, x: x as f64, y: y as f64, k0: k[0] as f64, k1: k[1] as f64, cb: c.b as f64, da: d.a as f64, db: d.b as f64);\n\
                  let r: [Bit<u8>; 2] = [x, y]; r <- [21, 22]; }\n\
                  on at(1500n) { emit(\"second\", x: x as f64, y: y as f64); }\n}\n";
    let fields = |record: &Record| record.fields.iter().map(|(name, field)| match field {
        RecordField::Real(value) => (name.clone(), *value),
        other => panic!("a real `{name}`, found {other:?}"),
    }).collect::<Vec<_>>();
    let records = ValueDesign::records(design);
    let [first, second] = records.as_slice() else { panic!("two records, found {records:?}") };
    let expected = [("m0", 0.0), ("m1", 11.0), ("x", 12.0), ("y", 0.0), ("k0", 13.0), ("k1", 14.0), ("cb", 2.0), ("da", 3.0), ("db", 9.0)];
    assert_eq!(fields(first), expected.map(|(name, value)| (name.to_string(), value)));
    assert_eq!(fields(second), [("x", 21.0), ("y", 22.0)].map(|(name, value)| (name.to_string(), value)));
}

#[test]
fn a_node_of_an_array_is_named_by_a_let_of_the_iteration_and_a_repeat_nests_in_a_generic_function() {
    // §1.4.7, §11 rule 12: `other` is 1 and then 0, a constant of each iteration. `x[e][m]` is 1 + 10 e + m, so with 100 times the second
    // the row 1 gives 11 + 100 * 12 = 1211 and the row 0 gives 1 + 100 * 2 = 201; at the operating point `delay` gives the value it reads.
    // §1.2.3: `sums` adds the diagonal of the 2 by 2 matrix through a repeat of a repeat over `N`, 1 + 4 = 5.
    for read in ["v(x[other][k])", "delay(x[other][k], 1n, None)", "v(x[again][k])", "delay(w[other][k], 1n, None)"] {
        let design = format!(
            "fn sums<const N: usize>(m: [[f64; N]; N]) -> f64 {{ let a = [[0.0; N]; N]; for i in 0..N {{ a[i][i] = 1.0; }} let t = 0.0; for i in 0..N {{ for j in 0..N {{ t += a[i][j] * m[i][j]; }} }} t }}\n\
             module Rows<const N: usize>(y: [Electrical; 2], z: Electrical) {{ m: [[f64; N]; N]; let s = sums(m); signal x: [[Electrical; 2]; 2]; signal w: [[VSignal; 2]; 2]; }}\n\
             analog<N> for Rows<N> {{\nv(z) +> s;\n\
             for e in 0..2 {{ for k in 0..2 {{ let value = 1.0 + 10.0 * (e as f64) + (k as f64); v(x[e][k]) +> value; potential(w[e][k]) +> value; }} }}\n\
             for end in 0..2 {{ let other = 1 - end; let again = other; let row = [0.0; 2]; for k in 0..2 {{ row[k] = {read}; }} v(y[end]) +> row[0] + 100.0 * row[1]; }}\n}}\n\
             module Top() {{ signal y: [Electrical; 2]; signal z: Electrical; let rows = Rows::<2> {{ m: [[1.0, 2.0], [3.0, 4.0]] }}(y, z); }}\n"
        );
        ValueDesign::assert_operating_point(&design, &[("Top.y[0]", 1211.0), ("Top.y[1]", 201.0), ("Top.z", 5.0)]);
    }
    // one the run gives, or that a statement assigns, names no node
    for named in ["let other = if v(y) > 0.5 { 1 } else { 0 };", "let other = 0; if v(y) > 0.5 { other = 1; }"] {
        let design = format!("module Top() {{ signal x: [Electrical; 2]; signal y: Electrical; }}\nanalog for Top {{ v(x[0]) +> 1.0; v(x[1]) +> 2.0; {named} v(y) +> v(x[other]); }}\n");
        let (_directory, project) = ValueDesign::project(&design);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["y".into()], ..RequestOverrides::default() };
        let refused = project.request(None, &overrides).and_then(|spec| Session::open(&project, &spec, &CompileCache::shared().settings()).map(drop));
        let Err(failure) = refused else { panic!("{named}: the design elaborated") };
        assert!(failure.report().contains("E0188"), "{named}: {}", failure.report());
    }
}

#[test]
fn an_array_pattern_of_a_law_names_the_nodes_of_the_ports_it_is_given() {
    // §1.6.11, §14.1: `a` and `b` are the nodes of the device's array ports. 3 V and 1 V: 2 (3 - 1) = 4, and with the pair in one array
    // 3 + 10 = 13. The device shorts `s` to `t`, 1 V over 1 kohm to ground: i = 1 mA and 2000 i = 2.
    let device = "module Law<const N: usize, F: Fn([Electrical; N], [Electrical; N]) -> f64>(y: Electrical, p: [Electrical; N], n: [Electrical; N]) { law: F; short: bool = false; }\n\
        analog<N, F> for Law<N, F> { if short { for k in 0..N { v(p[k], n[k]) +> 0.0; } } v(y) +> law(p, n); }\n";
    let bench = "module Top() { signal a: Electrical; signal b: Electrical; signal s: Electrical; signal t: Electrical; signal x: Electrical; signal y: Electrical; signal z: Electrical;\n\
        let one = Law(x, [a], [b]) { law: |[p], [n]| 2.0 * v(p, n) };\n\
        let two = Law(y, [a, b], [gnd_a, gnd_b]) { law: |[p, q], _| v(p) + 10.0 * v(q) };\n\
        let sensed = Law(z, [s], [t]) { law: |[p], [n]| 2000.0 * i(p, n), short: true };\n\
        signal gnd_a: Electrical; signal gnd_b: Electrical; }\n\
        analog for Top { v(a) +> 3.0; v(b) +> 1.0; v(s) +> 1.0; i(t) +> v(t) / 1000.0; v(gnd_a) +> 0.0; v(gnd_b) +> 0.0; }\n";
    ValueDesign::assert_operating_point(&format!("{device}{bench}"), &[("Top.x", 4.0), ("Top.y", 13.0), ("Top.z", 2.0)]);
}

#[test]
fn a_struct_that_holds_an_array_of_more_than_32_elements_is_carried() {
    // §2: the last element of each array and the byte between them, 1 + 2 + 3 = 6
    let design = "#[derive(Repr)]\nstruct Part { a: [f64; 40], b: u8, c: [[u8; 2]; 35] }\n\
        module Top() { signal y: Electrical; signal s: Bit<Part> = Part { a: [1.0; 40], b: 2, c: [[3; 2]; 35] }; }\n\
        analog for Top { v(y) +> s.a[39] + s.b as f64 + s.c[34][1] as f64; }\n";
    ValueDesign::assert_operating_point(design, &[("Top.y", 6.0)]);
}

#[test]
fn a_rate_a_reaction_reads_first_leaves_the_locals_of_the_analog_block_their_values() {
    // §14.5: the input of the `ddt` binds `a`, and the block of `Top` binds locals of its own, of the same type and of another. The
    // reaction reads the rate at 1 us, the slope of (3 t)^2 being 18 t. At 1.5 us the block gives 5 t + (5 t)^2 = 63.75, or 5, over the
    // 18 the placement holds
    let design = |statements: &str| format!("module Meter(x: f64) -> f64 {{ signal seen: Bit<f64> = 0.0; signal held: Tracked; let rate = ddt(held); seen }}\n\
        analog for Meter {{ potential(held) +> x; }}\n\
        digital for Meter {{ on at(1u) {{ seen <- rate; }} }}\n\
        module Top() {{ signal go: Bit = true; signal o: Electrical; let step = {{ let a = 3.0e6 * now(); a * a }}; let y = Meter(step); }}\n\
        analog for Top {{ {statements} }}\n\
        digital for Top {{ on at(1500n) {{ emit(\"r\", o: (v(o) * 100.0).round()); }} }}\n");
    for (statements, expected) in [
        ("let five = 5.0e6 * now(); let six = five * five; v(o) +> 1.0e-6 * y + five + six;", 8175.0),
        ("let held = go; let five = if held { 5.0 } else { 1.0 }; v(o) +> 1.0e-6 * y + five;", 2300.0),
    ] {
        assert_eq!(ValueDesign::emitted(&design(statements)), [("o".to_string(), expected)], "{statements}");
    }
}
