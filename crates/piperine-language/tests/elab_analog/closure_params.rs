//! Scope: a param of closure type called in the `analog` block with probes of the device's ports.
//! The values these designs give are held by the `session` target of `piperine-api`.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// A device that contributes `of` (a use of its param `f`) between `o` and ground, placed with `closure`.
struct ClosureDevice;

impl ClosureDevice {
    fn source(of: &str, closure: &str) -> String {
        format!(
            "module Dev<F: Fn(f64) -> f64>(o: Electrical, c: Electrical) {{ f: F; }}\nanalog<F> for Dev<F> {{ i(o) +> {of}; }}\n\
             module Load(p: Electrical) {{}}\nanalog for Load {{ i(p) +> v(p); }}\n\
             module Top() {{ k: f64 = 2.0; signal c: Electrical; signal o: Electrical; let d = Dev(o, c) {{ f: {closure} }}; let r = Load(o); }}\n"
        )
    }
}

#[test]
fn elab12_ac1_module_calls_param_closure_type_analog_ports() {
    SourceElaboration::ir(&ClosureDevice::source("f(v(c))", "|x: f64| k * x * x"), "Top");
}

#[test]
fn elab12_ac2_ddx_f_v_a_v_a_closure_param() {
    SourceElaboration::ir(&ClosureDevice::source("ddx(f(v(c)), v(c))", "|x: f64| k * x * x"), "Top");
}

#[test]
fn elab12_ac5_module_placed_body_closure_e0350() {
    let found = SourceElaboration::run(&ClosureDevice::source("f(v(c))", "|x: f64| { let inner = Load(o); x }"), "Top").expect_err("a placement in a closure");
    assert_eq!(SourceElaboration::codes(&found), ["E0350"]);
}

#[test]
fn a_param_holds_a_closure_over_nodes_a_function_a_choice_or_the_one_it_was_given() {
    let items = "module Scaled<F: Fn(Electrical, Electrical) -> f64>(o: Electrical, a: Electrical, b: Electrical) { f: F; }\n\
        analog<F> for Scaled<F> { i(o) +> f(a, b); }\n\
        module Outer<G: Fn(Electrical, Electrical) -> f64>(o: Electrical, a: Electrical) { g: G; let d = Scaled(o, a, gnd) { f: g }; }\n\
        fn sense(p: Electrical, n: Electrical) -> f64 { 3.0 * v(p, n) }\n";
    for placed in [
        "Scaled(o, a, gnd) { f: |p: Electrical, n: Electrical| k * v(p, n) }",
        "Scaled(o, a, gnd) { f: |p: Electrical, _: Electrical| k * v(p) }",
        "Scaled(o, a, gnd) { f: |p, _| k * v(p) }",
        "Scaled(o, a, gnd) { f: sense }",
        "Scaled(o, a, gnd) { f: if wide { |p: Electrical, n: Electrical| k * v(p, n) } else { |p: Electrical, n: Electrical| v(n, p) } }",
        "Scaled(o, a, gnd) { f: law }",
        "Outer(o, a) { g: |p: Electrical, n: Electrical| k * v(p, n) }",
    ] {
        let source = format!(
            "{items}module Top() {{ k: f64 = 2.0; wide: bool = true; signal a: Electrical; signal o: Electrical;\n\
             let law = |p: Electrical, n: Electrical| k * v(p, n); let d = {placed}; }}\n"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        let top = ir.top().body();
        let k = top.params().iter().find(|param| param.name == "k").expect("`k` is a param of `Top`");
        assert!(!k.is_structural(), "{placed}: a captured param stays settable");
    }
}
