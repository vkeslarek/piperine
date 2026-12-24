//! `place op= value` is `place = place op value` with `place` evaluated once (Part I §1.5.12): the old value of the place, its
//! index included, is read before the right side runs, in a run and in a const expression alike; and the assignment reads the
//! old value, so a function that keeps it has every input it is made of.

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The operating point of a design written in a file of its own.
pub struct OperatingPoint;

impl OperatingPoint {
    /// Asserts that the operating point of `source`, top `Top`, has each node of `expected` at its voltage.
    pub fn assert_nodes(source: &str, expected: &[(&str, f64)]) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("compound_assignment.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let print = expected.iter().map(|(node, _)| (*node).to_string()).collect();
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{source}: {f}"));
        assert_eq!(table.rows.len(), expected.len(), "{table:?}");
        for (row, (node, voltage)) in table.rows.iter().zip(expected) {
            match &row[1] {
                TableCell::Real(value) => assert!((value - voltage).abs() < 1e-12, "{node} is {voltage}, found {value}"),
                other => panic!("{node}: {other:?}"),
            }
        }
    }
}

/// The right side of each assignment writes what the left side reads:
/// - `w[0]`, `f(0.7)`: the old 0.7, plus the right side 0.7 * 3 = 2.1: 2.8;
/// - `h(7)`: the old 7, plus the right side 7 * 3 = 21: 28;
/// - `g(1)`: the old `y[0] = 1` at the old `i = 0`, plus 5, stored in `y[0]`: `y = [6, 10]`, 6 * 100 + 10 = 610;
/// - `c(0.7)`, a plain local: 0.7 + 2.1 = 2.8.
#[test]
fn a_compound_assignment_reads_its_place_before_its_right_side() {
    let source = "fn f(q: f64) -> f64 { let y = [q, 1.0]; y[0] += { y[0] *= 3.0; y[0] }; y[0] }
fn h(n: i32) -> i32 { let y = [n, 1]; let i = 0; y[i] += { y[0] *= 3; y[0] }; y[0] }
fn g(n: i32) -> i32 { let y = [n, 10]; let i = 0; y[i] += { i = 1; 5 }; y[0] * 100 + y[1] }
fn c(q: f64) -> f64 { let y = q; y += { y *= 3.0; y }; y }
const ELEMENT: f64 = f(0.7);
const MOVED: i32 = g(1);
const LOCAL: f64 = c(0.7);
module Src(a: Electrical) { dc: f64 = 0.7; }
analog for Src { v(a) +> dc; }
module M(a: Electrical, p: Electrical, q: Electrical, r: Electrical, s: Electrical, t: Electrical, u: Electrical, z: Electrical) { seven: i32 = 7; one: i32 = 1; }
analog for M {
    let w = [v(a), 1.0];
    w[0] += { w[0] *= 3.0; w[0] };
    v(p) +> w[0];
    v(q) +> f(v(a));
    v(r) +> h(seven) as f64;
    v(s) +> g(one) as f64;
    v(t) +> ELEMENT;
    v(u) +> MOVED as f64;
    v(z) +> LOCAL;
}
module Top() {
    signal a: Electrical; signal p: Electrical; signal q: Electrical; signal r: Electrical; signal s: Electrical;
    signal t: Electrical; signal u: Electrical; signal z: Electrical;
    let x = Src(a);
    let m = M(a, p, q, r, s, t, u, z);
}
";
    OperatingPoint::assert_nodes(source, &[("p", 2.8), ("q", 2.8), ("r", 28.0), ("s", 610.0), ("t", 2.8), ("u", 610.0), ("z", 2.8)]);
}

/// An `x` nothing reads, written under `p1 > 1.0` and again in a loop, which can fault: both designs compile, and each
/// output is `v(a) v(b)` = 0.7 * 0.4 = 0.28.
#[test]
fn a_local_written_under_a_condition_and_in_a_loop_takes_the_params_of_the_condition() {
    let source = "module Src(a: Electrical) { dc: f64 = 0.7; }
analog for Src { v(a) +> dc; }
module Compound(a: Electrical, b: Electrical, o: Electrical) { p1: f64 = 2.0; n: i32 = 3; }
analog for Compound { let x = v(a); if p1 > 1.0 { x *= v(b); } for i in 0..n { x += 1.0; } v(o) +> v(a) * v(b); }
module Plain(a: Electrical, b: Electrical, o: Electrical) { p1: f64 = 2.0; n: i32 = 3; }
analog for Plain { let x = v(a); if p1 > 1.0 { x = v(b); } for i in 0..n { x = 1.0; } v(o) +> v(a) * v(b); }
module Top() {
    signal a: Electrical; signal b: Electrical; signal c: Electrical; signal p: Electrical;
    let s = Src(a);
    let t = Src(b) { dc: 0.4 };
    let m = Compound(a, b, c);
    let k = Plain(a, b, p);
}
";
    OperatingPoint::assert_nodes(source, &[("c", 0.28), ("p", 0.28)]);
}
