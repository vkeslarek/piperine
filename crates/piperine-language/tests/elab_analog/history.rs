//! Scope: the lowering of the functions over a carrier (Part IV §14 rule 3a): the site each gives is of the carrier's branch, one
//! for every read of it, wherever the call is written; the tolerance of a state is that of the carrier's nature.

use piperine_ir::{Expression, Ir, HistoryOperator};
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

    /// The state of each derivative site of `M` as printed, with the tolerance it gives.
    fn derivative_states(ir: &Ir) -> Vec<String> {
        let text = ir.print_structural();
        let sites = text.lines().map(str::trim_start).filter(|line| line.starts_with("derivative"));
        sites.filter_map(|line| Some(line.split_once('(')?.1.rsplit_once(") \"")?.0.to_string())).collect()
    }

    /// Whether each derivative site of `M` rests at 0 in the analyses that read it nowhere, in the order of the sites.
    fn resting(ir: &Ir) -> Vec<bool> {
        let body = ir.bodies().find(|body| body.name() == "M").expect("the body M");
        body.history_sites().of(HistoryOperator::Derivative).iter().map(|site| matches!(ir.expression(site.input), Expression::If { otherwise, .. } if matches!(ir.expression(*otherwise), Expression::Real(value) if value.get() == 0.0))).collect()
    }

    /// What the events of the `cross`es of `M` watch, as printed, in order.
    fn crossings(ir: &Ir) -> Vec<String> {
        let text = ir.print_structural();
        text.lines().filter_map(|line| line.trim_start().strip_prefix("event E")).filter_map(|line| line.split_once(" cross ")).map(|(_, watched)| watched.to_string()).collect()
    }

    /// The potential the first `limit` site of `M` bounds, as printed.
    fn limited(ir: &Ir) -> String {
        let text = ir.print_structural();
        let (_, call) = text.split_once("limit L0 (").unwrap_or_else(|| panic!("no `limit` site: {text}"));
        call.split(", |").next().expect("a potential").to_string()
    }

    /// The codes of the design whose module `M` has the items `items` and the blocks `blocks`.
    fn codes(items: &str, blocks: &str) -> Vec<String> {
        let source = format!(
            "module M(a: Electrical, o: Electrical, in clk: Bit, out q: Bit) {{ {items} }}\n{blocks}\n\
             module Top() {{ signal a: Electrical; signal o: Electrical; signal clk: Bit = false; signal q: Bit; let m = M {{ }}(a, o, clk, q); }}"
        );
        SourceElaboration::run(&source, "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default()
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
        assert_eq!(Histories::derivative_states(ir), ["probe(a, gnd), 1e-6"], "{form}");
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
    assert_eq!(Histories::derivative_states(&ir), ["q"], "the state is the local that holds the explicit node (T777), with the tolerance of the session");
    assert!(ir.print_structural().contains("let q = (c * probe(a, o))"), "{ir}");
    // another branch is another history
    let ir = Histories::design("", "", "i(o, gnd) +> 2.0 * ddt(a) + 3.0 * ddt(a, o);");
    assert_eq!(Histories::derivative_states(&ir).len(), 2);
    // `last_accepted` keeps one value for the branch
    let ir = Histories::design("", "", "i(o, gnd) +> c * (last_accepted(a).unwrap_or(0.0) + last_accepted(a, gnd).unwrap_or(1.0));");
    assert_eq!(ir.bodies().find(|body| body.name() == "M").expect("the body M").history_sites().of(HistoryOperator::LastAccepted).len(), 1);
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
    assert_eq!(Histories::derivative_states(&site), ["q, 1e-18"]);
}

#[test]
fn hist01_ac6_cross_limit_over_carrier_ir_equals_main() {
    // the crossing of a branch is that of the difference of its potentials, one expression of the IR
    let crossing = |head: &str, items: &str, block: &str| Histories::crossings(&Histories::design(&format!("digital for M {{ on {head} {{ hit <- true; }} }}"), &format!("signal hit: Bit = false; {items}"), block));
    assert_eq!(crossing("cross(a, o)", "", ""), ["probe(a, o)"]);
    assert_eq!(crossing("cross(a)", "", ""), ["probe(a, gnd)"]);
    // of an explicit node it is that of its expression, written in the head or through a function
    let over = ("signal over: Tracked;", "potential(over) +> c * v(a, o);");
    assert_eq!(crossing("cross(over)", over.0, over.1), ["(c * probe(a, o))"]);
    let through = "fn crossed<N: Continuous>(n: N) -> Event { cross(n) }";
    let ir = Histories::design(&format!("{through}\ndigital for M {{ on crossed(over) {{ hit <- true; }} }}"), &format!("signal hit: Bit = false; {}", over.0), over.1);
    assert_eq!(Histories::crossings(&ir), ["(c * probe(a, o))"]);
    // the limit of a branch and of an explicit node, which the block holds in the local of its name (T777)
    assert_eq!(Histories::limited(&Histories::design("", "", "i(a, o) +> limit(a, |new, old| new, b: o);")), "probe(a, o)");
    let ir = Histories::design("", "signal vbe: Tracked;", "potential(vbe) +> c * v(a, o); i(a, o) +> limit(vbe, |new, old| new);");
    assert_eq!(Histories::limited(&ir), "vbe");
    let ir = Histories::design("fn bounded<N: Continuous>(n: N) -> f64 { limit(n, |new, old| new) }", "signal vbe: Tracked;", "potential(vbe) +> c * v(a, o); i(a, o) +> bounded(vbe);");
    assert_eq!(Histories::limited(&ir), "vbe");

    // an `f64` in the place of the carrier
    for block in [
        "digital for M { on cross(v(a)) { q <- true; } }",
        "digital for M { on above(v(a)) { q <- true; } }",
        "digital for M { on absdelta(v(a), 0.1) { q <- true; } }",
        "analog for M { i(o) +> last_crossing(v(a)); }",
        "analog for M { i(o) +> limit(v(a), |new, old| new); }",
    ] {
        let found = Histories::codes("", block);
        assert!(found.iter().any(|code| code == "E0187"), "{block}: {found:?}");
    }
    // where `rise()` is refused, `cross` has its code
    for (items, block, code) in [
        ("q = EVENT;", "", "E0441"),
        ("q = !EVENT;", "", "E0180"),
        ("", "analog for M { if EVENT { i(o) +> 1.0; } }", "E0441"),
    ] {
        for event in ["clk.rise()", "cross(a)"] {
            let found = Histories::codes(&items.replace("EVENT", event), &block.replace("EVENT", event));
            assert!(found.iter().any(|reported| reported == code), "{event}: {items}{block}: {found:?}");
        }
    }
}

#[test]
fn a_reaction_reads_the_derivative_site_of_the_carrier() {
    // §12.1.12: a `ddt` in a reaction is the site of its branch, whatever locals the reaction holds: the state is an expression of
    // the body, and the reads of the `analog` block and of a second reaction are reads of the same site
    let items = "signal q: Charge; signal over: Tracked; signal r: Bit<f64> = 0.0;";
    let held = "charge(q) +> c * v(a, o); potential(over) +> v(a) - 0.5;";
    let reaction = "digital for M { on cross(over) { let floor = v(o); let rate = ddt(q); r <- rate - floor; } }";
    let ir = Histories::design(reaction, items, held);
    // outside the `analog` block the state is a root of its own, which binds the node it reads (T777)
    assert_eq!(Histories::derivative_states(&ir), ["{ let q = (c * probe(a, o)); q }"]);
    let twice = "digital for M { on cross(over) { r <- ddt(q); } on cross(a) && ddt(q) > 0.0 { r <- 0.0; } }";
    let ir = Histories::design(twice, items, &format!("{held} i(a, o) +> 2.0 * ddt(q);"));
    assert_eq!(Histories::derivative_states(&ir), ["q"], "the block binds the node, and the site is of the block");
}

#[test]
fn a_rate_no_arm_of_the_analysis_reads_has_no_error() {
    // §17.2 rule 1: `ddt(a)` is read outside a transient and `ddt(o)` in one, so each state rests at 0 where the other is read
    let resting = |items: &str, block: &str| Histories::resting(&Histories::design("", items, block));
    let quiet = "let quiet = !analysis(Analysis::Transient);";
    assert_eq!(resting("", &format!("{quiet} i(a, o) +> if quiet {{ 2.0 * ddt(a) }} else {{ 3.0 * ddt(o) }};")), [true, true]);
    assert_eq!(resting("", &format!("{quiet} if quiet && !analysis(Analysis::Noise) {{ let rate = 2.0 * ddt(a); i(a, o) +> rate; }}")), [true]);
    // a param holds one value in an analysis too, read alone, with the kind of the analysis, and through the `let`s of a model
    assert_eq!(resting("", "i(a, o) +> if c > 0.5 { 2.0 * ddt(a) } else { 0.0 };"), [true]);
    let nqs = "let mode = if c > 0.5 { 1 } else { 0 }; let small = analysis(Analysis::Ac) || analysis(Analysis::Noise); let lagged = mode != 0 && small;";
    assert_eq!(resting("", &format!("{nqs} if lagged {{ i(a, o) +> 2.0 * ddt(a); }} else {{ i(a, o) +> 3.0 * ddt(o); }}")), [true, true]);
    assert_eq!(resting("", &format!("{nqs} i(a, o) +> if lagged && v(a) > 0.0 {{ 2.0 * ddt(a) }} else {{ 0.0 }};")), [false]);
    // the condition is computed for the state itself: it reads no local of the block
    let ir = Histories::design("", "", &format!("{nqs} i(a, o) +> if lagged {{ 2.0 * ddt(a) }} else {{ 0.0 }};"));
    let states = Histories::derivative_states(&ir);
    assert!(states.len() == 1 && !states[0].contains("lagged") && !states[0].contains("small") && !states[0].contains("mode"), "{states:?}");
    // a carrier may change while the analysis runs
    let ir = Histories::design("digital for M { on cross(o) { enabled <- true; } }", "signal enabled: Bit = false;", "i(a, o) +> if enabled { 2.0 * ddt(a) } else { 0.0 };");
    assert_eq!(Histories::resting(&ir), [false]);
    // read in every analysis as well, under a condition that may change while it runs, or by a reaction: the state is held
    assert_eq!(resting("", &format!("{quiet} i(a, o) +> 5.0 * ddt(a) + if quiet {{ 2.0 * ddt(a) }} else {{ 0.0 }};")), [false]);
    assert_eq!(resting("", "i(a, o) +> if v(a) > 0.5 { 2.0 * ddt(a) } else { 0.0 };"), [false]);
    assert_eq!(resting("", &format!("{quiet} if v(a) > 0.0 {{ quiet = false; }} i(a, o) +> if quiet {{ 2.0 * ddt(a) }} else {{ 0.0 }};")), [false]);
    let ir = Histories::design("digital for M { on cross(over) { r <- ddt(a); } }", "signal over: Tracked; signal r: Bit<f64> = 0.0;", &format!("{quiet} potential(over) +> v(a) - 0.5; i(a, o) +> if quiet {{ 2.0 * ddt(a) }} else {{ 0.0 }};"));
    assert_eq!(Histories::resting(&ir), [false]);
}
