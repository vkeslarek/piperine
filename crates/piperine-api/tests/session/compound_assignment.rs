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

/// Each index moves `n`, so a second run of it names another element or none:
/// - `scaled()`: the element `[1][2]` is 6 * 3 = 18 and `n` is 2: 18 + 100 * 2 = 218;
/// - `set()`, a plain assignment: the element `[1][2]` is 9 and `n` is 2: 209;
/// - `named([1, 2, 3], 0, 2)`, whose params have the names the printed code could give its own locals: `[3, 2, 3]`, 323.
#[test]
fn each_index_of_an_assigned_place_runs_once() {
    let source = "fn scaled() -> f64 { let n = 0u8; let b = [[1u8, 2u8, 3u8], [4u8, 5u8, 6u8]]; b[{ n = n + 1; n }][{ n = n + 1; n }] *= 3; (b[1][2] as f64) + 100.0 * (n as f64) }
fn set() -> f64 { let n = 0u8; let b = [[1u8, 2u8, 3u8], [4u8, 5u8, 6u8]]; b[{ n = n + 1; n }][{ n = n + 1; n }] = 9; (b[1][2] as f64) + 100.0 * (n as f64) }
fn named(a: [u8; 3], operand: u8, before: u8) -> f64 { let at0 = a; at0[operand] += before; (at0[0] as f64) + 10.0 * (at0[1] as f64) + 100.0 * (at0[2] as f64) }
const SCALED: f64 = scaled();
const SET: f64 = set();
module M(a: Electrical, b: Electrical, c: Electrical, d: Electrical, e: Electrical) { }
analog for M { v(a) +> scaled(); v(b) +> set(); v(c) +> SCALED; v(d) +> SET; v(e) +> named([1, 2, 3], 0, 2); }
module Top() { signal a: Electrical; signal b: Electrical; signal c: Electrical; signal d: Electrical; signal e: Electrical; let m = M(a, b, c, d, e); }
";
    OperatingPoint::assert_nodes(source, &[("a", 218.0), ("b", 209.0), ("c", 218.0), ("d", 209.0), ("e", 323.0)]);
}

/// The right side moves the index `i` from 0 to 1, and the element 0 is the one written:
/// - in the reaction, `[1 + 5, 10]`: 610;
/// - under a written `impl Add`, `10 x + rhs.x`: `[1 * 10 + 5, 2]`, 1502, in a run and in a const.
#[test]
fn a_right_side_that_moves_the_index_leaves_the_element_assigned() {
    let source = "struct P { x: f64 }
impl Add for P { fn add(self, rhs: P) -> P { P { x: self.x * 10.0 + rhs.x } } }
fn written(q: f64) -> f64 { let y = [P { x: q }, P { x: 2.0 }]; let i = 0; y[i] += { i = 1; P { x: 5.0 } }; y[0].x * 100.0 + y[1].x }
const WRITTEN: f64 = written(1.0);
module M(a: Electrical, b: Electrical, c: Electrical) { one: f64 = 1.0; signal s: Bit<u16> = 0; }
digital for M { on init() { let y = [1u16, 10u16]; let i = 0; y[i] += { i = 1; 5 }; s <- y[0] * 100 + y[1]; } }
analog for M { v(a) +> s as f64; v(b) +> written(one); v(c) +> WRITTEN; }
module Top() { signal a: Electrical; signal b: Electrical; signal c: Electrical; let m = M(a, b, c); }
";
    OperatingPoint::assert_nodes(source, &[("a", 610.0), ("b", 1502.0), ("c", 1502.0)]);
}

/// The derivative of an `op=` whose operands write what it reads (§1.5.12, §1.5.18), written in the `analog` block and in a `fn`: at
/// `v(a)` = 1.3, `z[0]` is `v(a) * 2 v(a)`, with the derivative `4 v(a)` = 5.2, and `y` is `v(a) + 3 v(a)`, with the derivative 4.
#[test]
fn the_derivative_of_a_compound_assignment_reads_its_operands_in_order() {
    let source = "module Src(a: Electrical) { dc: f64 = 1.3; }
analog for Src { v(a) +> dc; }
fn f(q: f64) -> f64 { let z = [q, 1.0]; let m = q; z[{ m = 2.0 * q; 0 }] *= m; z[0] }
fn c(q: f64) -> f64 { let y = q; y += { y *= 3.0; y }; y }
module M(a: Electrical, p: Electrical, q: Electrical, r: Electrical, s: Electrical, t: Electrical) { k: f64 = 2.0; }
analog for M {
    let z = [v(a), 1.0];
    let m = v(a);
    if k > 1.0 { z[{ m = 2.0 * v(a); 0 }] *= m; }
    v(p) +> z[0];
    v(q) +> ddx(z[0], v(a));
    v(r) +> ddx(f(v(a)), v(a));
    let y = v(a);
    if v(a) > 0.1 { y += { y *= 3.0; y }; }
    v(s) +> ddx(y, v(a));
    v(t) +> ddx(c(v(a)), v(a));
}
module Top() {
    signal a: Electrical; signal p: Electrical; signal q: Electrical; signal r: Electrical; signal s: Electrical; signal t: Electrical;
    let x = Src(a);
    let n = M(a, p, q, r, s, t);
}
";
    OperatingPoint::assert_nodes(source, &[("p", 3.38), ("q", 5.2), ("r", 5.2), ("s", 4.0), ("t", 4.0)]);
}
