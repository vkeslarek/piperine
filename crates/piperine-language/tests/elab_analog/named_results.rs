//! Scope: a result is a named value: the result of an instance is read by any number of
//! expressions of its placer and every read is the same value; `ddx` of an expression that reads
//! the result of a `limit` takes the `limit` as transparent. Each source is a module `M` placed
//! by `Top`; the expectation is the IR the elaborator builds and that `Ir::check` accepts.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests.
struct Sources;

impl Sources {
    /// The design `M` placed once, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("module M(a: Electrical, o: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}")
    }
}

#[test]
fn sm02_ac1_ddx_e_p_taken_e_reads_result() {
    let source = Sources::design("let y = limit(v(a, gnd), |n, o| n); v(o, gnd) +> ddx(y * y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.partial_derivatives().len(), 1, "{ir}");
    assert_eq!(body.limits().len(), 1, "the limit is one site however it is read: {ir}");
}

#[test]
fn sm02_ac2_result_one_instance_read_two_expressions_placer() {
    let source = Sources::design("let y = ddt(v(a, gnd)); v(o, gnd) +> y * y; i(a, gnd) +> y;");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let text = ir.to_string();
    assert_eq!(text.matches("= derivative D").count(), 1, "one binding for the result, read twice: {text}");

    let limited = Sources::design("let y = limit(v(a, gnd), |n, o| n); v(o, gnd) +> y * y; i(a, gnd) +> y;");
    let ir = SourceElaboration::ir(&limited, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "{ir}");
}

#[test]
fn a_noise_density_reads_a_limit_result_as_its_argument() {
    // The named value of a `limit` is read as the bound site inside a `ddx` value only: a `noise` density is evaluated on
    // its own at a solution, where a `limit` is its argument (§14.7.4), so no `limit` stands outside the `analog` block.
    let source = Sources::design("let y = limit(v(a, gnd), |n, o| n); i(a, gnd) +> y; i(o, gnd) +> white_noise(2.0 * y.abs(), \"shot\");");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "one limiting site, in the analog block: {ir}");
}

#[test]
fn sm02_ac1_a_ddx_inside_a_noise_density_reads_the_limit_result_as_its_argument() {
    let source = Sources::design("let y = limit(v(a, gnd), |n, o| n); i(a, gnd) +> y; i(o, gnd) +> white_noise(ddx(y * y, v(a, gnd)).abs(), \"shot\");");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "the limit stands in the analog block only: {ir}");
}

#[test]
fn sm02_ac1_a_ddx_inside_a_delay_input_reads_the_limit_result_as_its_argument() {
    let source = Sources::design("let y = limit(v(a, gnd), |n, o| n); i(a, gnd) +> y; v(o, gnd) +> delay(ddx(y * y, v(a, gnd)), 1n);");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "the limit stands in the analog block only: {ir}");
}

#[test]
fn sm02_ac1_a_ddx_of_a_limit_result_whose_argument_reads_a_let_elaborates() {
    let source = Sources::design("let y = v(a, gnd); let z = limit(y * 2.0, |n, o| n); v(o, gnd) +> ddx(z, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "one site: {ir}");
    assert_eq!(body.partial_derivatives().len(), 1, "{ir}");
}
