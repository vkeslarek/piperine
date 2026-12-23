//! Scope: the params a placement binds, elaborated (part III §8.1.16): an array param bound from a value that reads a param or a
//! body `let` of the placer is fixed at stage `param`; and what a param nothing binds holds (§8.1.17). Each test states the rule it
//! proves.

use piperine_ir::{Ir, IrReal, TypeConstant};
use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language::pom::Design;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// Sources whose placer binds an array param with a value that reads its own params.
struct BoundParamSources;

impl BoundParamSources {
    /// The natures and the module every source places: `den` is an array param read by the analog block.
    const HEAD: &'static str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\nmodule Filter(p: E, n: E) { den: [f64; 2]; }\nanalog for Filter { i(p, n) +> v(p, n) * den[1] + den[0]; }\n";

    /// `top` after the head.
    fn source(top: &str) -> String {
        format!("{}{top}", Self::HEAD)
    }
}

#[test]
fn sm04_ac1_placement_binds_array_param_value_reads_param() {
    // SM-04 AC 1: `den: [1.0, r * c]` reads two params of the placer; the value is fixed at stage `param`, folded per placement
    let from_params = BoundParamSources::source("module Top() { r: f64 = 2.0; c: f64 = 3.0; signal a: E; let f = Filter(a, gnd) { den: [1.0, r * c] }; }");
    let printed = SourceElaboration::ir(&from_params, "Top").print_structural();
    assert!(printed.contains("[1.0, 6.0]"), "the array holds r * c folded:\n{printed}");
    // a body `let` of the placer is read the same way
    let from_let = BoundParamSources::source("module Top() { r: f64 = 2.0; signal a: E; let c = r * 4.0; let f = Filter(a, gnd) { den: [1.0, c] }; }");
    let printed = SourceElaboration::ir(&from_let, "Top").print_structural();
    assert!(printed.contains("[1.0, 8.0]"), "the array holds the body let folded:\n{printed}");
}

#[test]
fn sm06_ac1_module_const_generic_n_declares_c_f64() {
    // SM-06 AC 1: `c: [f64; N * (N + 1) / 2]` placed at `N = 3` with six values elaborates, the param holding the six values
    let source = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
                  module Tri<const N: usize>(p: E, n: E) { c: [f64; N * (N + 1) / 2]; }\n\
                  analog<N> for Tri<N> { i(p, n) +> v(p, n) * c[5] + c[0]; }\n\
                  module Top() { signal a: E; let t = Tri::<3>(a, gnd) { c: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] }; }\n";
    let printed = SourceElaboration::ir(source, "Top").print_structural();
    assert!(printed.contains("[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]"), "the six values are the param:\n{printed}");
}

/// The values the params of an instance hold.
struct BoundValue;

impl BoundValue {
    /// The value of the first param of the instance at `path`.
    fn first(ir: &Ir, path: &str) -> TypeConstant {
        *ir.instance_at(path).unwrap_or_else(|| panic!("no instance `{path}`")).param(0).expect("the instance has a param")
    }

    /// The variant and the parts of the composite value of the first param of the instance at `path`.
    fn first_parts(ir: &Ir, path: &str) -> (Option<u32>, Vec<TypeConstant>) {
        match BoundValue::first(ir, path) {
            TypeConstant::Aggregate(id) => (ir.aggregate(id).variant, ir.aggregate(id).parts.clone()),
            other => panic!("a composite value, found {other:?}"),
        }
    }

    fn real(value: f64) -> TypeConstant {
        TypeConstant::Real(IrReal::new(value))
    }
}

