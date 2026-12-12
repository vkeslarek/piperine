//! Scope: the tangent of a call through a `fn` pointer under `ddx` (§14.2.3): the code `E0459`, raised by the
//! elaboration, and the tangent 0 of a call whose arguments do not move with the leaf.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests: a module `M` whose `analog` block is under test, placed by `Top`, and two `fn`s a pointer chooses from.
struct PointerSource;

impl PointerSource {
    /// The design whose `analog` block is `body`, after the `fn`s `sq` and `cube`.
    fn design(body: &str) -> String {
        format!("fn sq(y: f64) -> f64 {{ y * y }}\nfn cube(y: f64) -> f64 {{ y * y * y }}\nmodule M(a: Electrical, o: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M(a, o); }}")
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
