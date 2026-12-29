//! Scope: the content stage of a closure bound to a param: a probe of its own parameters is
//! read at the stage of the argument of each call, a probe or a read it captured makes the closure too late to be a param.

use piperine_language_fixtures::checked::CheckedSource;

/// A device that takes `f` over two nodes, or over a number, and calls it over its own ports.
struct ClosureDevice;

impl ClosureDevice {
    /// The source with the device over nodes, `closure` bound at its placement.
    fn over_nodes(closure: &str) -> String {
        format!(
            "module Dev<F: Fn(Electrical, Electrical) -> f64>(o: Electrical, a: Electrical, b: Electrical) {{ f: F; }}\nanalog<F> for Dev<F> {{ v(o) +> f(a, b); }}\n\
             module Top() {{ k: f64 = 2.0; signal o: Electrical; signal a: Electrical; signal b: Electrical; let d = Dev(o, a, b) {{ f: {closure} }}; }}\n"
        )
    }

    /// The codes the check of `Top` of the source gives.
    fn codes(source: &str) -> Vec<String> {
        CheckedSource::standard_findings(source).into_iter().map(|(code, _)| code).collect()
    }
}

#[test]
fn elab13_ac1_closure_probes_own_parameters_bound_param_accept() {
    assert_eq!(ClosureDevice::codes(&ClosureDevice::over_nodes("|p: Electrical, n: Electrical| k * v(p, n)")), Vec::<String>::new());
}

#[test]
fn elab13_ac2_closure_probes_captured_node_e0321_now_e0323() {
    // `now()` is of stage `solve`, so it is the row's own `E0321`; `E0323` is the code of an `analysis`-stage read (Appendix B.2.1, row 8)
    assert_eq!(ClosureDevice::codes(&ClosureDevice::over_nodes("|p: Electrical, n: Electrical| v(a, n)")), ["E0321"]);
    assert_eq!(ClosureDevice::codes(&ClosureDevice::over_nodes("|p: Electrical, n: Electrical| v(p, n) + now()")), ["E0321"]);
}

#[test]
fn a_captured_node_read_through_a_function_or_a_closure_is_content() {
    // `sense` is a probe function, `twice` a function that calls one (§14.1)
    let items = "fn sense(p: Electrical, n: Electrical) -> f64 { v(p, n) }\nfn twice(p: Electrical) -> f64 { 2.0 * v(p) }\n";
    for (closure, codes) in [
        ("|p: Electrical, n: Electrical| k * sense(p, n)", Vec::new()),
        ("sense", Vec::new()),
        ("|p: Electrical, n: Electrical| sense(p, a)", vec!["E0321"]),
        ("|p: Electrical, n: Electrical| k * twice(p) + v(n)", Vec::new()),
        ("|p: Electrical, n: Electrical| twice(p) + twice(a)", vec!["E0321"]),
        ("|p: Electrical, n: Electrical| { let inner = |q: Electrical| v(q); inner(p) }", Vec::new()),
        ("|p: Electrical, n: Electrical| { let inner = |q: Electrical| v(q); inner(a) }", vec!["E0321"]),
        ("|p: Electrical, n: Electrical| { let q = p; v(q, n) }", Vec::new()),
    ] {
        assert_eq!(ClosureDevice::codes(&format!("{items}{}", ClosureDevice::over_nodes(closure))), codes, "{closure}");
    }
}

#[test]
fn elab12_ac4_bound_closure_probes_captured_node_reads_now() {
    assert_eq!(ClosureDevice::codes(&ClosureDevice::over_nodes("|p: Electrical, n: Electrical| v(b)")), ["E0321"]);
    assert_eq!(ClosureDevice::codes(&ClosureDevice::over_nodes("|p: Electrical, n: Electrical| temperature().unwrap_or(1.0)")), ["E0323"]);
}

#[test]
fn an_untyped_closure_bound_to_a_param_takes_its_parameters_from_the_bound() {
    // §1.4.4, §8.4.5: `{ law: |x, y| 2.0 * v(x, y) }`, as Part III writes it; a node it captured is content all the same
    for (closure, codes) in [
        ("|p, n| k * v(p, n)", Vec::new()),
        ("(|p, n| k * v(p, n))", Vec::new()),
        ("|p, n: Electrical| v(p, n)", Vec::new()),
        ("|p, n| v(a, n)", vec!["E0321"]),
        ("|p, n| 1.0", Vec::new()),
        ("|p| v(p)", vec!["E0180"]),
    ] {
        assert_eq!(ClosureDevice::codes(&ClosureDevice::over_nodes(closure)), codes, "{closure}");
    }
    // the bound's own type parameter is closed by the connections before the closure is typed
    let held = "module Held<T: Repr, F: Fn(T) -> f64>(in x: Bit<T>, o: Electrical) { f: F; }\nanalog<T, F> for Held<T, F> { v(o) +> 1.0; }\n\
                module Top() { signal x: Bit<u8> = 0; signal o: Electrical; let d = Held(x, o) { f: |level| if level > 2 { 1.0 } else { 0.0 } }; }\n";
    assert_eq!(ClosureDevice::codes(held), Vec::<String>::new());
}