#[test]
fn own02_ac9_param_has_no_default_nothing_binds_report() {
    // §8.1.17: a param with no default is required, at a placement and at the top, which no placement binds
    for (source, param) in [("module Leaf() { r: f64; }\nmodule Top() { let l = Leaf(); }", "`r`"), ("module Top() { g: f64; }", "`g`"), ("module Top() { n: u8; on_: bool = false; }", "`n`")] {
        let found = ElaborationRefusals::of(source);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0319"], "{source}\n{found:?}");
        assert!(found[0].1.contains(param), "{}", found[0].1);
    }
    // a param whose type implements `Omittable` is its `omitted()`: `None` for `T?` and `Option<T>`, the model's value for its own type
    let source = "pub struct Width(f64);\nimpl Omittable for Width { fn omitted() -> Width { Width(2.0) } }\n\
                  module Short() { t: f64?; }\nmodule Long() { t: Option<f64>; }\nmodule Own() { w: Width; }\n\
                  module Top() { let short = Short(); let long = Long(); let own = Own(); let given = Own() { w: Width(3.0) }; }";
    let ir = SourceElaboration::ir(source, "Top");
    assert_eq!(BoundValue::first_parts(&ir, "Top.short"), (Some(0), Vec::new()));
    assert_eq!(BoundValue::first_parts(&ir, "Top.long"), (Some(0), Vec::new()));
    assert_eq!(BoundValue::first_parts(&ir, "Top.own"), (None, vec![BoundValue::real(2.0)]));
    assert_eq!(BoundValue::first_parts(&ir, "Top.given"), (None, vec![BoundValue::real(3.0)]));
}

#[test]
fn the_host_binds_a_required_param_of_the_top() {
    // §8.1.17: "for the top module the host binds it", a number read as the param's type reads it
    for (param, given, value) in [("g: f64", 5.0, BoundValue::real(5.0)), ("n: u8", 3.0, TypeConstant::Integer(3)), ("on_: bool", 1.0, TypeConstant::Bool(true))] {
        let design = Design::builder().source("top.msl", &format!("module Top() {{ {param}; }}")).build();
        let name = param.split(':').next().unwrap_or(param);
        let ir = Elaborator::new(&design).run_with("Top", &StructuralOverrides::new(&[(format!("Top.{name}"), given)])).unwrap_or_else(|found| panic!("{param}: {found:?}"));
        assert_eq!(BoundValue::first(&ir, "Top"), value, "{param}");
    }
    // a value the type does not hold is `E0802`, never rounded into one
    let design = Design::builder().source("top.msl", "module Top() { n: u8; }").build();
    let refused = Elaborator::new(&design).run_with("Top", &StructuralOverrides::new(&[("Top.n".to_string(), 2.5)])).expect_err("2.5 is no `u8`");
    assert!(refused.iter().any(|found| found.diagnostic.code.as_ref() == "E0802"), "{refused:?}");
}

#[test]
fn chk01_ac5_param_fails_where_elaboration_report_e0317() {
    // CHK-01 AC 5: a param whose `where` is false for what a placement gives it, for its default, or for the params it reads
    let head = "module Held() { low: f64 = 1.0; r: f64 = 2.0 where r > low; }\n";
    for (placement, value) in [("Held() { r: 0.5 }", "0.5"), ("Held() { low: 3.0 }", "2.0")] {
        let source = format!("{head}module Top() {{ let h = {placement}; }}");
        let found = SourceElaboration::run(&source, "Top").expect_err("the `where` is false");
        assert_eq!(SourceElaboration::codes(&found), ["E0317"], "{source}");
        assert_eq!(found[0].diagnostic.message, format!("the `where` of the param `Top.h.r` is false for the value {value}"), "{source}");
    }
    SourceElaboration::ir(&format!("{head}module Top() {{ let h = Held() {{ r: 3.5 }}; }}"), "Top");
    // the top's own default
    let found = SourceElaboration::run("module Top() { r: f64 = -1.0 where r > 0.0; }", "Top").expect_err("the `where` is false");
    assert_eq!(SourceElaboration::codes(&found), ["E0317"]);
    assert_eq!(found[0].diagnostic.message, "the `where` of the param `Top.r` is false for the value -1.0");
}
