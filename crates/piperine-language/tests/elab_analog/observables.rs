//! Scope: the named `let`s of a body in the IR the elaborator builds: a top-level `let` of an
//! `analog` block is listed, one of a nested block is not, an `analog` `let` that shadows a param is
//! listed under `analog.<name>` alone, a name bound twice is listed once, and a `let` of any type with `Repr` is listed (a closure is not). Each source is a module `M` placed by `Top`.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests.
struct Sources;

impl Sources {
    /// The design `M` placed once, with a param `k`, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("module M(a: Electrical, o: Electrical) {{ k: f64 = 2.0; }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}")
    }

    /// The host names of the observables of the body `M` of the design whose `analog` block is `body`.
    fn listed(body: &str) -> Vec<String> {
        let ir = SourceElaboration::ir(&Self::design(body), "Top");
        let body = ir.bodies().find(|b| b.name().starts_with("M")).expect("the body M");
        body.observables().iter().map(|observable| observable.host_name()).collect()
    }
}

#[test]
fn a_top_level_let_of_the_analog_block_is_listed() {
    assert_eq!(Sources::listed("let id = v(a, gnd) * 2.0; v(o, gnd) +> id;"), vec!["id".to_string()]);
}

#[test]
fn a_let_of_a_nested_block_is_not_listed() {
    assert_eq!(Sources::listed("let id = v(a, gnd); if k > 0.0 { let inner = id * 2.0; v(o, gnd) +> inner; }"), vec!["id".to_string()]);
}

#[test]
fn an_analog_let_that_shadows_a_param_is_not_listed_and_a_name_bound_twice_is_listed_once() {
    // re-pinned by SM-24 (the coordinator's ruling of 2026-12-22): the shadowing `k` is listed, under `analog.k` alone, so `k`
    // still names the param
    assert_eq!(Sources::listed("let k = k * 2.0; let x = 1.0; let x = x + v(a, gnd); v(o, gnd) +> x * k;"), vec!["analog.k".to_string(), "x".to_string()]);
}

#[test]
fn a_let_of_the_module_body_is_listed_before_the_analog_lets() {
    let source = "module M(a: Electrical, o: Electrical) { k: f64 = 2.0; let half = k / 2.0; }\nanalog for M { let half = 1.0; let id = v(a, gnd); v(o, gnd) +> id * half; }\nmodule Top() { signal a: Electrical; signal o: Electrical; let m = M { }(a, o); }";
    let ir = SourceElaboration::ir(source, "Top");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    let names: Vec<(String, piperine_ir::ObservableScope)> = body.observables().iter().map(|observable| (observable.host_name(), observable.scope)).collect();
    // re-pinned by SM-24: the `analog` `half` that shadows the body's is listed under `analog.half`
    let listed = [("half", piperine_ir::ObservableScope::Body), ("analog.half", piperine_ir::ObservableScope::Analog), ("id", piperine_ir::ObservableScope::Analog)];
    assert_eq!(names, listed.map(|(name, scope)| (name.to_string(), scope)).to_vec());
}

#[test]
fn a_let_of_any_type_with_repr_is_listed_and_one_with_none_is_not() {
    let source = "#[derive(Repr, PartialEq)]\nstruct Pt { x: f64, n: i32 }\nmodule M(a: Electrical, o: Electrical) { k: f64 = 2.0; let pair = (k, true); }\nanalog for M { let up = v(a, gnd) > 1.0; let n: i32 = 3; let pt = Pt { x: v(a, gnd), n: 1 }; let arr = [k, v(a, gnd)]; let f = |x: f64| x * k; v(o, gnd) +> f(v(a, gnd)); }\nmodule Top() { signal a: Electrical; signal o: Electrical; let m = M { }(a, o); }";
    let ir = SourceElaboration::ir(source, "Top");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    let names: Vec<String> = body.observables().iter().map(|observable| observable.name.clone()).collect();
    assert_eq!(names, ["pair", "up", "n", "pt", "arr"].map(String::from).to_vec(), "a closure `f` has no `Repr`");
}
