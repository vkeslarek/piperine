//! A type of the author named as the generated code names something of its own compiles and runs: a type parameter (`S`), a
//! prelude trait (`Default`), a primitive type of Rust (`usize`, `u64`), the device type of its own module (`MyGain` in
//! `my_gain`), a module of the library (`load`, of `Load`) and the struct of a fused unit (`FusedUnit`).

use crate::compound_assignment::OperatingPoint;

/// With 0.7 V on `a`: every node is 0.7 * 1.0 = 0.7, but `p`, whose params give 0.7 * 2.0 * 1.0 = 1.4.
#[test]
fn a_type_may_be_named_as_the_generated_code_names_its_own_items() {
    let source = "struct S { u: f64, w: f64 }
struct Default { u: f64, w: f64 }
struct usize { u: f64 }
struct u64 { u: f64 }
struct MyGain { u: f64 }
struct load { u: f64 }
struct FusedUnit { u: f64 }
fn g(q: f64) -> f64 { let y = S { u: q, w: 1.0 }; y.u * y.w }
fn h(q: f64) -> f64 { let y = Default { u: q, w: 1.0 }; y.u * y.w }
fn k(q: f64) -> f64 { let y = load { u: q }; let z = FusedUnit { u: y.u }; z.u }
module Src(a: Electrical) { dc: f64 = 0.7; }
analog for Src { v(a) +> dc; }
module my_gain(a: Electrical, o: Electrical) { s: S = S { u: 1.0, w: 1.0 }; }
analog for my_gain { let y = MyGain { u: v(a) }; v(o) +> y.u * s.u; }
module Load(a: Electrical, o: Electrical, d: Electrical, t: Electrical) { }
analog for Load { v(o) +> g(v(a)); v(d) +> h(v(a)); v(t) +> k(v(a)); }
module Gain(a: Electrical, p: Electrical) { m: usize = usize { u: 2.0 }; n: u64 = u64 { u: 1.0 }; }
analog for Gain { v(p) +> v(a) * m.u * n.u; }
module Top() {
    signal a: Electrical; signal o: Electrical; signal d: Electrical; signal t: Electrical; signal p: Electrical;
    signal e: Electrical;
    let x = Src(a);
    let c = my_gain(a, e);
    let l = Load(a, o, d, t);
    let w = Gain(a, p);
}
";
    OperatingPoint::assert_nodes(source, &[("e", 0.7), ("o", 0.7), ("d", 0.7), ("t", 0.7), ("p", 1.4)]);
}
