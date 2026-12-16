//! A call through a trait bound from source through `Session`, at the operating point and in a transient: the `impl` that
//! runs is the one whose trait arguments, types and constants, fit those the bound gives the trait (§3.7.6, §3.7.8, §3.8.10),
//! in a param the elaborator folds and in an analog body the IR calls.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The designs of the tests: `A<const N: usize, T>` with `impl A<2, u8> for S` giving 2.0 beside a second `impl` the test writes,
/// `g` calling `f` through `X: A<3, u8>` and `h` through `X: A<2, u8>`. The source on `a` drives `g` (a param the elaborator
/// folds) and the one on `b` drives `g + 10 h` (an analog body).
struct BoundDispatchDesign;

impl BoundDispatchDesign {
    /// The design whose second `impl` of `A` for `S` is `second`, with `prelude` written before it.
    fn with(prelude: &str, second: &str) -> String {
        Self::calling(prelude, second, "f")
    }

    /// The design whose second `impl` of `A` for `S` is `second`, with `prelude` written before it, where `g` and `h` call the
    /// method `called` through their bounds: `f`, or the default method `d` of `A`, which returns `self.f() + 100.0`.
    fn calling(prelude: &str, second: &str, called: &str) -> String {
        format!(
            "trait A<const N: usize, T> {{ fn f(self) -> f64; fn d(self) -> f64 {{ self.f() + 100.0 }} }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{prelude}\nimpl A<2, u8> for S {{ fn f(self) -> f64 {{ 2.0 }} }}\n{second}\n\
             fn g<X: A<3, u8>>(x: X) -> f64 {{ x.{called}() }}\nfn h<X: A<2, u8>>(x: X) -> f64 {{ x.{called}() }}\n\
             pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             pub module Body(p: Electrical, n: Electrical) {{}}\nanalog for Body {{ v(p, n) +> g(S {{ a: 0.0 }}) + 10.0 * h(S {{ a: 0.0 }}); }}\n\
             module Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: g(S {{ a: 0.0 }}) }};\n    let b1 = Body(b, gnd);\n}}\n"
        )
    }

    /// The table of `analysis` (`op`, or a 1 us transient) of `design`, printing `a` and `b`.
    fn run(design: &str, analysis: &str) -> Table {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("dispatch.msl");
        std::fs::write(&file, design).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let stop = (analysis == "transient").then_some(1e-6);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), stop, print: vec!["a".into(), "b".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The design of `impl A<u8> for W<2>` giving 2.0 and `impl A<u8> for W<3>` giving 3.0, `g` and `h` calling `f` through
    /// `X: A<u8>` on a `W<3>` and a `W<2>`: `a` is `g`, `b` is `g + 10 h`.
    fn by_self_type() -> String {
        "trait A<T> { fn f(self) -> f64; }\nstruct W<const M: usize> { a: f64 }\n\
         impl A<u8> for W<2> { fn f(self) -> f64 { 2.0 } }\nimpl A<u8> for W<3> { fn f(self) -> f64 { 3.0 } }\n\
         fn w2() -> W<2> { W { a: 0.0 } }\nfn w3() -> W<3> { W { a: 0.0 } }\n\
         fn g<X: A<u8>>(x: X) -> f64 { x.f() }\nfn h<X: A<u8>>(x: X) -> f64 { x.f() }\n\
         pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
         pub module Body(p: Electrical, n: Electrical) {}\nanalog for Body { v(p, n) +> g(w3()) + 10.0 * h(w2()); }\n\
         module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) { dc: g(w3()) };\n    let b1 = Body(b, gnd);\n}\n"
            .to_string()
    }

    /// Asserts that `g` gives 3.0 and `h` 2.0: `a` is 3 V and `b` is 3 + 10 * 2 = 23 V, at the operating point and at the end of
    /// a transient.
    fn assert_three_and_two(design: &str) {
        Self::assert_values(design, 3.0, 23.0);
    }

    /// Asserts that `a` is `a_volts` and `b` is `b_volts`, at the operating point and at the end of a transient.
    fn assert_values(design: &str, a_volts: f64, b_volts: f64) {
        let operating_point = Self::run(design, "op");
        let real = |cell: &TableCell| match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        };
        let row = |name: &str| operating_point.rows.iter().find(|row| row[0] == TableCell::Text(name.into())).map(|row| real(&row[1])).unwrap_or_else(|| panic!("no row {name} in {operating_point:?}"));
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(a)", Coordinate::OperatingPoint), a_volts, row("Top.a"));
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(b)", Coordinate::OperatingPoint), b_volts, row("Top.b"));
        let transient = Self::run(design, "transient");
        let last = transient.rows.last().unwrap_or_else(|| panic!("no row in {transient:?}"));
        let time = real(&last[0]);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(a)", Coordinate::Time(time)), a_volts, real(&last[1]));
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(b)", Coordinate::Time(time)), b_volts, real(&last[2]));
    }
}

/// `impl A<2, u8> for S` and `impl A<3, u8> for S` are two instances of `A` (§3.8.10): `g` through `A<3, u8>` runs the second.
#[test]
fn a_call_through_a_bound_runs_the_impl_whose_constant_arguments_fit_it() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::with("", "impl A<3, u8> for S { fn f(self) -> f64 { 3.0 } }"));
}

/// `impl<T> A<3, T> for S` meets `A<3, u8>` with `T = u8`, and `impl A<2, u8>` written first does not: `g` runs the
/// generic `impl` (it ran `impl A<2, u8>` and gave 2.0 before).
#[test]
fn a_call_through_a_bound_runs_the_impl_whose_free_parameter_takes_the_bound_argument() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::with("", "impl<T> A<3, T> for S { fn f(self) -> f64 { 3.0 } }"));
}

/// A `const` item written as a const argument of an `impl` is its value: `impl A<K, u8>` with `K = 3` is `A<3, u8>`.
#[test]
fn a_call_through_a_bound_reads_a_const_item_of_an_impl_header_as_its_value() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::with("const K: usize = 3;", "impl A<K, u8> for S { fn f(self) -> f64 { 3.0 } }"));
}

/// A default method of `A` calling `self.f()` runs for the `impl` the bound chose, with the trait's own parameters that `impl`'s
/// arguments (`Self: A<N, T>` in the body, §3.7.8): through `A<3, u8>` it gives 3 + 100 and through `A<2, u8>` 2 + 100, so `a`
/// is 103 V and `b` is 103 + 10 * 102 = 1123 V.
#[test]
fn a_default_method_runs_the_impl_of_its_bound() {
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::calling("", "impl A<3, u8> for S { fn f(self) -> f64 { 3.0 } }", "d"), 103.0, 1123.0);
}

/// `impl A<u8> for W<2>` and `impl A<u8> for W<3>` give two types the trait (§3.7.6): a call through `X: A<u8>` runs the `impl`
/// whose self type fits the receiver, 3.0 on a `W<3>` and 2.0 on a `W<2>`.
#[test]
fn a_call_through_a_bound_runs_the_impl_whose_self_type_fits_the_receiver() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::by_self_type());
}
