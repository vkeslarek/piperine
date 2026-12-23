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
    let source = Sources::design("let y = limit(v(a, gnd), |n, o| n); i(a, gnd) +> y; potential(held) +> ddx(y * y, v(a, gnd)); v(o, gnd) +> delay(potential(held), 1n);").replace("o: Electrical) { }", "o: Electrical) { signal held: Tracked; }");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "the limit stands in the analog block only: {ir}");
}

#[test]
fn sm02_ac1_a_ddx_of_a_limit_result_whose_argument_reads_a_let_elaborates() {
    let source = Sources::design("let y = v(a, gnd); potential(held) +> y * 2.0; let z = limit(potential(held), |n, o| n); v(o, gnd) +> ddx(z, v(a, gnd));").replace("o: Electrical) { }", "o: Electrical) { signal held: Tracked; }");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "one site: {ir}");
    assert_eq!(body.partial_derivatives().len(), 1, "{ir}");
}

#[test]
fn a_ddx_reads_a_let_as_it_was_assigned_with_and_without_a_limit() {
    // the derivative of `y * 3.0` is the literal 3.0 in both: it is not the 1.0 of the initializer
    for initializer in ["v(a, gnd)", "limit(v(a, gnd), |n, o| n)"] {
        let source = Sources::design(&format!("let y = {initializer}; y = y * 3.0; v(o, gnd) +> ddx(y, v(a, gnd));"));
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), Vec::new(), "{ir}");
        assert!(ir.to_string().contains("potential +> direct 3.0"), "{initializer}: {ir}");
    }
}

#[test]
fn a_ddx_of_a_let_assigned_under_a_condition_follows_the_arm_taken() {
    // the value after `if c { y = 3.0 * y }` is `if c { 3 y } else { y }`: its derivative is an `if` of 3.0 and 1.0
    let source = Sources::design("let y = v(a, gnd); if v(a, gnd) > 0.0 { y = y * 3.0; } v(o, gnd) +> ddx(y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    let text = ir.to_string();
    assert!(text.contains("3.0") && text.contains("if "), "{text}");
}

#[test]
fn a_ddx_of_a_let_assigned_in_a_loop_with_a_constant_trip_count_elaborates() {
    // the loop is unrolled: each iteration is one assignment, the value after it is `y * 2 * 2 * 2` (parity: 8)
    let source = Sources::design("let y = v(a, gnd); for k in 0..3 { y = y * 2.0; } v(o, gnd) +> ddx(y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    assert!(!ir.to_string().contains("for "), "the loop is unrolled: {ir}");
}

#[test]
fn a_ddx_of_a_let_assigned_in_a_loop_with_no_constant_trip_count_runs_the_loop_as_written() {
    // a `while` has no trip count to unroll: it stays a loop, replayed where it ends, and the `ddx` is the tangent of that loop
    let source = Sources::design("let y = v(a, gnd); let n = 0; while n < 2 { y = y * 3.0; n += 1; } v(o, gnd) +> ddx(y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    assert!(ir.to_string().contains("while"), "{ir}");
}

#[test]
fn a_loop_assigning_a_let_no_primitive_reads_stays_a_loop() {
    let source = Sources::design("let y = v(a, gnd); let n = 0; while n < 2 { y = y * 3.0; n += 1; } v(o, gnd) +> y;");
    let ir = SourceElaboration::ir(&source, "Top");
    assert!(ir.to_string().contains("while"), "{ir}");
}

#[test]
fn a_ddx_of_a_let_assigned_through_a_field_or_an_element_reads_the_part_assigned() {
    // `t.0 = t.0 * 3.0` and `w[1] = w[1] * 5.0`: the derivatives are the literal 3.0 and 5.0
    for (declaration, read, wanted) in [("let t = (v(a, gnd), 1.0); t.0 = t.0 * 3.0;", "t.0", "3.0"), ("let w = [1.0, v(a, gnd)]; w[1] = w[1] * 5.0;", "w[1]", "5.0")] {
        let source = Sources::design(&format!("{declaration} v(o, gnd) +> ddx({read}, v(a, gnd));"));
        let ir = SourceElaboration::ir(&source, "Top");
        assert!(ir.to_string().contains(&format!("potential +> direct {wanted}")), "{read}: {ir}");
    }
}

#[test]
fn the_value_part_of_a_ddx_of_an_assigned_limit_result_reads_the_limited_value() {
    // y = limit(v(a)) * 3: the derivative of `y * y` is `2 y dy`, whose `y` is the limit site read, transformed by the assignment
    let source = Sources::design("let y = limit(v(a, gnd), |n, o| n); y = y * 3.0; v(o, gnd) +> ddx(y * y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    let text = ir.to_string();
    let contribution = text.lines().find(|line| line.contains("potential +> direct")).expect("the contribution");
    let site = text.lines().find_map(|line| line.trim().strip_prefix("e").and_then(|rest| rest.split_once(": f64 = limit L0 ")).map(|(id, _)| format!("e{id}"))).expect("the limit node");
    let value = text.lines().find(|line| line.contains("= mul") && line.contains(&format!("mul {site} "))).expect("the value the let holds: the site times 3.0");
    assert!(contribution.contains(&site), "the derivative reads the site: {contribution}\n{text}");
    assert!(value.contains("f64"), "{value}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "one site: {ir}");
}
