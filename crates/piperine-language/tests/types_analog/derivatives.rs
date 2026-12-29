//! Scope: what `ddx` refuses (§14.2.3): a call through a `fn` pointer, a `ddt` of a value that depends on the probe and an order
//! above the highest, all `E0459`, raised by the elaboration, and the tangent 0 of a call whose arguments do not move with the leaf.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests: a module `M` whose `analog` block is under test, placed by `Top`, and two `fn`s a pointer chooses from.
struct PointerSource;

impl PointerSource {
    /// The design whose `analog` block is `body`, after the `fn`s `sq` and `cube`.
    fn design(body: &str) -> String {
        format!("fn sq(y: f64) -> f64 {{ y * y }}\nfn cube(y: f64) -> f64 {{ y * y * y }}\nmodule M(a: Electrical, o: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M(a, o); }}")
    }

    /// The declarations of the charges `body` drives: a signal-flow node with no driver is refused (§6 rule 2).
    fn charges(body: &str) -> String {
        ["q", "r"].into_iter().filter(|name| body.contains(&format!("charge({name}) +>"))).map(|name| format!("signal {name}: Charge; ")).collect()
    }
}

#[test]
fn eval08_ac5_argument_tangent_not_identically_zero_passes_through() {
    // the pointer is chosen by the probe, so no elaboration value dispatches it: an argument that moves with the probe has
    // no `f'` to be given to, and it is `E0459` naming the call
    let moving = PointerSource::design("let f = if v(a, gnd) > 0.0 { sq } else { cube }; v(o, gnd) +> ddx(f(v(a, gnd)), v(a, gnd));");
    let refused = SourceElaboration::run(&moving, "Top").map(|_| ()).expect_err("a tangent through a fn pointer");
    assert_eq!(SourceElaboration::codes(&refused), ["E0459"], "{:?}", refused.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert!(refused[0].diagnostic.message.contains("`fn` pointer"), "{}", refused[0].diagnostic.message);
    // an argument that is constant against the probe has the tangent 0: the call is a constant, and elaborates
    let constant = PointerSource::design("let f = if v(a, gnd) > 0.0 { sq } else { cube }; v(o, gnd) +> ddx(f(2.0) * v(a, gnd), v(a, gnd));");
    assert!(SourceElaboration::run(&constant, "Top").is_ok(), "a call through a pointer whose arguments do not move is constant");
}

#[test]
fn a_ddx_above_the_highest_order_is_refused_with_its_order_and_its_pass() {
    // §14.2.3, "The highest order": the unrolled `y = ddx(y) * v * y` forms the order `k` in its pass `k`: 8 passes stand, the ninth does not
    let passes = |count: usize| PointerSource::design(&format!("let y = v(a, gnd); for k in 0..{count} {{ y = ddx(y, v(a, gnd)) * v(a, gnd) * y; }} v(o, gnd) +> y;"));
    let taken = SourceElaboration::run(&passes(8), "Top").map(|_| ()).map_err(|refused| refused.iter().map(|found| found.diagnostic.message.clone()).collect::<Vec<_>>());
    assert_eq!(taken, Ok(()), "the order 8 is taken");
    let refused = SourceElaboration::run(&passes(9), "Top").map(|_| ()).expect_err("the order 9");
    assert_eq!(SourceElaboration::codes(&refused), ["E0459"]);
    let message = &refused[0].diagnostic.message;
    assert!(message.contains("order 9") && message.contains("in pass 9 of its loop") && message.contains("the highest order is 8"), "{message}");
    // a `ddx` in no loop names its order alone
    let nested = (0..9).fold("v(a, gnd) * v(a, gnd)".to_string(), |inner, _| format!("ddx({inner}, v(a, gnd))"));
    let refused = SourceElaboration::run(&PointerSource::design(&format!("v(o, gnd) +> {nested};")), "Top").map(|_| ()).expect_err("nine nested `ddx`");
    assert_eq!(SourceElaboration::codes(&refused), ["E0459"]);
    let message = &refused[0].diagnostic.message;
    assert!(message.contains("order 9") && !message.contains("pass"), "{message}");
}

#[test]
fn a_ddx_through_the_ddt_of_a_value_that_depends_on_the_probe_is_refused() {
    // §14.2.3, "Time derivatives": over the probe's own node, over a signal, through a term of a signal and through a `delay` by zero
    let moving = [
        "v(o, gnd) +> ddx(ddt(a, gnd) * v(a, gnd), v(a, gnd));",
        "charge(q) +> 1u * v(a, gnd); v(o, gnd) +> ddx(ddt(q), v(a, gnd));",
        "charge(q) +> 1u * v(a, gnd); charge(r) +> 2.0 * v(a, gnd) + ddt(q); v(o, gnd) +> ddx(charge(r), v(a, gnd));",
        "charge(q) +> 1u * v(a, gnd); charge(r) +> ddt(q); v(o, gnd) +> ddx(delay(r, 0.0), v(a, gnd));",
    ];
    for body in moving {
        let source = PointerSource::design(body).replace("o: Electrical) { }", &format!("o: Electrical) {{ {} }}", PointerSource::charges(body)));
        let refused = SourceElaboration::run(&source, "Top").map(|_| ()).expect_err(body);
        assert_eq!(SourceElaboration::codes(&refused), ["E0459"], "{body}: {:?}", refused.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert!(refused[0].diagnostic.message.contains("through a `ddt`"), "{}", refused[0].diagnostic.message);
    }
    // the `ddt` of a value that does not depend on the probe, a `delay` by more than zero and an `idt` are constant
    let constant = [
        "v(o, gnd) +> ddx(ddt(b, gnd) * v(a, gnd), v(a, gnd));",
        "charge(q) +> 1u * v(b, gnd); charge(r) +> v(a, gnd) + ddt(q); v(o, gnd) +> ddx(charge(r), v(a, gnd));",
        "v(o, gnd) +> ddx(delay(a, 1n, b: gnd) * v(a, gnd), v(a, gnd));",
        "let y = idt(v(a, gnd)); v(o, gnd) +> ddx(y * v(a, gnd), v(a, gnd));",
    ];
    for body in constant {
        let source = PointerSource::design(body).replace("o: Electrical) { }", &format!("o: Electrical) {{ signal b: Electrical; {} }}", PointerSource::charges(body)));
        let found = SourceElaboration::run(&source, "Top").map(|_| ()).map_err(|refused| refused.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>());
        assert_eq!(found, Ok(()), "{body}");
    }
}
