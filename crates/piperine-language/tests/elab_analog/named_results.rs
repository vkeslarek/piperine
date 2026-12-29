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
    let source = Sources::design("let y = limit(a, |n, o| n, b: gnd); v(o, gnd) +> ddx(y * y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.partial_derivatives().len(), 1, "{ir}");
    assert_eq!(body.limits().len(), 1, "the limit is one site however it is read: {ir}");
}

#[test]
fn sm02_ac2_result_one_instance_read_two_expressions_placer() {
    let source = Sources::design("let y = ddt(a, gnd); v(o, gnd) +> y * y; i(a, gnd) +> y;");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let text = ir.to_string();
    assert_eq!(text.matches("let y = derivative0.value").count(), 1, "one binding for the result, read twice: {text}");

    let limited = Sources::design("let y = limit(a, |n, o| n, b: gnd); v(o, gnd) +> y * y; i(a, gnd) +> y;");
    let ir = SourceElaboration::ir(&limited, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "{ir}");
}

#[test]
fn a_noise_density_reads_a_limit_result_as_its_argument() {
    // The named value of a `limit` is read as the bound site inside a `ddx` value only: a `noise` density is evaluated on
    // its own at a solution, where a `limit` is its argument (§14.7.4), so no `limit` stands outside the `analog` block.
    let source = Sources::design("let y = limit(a, |n, o| n, b: gnd); i(a, gnd) +> y; i(o, gnd) +> white_noise(2.0 * y.abs(), \"shot\");");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "one limiting site, in the analog block: {ir}");
}

#[test]
fn sm02_ac1_a_ddx_inside_a_noise_density_reads_the_limit_result_as_its_argument() {
    let source = Sources::design("let y = limit(a, |n, o| n, b: gnd); i(a, gnd) +> y; i(o, gnd) +> white_noise(ddx(y * y, v(a, gnd)).abs(), \"shot\");");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "the limit stands in the analog block only: {ir}");
}

#[test]
fn sm02_ac1_a_ddx_inside_a_delay_input_reads_the_limit_result_as_its_argument() {
    let source = Sources::design("let y = limit(a, |n, o| n, b: gnd); i(a, gnd) +> y; potential(held) +> ddx(y * y, v(a, gnd)); v(o, gnd) +> delay(held, 1n);").replace("o: Electrical) { }", "o: Electrical) { signal held: Tracked; }");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "the limit stands in the analog block only: {ir}");
}

#[test]
fn sm02_ac1_a_ddx_of_a_limit_result_whose_argument_reads_a_let_elaborates() {
    let source = Sources::design("let y = v(a, gnd); potential(held) +> y * 2.0; let z = limit(held, |n, o| n); v(o, gnd) +> ddx(z, v(a, gnd));").replace("o: Electrical) { }", "o: Electrical) { signal held: Tracked; }");
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(ir.check(), Vec::new(), "{ir}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "one site: {ir}");
    assert_eq!(body.partial_derivatives().len(), 1, "{ir}");
}

#[test]
fn a_ddx_reads_a_let_as_it_was_assigned_with_and_without_a_limit() {
    // the tangent of `y` is assigned as `y` is, so the derivative is `1.0 * 3.0` in both: it is not the 1.0 of the initializer
    for initializer in ["v(a, gnd)", "limit(a, |n, o| n, b: gnd)"] {
        let source = Sources::design(&format!("let y = {initializer}; y = y * 3.0; v(o, gnd) +> ddx(y, v(a, gnd));"));
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(ir.check(), Vec::new(), "{ir}");
        let text = ir.to_string();
        let places = ["let dy = 1.0", "dy = (dy * 3.0)", "potential +> direct dy"].map(|line| text.find(line).expect(&text));
        assert!(places.is_sorted(), "{initializer}: {ir}");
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
fn a_ddx_of_a_let_assigned_in_a_loop_with_a_constant_trip_count_assigns_the_tangent_in_the_loop() {
    // the loop holds no site, so it stays a loop: each iteration assigns the tangent beside the value, `1 * 2 * 2 * 2` (parity: 8)
    let source = Sources::design("let y = v(a, gnd); for k in 0..3 { y = y * 2.0; } v(o, gnd) +> ddx(y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    assert!(ir.to_string().contains("for k in 0i32..3i32 { dy = (dy * 2.0); y = (y * 2.0) }"), "{ir}");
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
    // `t.0 = t.0 * 3.0` and `w[1] = w[1] * 5.0`: the tangent is a value of the same type, and the same part of it is assigned and read
    for (declaration, read, opened, wanted) in [
        ("let t = (v(a, gnd), 1.0); t.0 = t.0 * 3.0;", "t.0", "let dt = (1.0, 0.0)", "dt.0 = (dt.0 * 3.0)"),
        ("let w = [1.0, v(a, gnd)]; w[1] = w[1] * 5.0;", "w[1]", "let dw = [0.0, 1.0]", "dw[1i32] = (dw[1u64] * 5.0)"),
    ] {
        let source = Sources::design(&format!("{declaration} v(o, gnd) +> ddx({read}, v(a, gnd));"));
        let ir = SourceElaboration::ir(&source, "Top");
        let text = ir.to_string();
        assert!(text.contains(opened) && text.contains(wanted) && text.contains(&format!("potential +> direct d{}", &read[..2])), "{read}: {ir}");
    }
}

#[test]
fn the_value_part_of_a_ddx_of_an_assigned_limit_result_reads_the_limited_value() {
    // y = limit(a) * 3: the derivative of `y * y` is `dy y + y dy`, whose `y` is the local that holds the limited value times 3
    let source = Sources::design("let y = limit(a, |n, o| n, b: gnd); y = y * 3.0; v(o, gnd) +> ddx(y * y, v(a, gnd));");
    let ir = SourceElaboration::ir(&source, "Top");
    let text = ir.to_string();
    assert!(text.contains("y = (y * 3.0)") && text.contains("dy = (dy * 3.0)"), "{text}");
    assert!(text.contains("potential +> direct ((dy * y) + (y * dy))"), "{text}");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.limits().len(), 1, "one site: {ir}");
}
