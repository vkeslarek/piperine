//! Scope: the lowering of the functions over a carrier (Part IV §14 rule 3a): the site each gives is of the carrier's branch, one
//! for every read of it, wherever the call is written; the tolerance of a state is that of the carrier's nature.

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The designs of the tests: a module `M` over the nodes `a` and `o`, placed once by `Top`.
struct Histories;

impl Histories {
    /// The design whose `M` has the items `items` and the `analog` block `block`, after the declarations `before`.
    fn design(before: &str, items: &str, block: &str) -> Ir {
        let source = format!(
            "{before}\nmodule M(a: Electrical, o: Electrical) {{ c: f64 = 1p; {items} }}\nanalog for M {{ {block} }}\n\
             module Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}"
        );
        SourceElaboration::ir(&source, "Top")
    }

    /// The states of the derivative sites of `M` as printed, one per site.
    fn derivative_states(ir: &Ir) -> Vec<String> {
        let text = ir.print_structural();
        text.lines().filter(|line| line.trim_start().starts_with("derivative D")).map(|line| line.split(" state ").nth(1).expect("a state").to_string()).collect()
    }

    /// The tolerances of the whole `ddt` addends of `M`, in order.
    fn whole_tolerances(ir: &Ir) -> Vec<Option<f64>> {
        let body = ir.bodies().find(|body| body.name() == "M").expect("the body M");
        body.whole_derivatives().iter().map(|whole| whole.abstol.map(|tolerance| tolerance.get())).collect()
    }
}

#[test]
fn hist01_ac3_fn_closure_receives_carrier_calls_ddt() {
    // the call of a function, or of a closure, that receives a carrier reads the site the call written in its place reads
    let written = Histories::design("", "", "i(o, gnd) +> c * ddt(a);");
    let function = Histories::design("fn rate_of<N: Continuous>(n: N) -> f64 { ddt(n) }", "", "i(o, gnd) +> c * rate_of(a);");
    let closure = Histories::design("", "", "let rate_of = |n: Electrical| ddt(n); i(o, gnd) +> c * rate_of(a);");
    for (form, ir) in [("written", &written), ("a fn", &function), ("a closure", &closure)] {
        assert_eq!(Histories::derivative_states(ir), ["probe(a, gnd) abstol 1e-6"], "{form}");
    }
    // a call places nothing: `Top` holds `M` and no other instance
    assert_eq!(function.instances().count(), written.instances().count());
}

#[test]
fn hist01_ac4_two_reads_ddt_q_one_history() {
    // two reads in one block, in a function and in a module-body `let` are one site of the branch
    let ir = Histories::design("fn rate_of(n: Electrical) -> f64 { ddt(n) }", "let slope = ddt(a);", "i(o, gnd) +> 2.0 * ddt(a) + v(o) * ddt(a) + 3.0 * rate_of(a) + 4.0 * slope;");
    assert_eq!(Histories::derivative_states(&ir).len(), 1, "{ir}");
    let ir = Histories::design("", "signal q: Charge;", "charge(q) +> c * v(a, o); i(a, o) +> 2.0 * ddt(q) + v(o) * ddt(q);");
    assert_eq!(Histories::derivative_states(&ir), ["(c * probe(a, o))"], "the state is the expression of the explicit node, with the tolerance of the session");
    // another branch is another history
    let ir = Histories::design("", "", "i(o, gnd) +> 2.0 * ddt(a) + 3.0 * ddt(a, o);");
    assert_eq!(Histories::derivative_states(&ir).len(), 2);
    // `last_accepted` keeps one value for the branch
    let ir = Histories::design("", "", "i(o, gnd) +> c * (last_accepted(a).unwrap_or(0.0) + last_accepted(a, gnd).unwrap_or(1.0));");
    assert_eq!(ir.bodies().find(|body| body.name() == "M").expect("the body M").last_accepted().len(), 1);
}

#[test]
fn hist01_ac5_truncation_abstol_nature_no_tolerance_argument() {
    // `Charge` declares the default of the session's `chgtol`, which stays the option; every other nature gives its own `ABSTOL`
    let fine = "nature Fine; impl Potential<Coulomb> for Fine { const UNITS: str = \"C\"; const ABSTOL: f64 = 1e-18; }";
    let charge = Histories::design("", "signal q: Charge;", "charge(q) +> c * v(a, o); i(a, o) +> ddt(q);");
    assert_eq!(Histories::whole_tolerances(&charge), [None]);
    let own = Histories::design(fine, "signal q: Fine;", "charge(q) +> c * v(a, o); i(a, o) +> ddt(q);");
    assert_eq!(Histories::whole_tolerances(&own), [Some(1e-18)]);
    let node = Histories::design("", "", "i(a, o) +> ddt(a, o);");
    assert_eq!(Histories::whole_tolerances(&node), [Some(1e-6)], "the potential of an electrical branch");
    let site = Histories::design(fine, "signal q: Fine;", "charge(q) +> c * v(a, o); i(a, o) +> 2.0 * ddt(q);");
    assert_eq!(Histories::derivative_states(&site), ["(c * probe(a, o)) abstol 1e-18"]);
}
