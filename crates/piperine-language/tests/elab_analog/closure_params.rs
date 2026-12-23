//! Scope: a param of closure type called in the `analog` block with probes of the device's ports (ELAB-12 AC 1, 2 and 5).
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
