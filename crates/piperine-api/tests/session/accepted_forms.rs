//! Valid programs a review found refused (bugs 16 to 23): each is run, and the values are worked out by hand; a form no run
//! holds is refused with its own code. A form that works on a named thing works on a field or element of it, and a form that
//! works on a plain signal array works on any array of nodes or carriers.

use piperine_api::{Failure, Project, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

use crate::compound_assignment::OperatingPoint;

/// A digital design whose `require`s say what it computes.
struct Required;

impl Required {
    /// Runs `source`, top `Top`, for 3 ns and asserts that exactly the checks `names` ran and each passed.
    fn pass(source: &str, names: &[&str]) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("accepted_forms.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(3e-9), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{source}: {f}"));
        let found: Vec<(String, bool)> = session.verdict().requires().to_vec();
        let expected: Vec<(String, bool)> = names.iter().map(|name| ((*name).to_string(), true)).collect();
        assert_eq!(found, expected, "{source}");
    }

    /// Asserts that the run of `source`, top `Top`, stops with a fault whose text holds `named`.
    fn faults(source: &str, named: &str) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("accepted_forms.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(3e-9), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let failure = session.run(&mut Ignore).expect_err(source);
        assert!(failure.to_string().contains(named), "{source}: {failure}");
    }

    /// Asserts that `source`, top `Top`, is refused with exactly the codes `codes`.
    fn refused(source: &str, codes: &[&str]) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("accepted_forms.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(3e-9), ..RequestOverrides::default() };
        let opened = project.request(None, &overrides).and_then(|spec| Session::open(&project, &spec, &CompileCache::shared().settings()).map(|_| ()));
        let found: Vec<String> = match opened {
            Err(Failure::Diagnostics { found, .. }) => found.iter().map(|one| one.diagnostic.code.to_string()).collect(),
            other => panic!("{source}: {other:?}"),
        };
        assert_eq!(found, codes, "{source}");
    }
}

/// A definition of a signal with a `where` holds its value once, whatever computes it: a sum, a call that writes a local, and a signal a child's port is connected to.
#[test]
fn a_definition_with_a_where_takes_a_computed_value() {
    Required::pass(
        "fn counted(q: u8) -> u8 { let n = q; n = n + 1; n }
module Kid(in i: Bit<u8>, out o: Bit<u8>) { o = i + 1; }
module Top() {
    signal b: Bit<u8> = 3;
    signal s: Bit<u8> where s < 255 && s > 0; s = b + 1;
    signal c: Bit<u8> where c != 0; c = counted(b);
    signal w: Bit<u8> where w < 10; w = b * 2; signal o: Bit<u8>; let k = Kid(w, o);
}
digital for Top { on at(2n) { require(\"held\", s == 4 && c == 4 && w == 6 && o == 7); } }
",
        &["held"],
    );
}

/// The value of a definition with a `where` that is false for it is `E0231`, and a value that panics panics.
#[test]
fn a_false_where_of_a_computed_definition_is_a_fault() {
    for (condition, value, named) in [("s < 4", "b + 1", "E0231"), ("s < 255", "b / z", "divi")] {
        let source = format!(
            "module Top() {{ signal b: Bit<u8> = 3; signal z: Bit<u8> = 0; signal s: Bit<u8> where {condition}; s = {value}; }}
digital for Top {{ on at(2n) {{ require(\"read\", s == 4); }} }}
"
        );
        Required::faults(&source, named);
    }
}

/// A closure with a body reads what another closure's body contributes, its own local written twice: `o = v(p) * 3 = 6`
/// and `u = 3 * o = 18`; a chain of two such closures gives `2 * 1.5 = 3` and `3 * 3 = 9`.
#[test]
fn a_closure_with_a_body_reads_what_another_contributes() {
    let source = "module Top() { signal p: Electrical; signal o: Electrical; signal u: Electrical; signal g: Electrical; signal q: Electrical; signal r: Electrical; }
analog for Top {
    v(p) +> 2.0;
    v(o) +> { let f = |t: f64| { let z = v(p); z = z * t; z }; f(3.0) };
    v(u) +> { let f = |t: f64| t * v(o); f(3.0) };
    v(g) +> 1.5;
    v(q) +> { let f = |t: f64| { let z = v(g); z = z * t; z }; f(2.0) };
    v(r) +> { let f = |t: f64| { let z = v(q); z = z * t; z }; f(3.0) };
}
";
    OperatingPoint::assert_nodes(source, &[("o", 6.0), ("u", 18.0), ("q", 3.0), ("r", 9.0)]);
}

/// `-(3u8)` is the minus of a `u8`, which wraps to 253 (§1.5.20); `-(3)` is the literal `-3`, parentheses or not.
#[test]
fn a_minus_on_a_parenthesized_literal_reads_as_on_the_literal() {
    Required::pass(
        "const WRAPPED: u8 = -(3u8);
module Top() { signal n: Bit<u8> = 0; signal o: Bit<u8> = 0; signal m: Bit<u8> = 0; }
digital for Top {
    on at(1n) { let y = -(3u8); n <- y; let z = -((3u8)); o <- z; let w: u8 = -(3); m <- w; let s = -(3); require(\"signed\", s == -3); }
    on at(2n) { require(\"wrapped\", n == 253 && o == 253 && m == 253 && WRAPPED == 253); }
}
",
        &["signed", "wrapped"],
    );
}

/// The index of an array of nodes folds in a loop whatever holds the array: a child's signal, a bundle's field, a
/// function's parameter or a `let`: `1 + 2 = 3` twice, `3 + (5 + 2) = 10` and `3 * 2 + 2 * 3 = 12`.
#[test]
fn a_loop_indexes_any_array_of_nodes() {
    let source = "struct Bus { a: [Electrical; 2], b: Electrical }
fn total<const N: usize>(a: [Electrical; N]) -> f64 { let r = 0.0; for k in 0..N { r += v(a[k]); } r }
module C() { pub signal w: [Electrical; 2]; }
analog for C { v(w[0]) +> 1.0; v(w[1]) +> 2.0; }
module Top() {
    let c = C(); signal s: Bus; signal g: Electrical; signal h: Electrical;
    signal x: Electrical; signal y: Electrical; signal z: Electrical; signal o: Electrical;
}
analog for Top {
    v(s.a[0]) +> 1.0; v(s.a[1]) +> 2.0; v(s.b) +> 5.0; v(g) +> 3.0; v(h) +> 2.0;
    let child = 0.0; for k in 0..2 { child += v(c.w[k]); }
    let field = 0.0; for k in 0..2 { field += v(s.a[k]); }
    let arr = [g, h];
    let held = 0.0; for k in 0..2 { held += v(arr[k]) * v(arr[1 - k]); }
    v(x) +> child; v(y) +> field; v(z) +> total(s.a) + total([s.b, s.a[1]]); v(o) +> held;
}
";
    OperatingPoint::assert_nodes(source, &[("x", 3.0), ("y", 3.0), ("z", 10.0), ("o", 12.0)]);
}

/// `changed()` and `prev()` are given to a field or an element of a carrier of a composite value (§5.1.7), in an event
/// head and in the body it guards, nested and through the trait: the part's change at 1 ns counts once.
#[test]
fn a_part_of_a_composite_carrier_has_a_history() {
    Required::pass(
        "#[derive(Repr, PartialEq)] struct S { a: u7, b: bool }
#[derive(Repr, PartialEq)] struct O { s: S, c: u8 }
module Top() {
    signal s: Bit<S> = S { a: 1, b: false }; signal o: Bit<O> = O { s: S { a: 1, b: false }, c: 0 }; signal v: Bit<[u8; 2]> = [0; 2];
    signal n: Bit<u8> = 0; signal m: Bit<u8> = 0; signal e: Bit<u8> = 0; signal d: Bit<u8> = 0; signal was: Bit<u7> = 0;
}
digital for Top {
    on at(1n) { s.a <- 3; o.s.a <- 4; v[1] <- 3; }
    on s.a.changed() && now() > 0.0 { n <- n + 1; was <- s.a.prev(); }
    on Changes::changed(s.a) && now() > 0.0 { m <- m + 1; }
    on v[1].changed() && now() > 0.0 { e <- e + 1; }
    on o.s.a.changed() && now() > 0.0 { d <- d + 1; }
    on at(2n) { require(\"once\", n == 1 && m == 1 && e == 1 && d == 1); require(\"before\", was == 1); }
}
",
        &["once", "before"],
    );
}

/// An array of carriers whose value is an array connects to a port of its type, `out` and `in`, and through a parent
/// that hands its own port on.
#[test]
fn an_array_of_carriers_of_arrays_connects_to_a_port_of_its_type() {
    Required::pass(
        "module Kid(out c: [Bit<[u8; 2]>; 2] = [[5, 6]; 2], in n: Bit) {}
digital for Kid { on n.rise() { c[1] <- [1, 2]; } }
module Read(in c: [Bit<[u8; 2]>; 2], in n: Bit, out o: Bit<u8> = 0) {}
digital for Read { on n.rise() { o <- c[1][1] + c[0][0]; } }
module Middle(in c: [Bit<[u8; 2]>; 2], in n: Bit, out o: Bit<u8>) { let r = Read(c, n, o); }
module Top() { signal n: Bit = false; signal m: Bit = false; signal c: [Bit<[u8; 2]>; 2]; signal o: Bit<u8>; let k = Kid(c, n); let p = Middle(c, m, o); }
digital for Top {
    on at(1n) { n <- true; }
    on at(2n) { require(\"out\", c[1] == [1, 2] && c[0] == [5, 6]); m <- true; }
    on at(2500p) { require(\"in\", o == 7); }
}
",
        &["out", "in"],
    );
}

/// `decode` of a generic type takes its arguments from the type expected of the call, in a const and in a reaction.
#[test]
fn a_generic_decode_takes_its_arguments_from_the_expected_type() {
    Required::pass(
        "#[derive(Repr, PartialEq)] struct G<T> { a: T, b: bool }
const O: Option<G<u8>> = G::decode([true, false, false, false, false, false, false, false, false]);
const P: Option<Option<u8>> = Option::decode([true, false, false, false, false, false, false, false, false]);
module Top() {}
digital for Top {
    on at(1n) {
        require(\"struct\", O == Some(G { a: 1, b: false }));
        require(\"option\", P == Some(Some(0)));
        let q: Option<G<u8>> = G::decode([false, false, false, false, false, false, false, false, true]);
        require(\"run\", q == Some(G { a: 0, b: true }));
    }
}
",
        &["struct", "option", "run"],
    );
}

/// A field of a tuple is a place (§12.1.7): a commit and a definition write it, nested and as `.0.1`.
#[test]
fn a_tuple_field_is_a_place() {
    Required::pass(
        "module Top() {
    signal t: Bit<(u8, f64)> = (1, 0.5); signal n: Bit<((u8, u8), u8)> = ((1, 2), 3); signal d: Bit<(u8, u8)>;
    d.0 = 4; d.1 = 5;
}
digital for Top {
    on at(1n) { t.1 <- 2.5; n.0.1 <- 9; }
    on at(2n) { require(\"commit\", t.0 == 1 && t.1 == 2.5 && n.0.0 == 1 && n.0.1 == 9 && n.1 == 3); require(\"definition\", d.0 == 4 && d.1 == 5); }
}
",
        &["commit", "definition"],
    );
}

/// `.iter()` over instances a `for` names (§8.4.6) reads as the `for` over them does: instances with a result give their
/// results, `v(a) * 2 = 6` twice, and a part of one reads them; instances with no result are values no run holds, `E0112`
/// by either form.
#[test]
fn iter_over_instances_reads_as_for_does() {
    let held = "module C(a: Electrical) -> f64 { v(a) * 2.0 }
module Top() { signal a: Electrical; for i in 0..2 { let ms = C(a); } signal o: Electrical; signal q: Electrical; }
analog for Top { v(a) +> 3.0; v(o) +> ms.iter().fold(0.0, |s, x| s + x); let r = 0.0; for x in ms { r += x; } v(q) +> r; }
";
    OperatingPoint::assert_nodes(held, &[("o", 12.0), ("q", 12.0)]);
    for read in ["ms.iter().map(|c| c.up).fold(0.0, |s, x| s + x)", "{ let r = 0.0; for c in ms { r += c.up; } r }"] {
        let source = format!(
            "module C(a: Electrical) {{ pub let up = v(a) * 2.0; }}
module Top() {{ signal a: Electrical; for i in 0..2 {{ let ms = C(a); }} }}
analog for Top {{ v(a) +> 3.0; let r = {read}; }}
"
        );
        Required::refused(&source, &["E0112"]);
    }
}

/// A part an index of the run chooses reads the history of the element the index names (§5.1.7): each element of `v` has a
/// `changed()` and a `prev()` of its own.
#[test]
fn a_part_a_run_time_index_names_has_the_history_of_that_element() {
    Required::pass(
        "module Top() {
    signal v: Bit<[u8; 2]> = [1, 2]; signal k: Bit<u8> = 1; signal z: Bit<u8> = 0; signal tick: Bit = false;
    signal hits: Bit<u8> = 0; signal misses: Bit<u8> = 0; signal before: Bit<u8> = 0;
}
digital for Top {
    on at(1n) { v <- [1, 7]; tick <- true; }
    on tick.rise() && v[k].changed() { hits <- hits + 1; before <- v[k].prev(); }
    on tick.rise() && v[z].changed() { misses <- misses + 1; }
    on at(2n) { require(\"one\", hits == 1 && misses == 0 && before == 2); }
}
",
        &["one"],
    );
}

/// An event head is settled before the run, so a part it names takes no index of the run (`E0188`), as an element of an array of
/// carriers does not.
#[test]
fn an_event_head_takes_no_part_a_run_time_index_names() {
    Required::refused(
        "module Top() { signal v: Bit<[u8; 2]> = [0; 2]; signal k: Bit<u8> = 0; signal n: Bit<u8> = 0; }
digital for Top { on v[k].changed() { n <- n + 1; } }
",
        &["E0188"],
    );
}
