//! Scope: the elaboration of the forms of `analog-operators`: `ddx`, the delay, noise,
//! session parameter and trace forms as their lowering tasks land. Each source is a module `M`
//! placed by `Top`; the expectation is the IR the form lowers to, or the code and the form a
//! refusal names.



use piperine_ir::{HistoryOperator, HistoryRole};
use piperine_language_fixtures::elaboration::SourceElaboration;
/// The sources of the tests.
struct Sources;

impl Sources {
    /// The design `M` placed once, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("module M(a: Electrical, o: Electrical) {{ k: f64 = 2.0; }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}")
    }

    /// The same design with a signal `held` of `Tracked`, which `body` contributes to once: what an operator with a memory reads.
    fn holding(body: &str) -> String {
        Self::design(body).replace("{ k: f64 = 2.0; }", "{ signal held: Tracked; k: f64 = 2.0; }")
    }
}

#[test]
fn ddx_lowers_to_its_derivative_and_is_recorded() {
    // `ddx(v(a) * v(a), v(a))` is `v(a) + v(a)` (the product rule, a factor 1 folded): the body holds
    // the derivative as an ordinary expression, and records the `ddx` and the probe it names.
    let ir = SourceElaboration::ir(&Sources::design("v(o, gnd) +> ddx(v(a, gnd) * v(a, gnd), v(a, gnd));"), "Top");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.partial_derivatives().len(), 1);
    assert_eq!(body.partial_derivatives()[0].name, "v(a, gnd)");
    let text = ir.to_string();
    assert!(text.contains("ddx0 \"v(a, gnd)\""), "{text}");
    assert!(text.contains("(probe(a, gnd) + probe(a, gnd))"), "{text}");
    // an expression that reads no probe is the literal zero
    let zero = SourceElaboration::ir(&Sources::design("v(o, gnd) +> ddx(k * 2.0, v(a, gnd));"), "Top");
    assert!(zero.to_string().contains("potential +> direct 0.0"), "{zero}");
}

#[test]
fn ddx_through_a_fn_call_is_a_call_of_its_tangent_function() {
    // §14.2.3, T757: `ddx(square(v(a)), v(a))` calls the tangent function of `square`, which gives the value and `dx * x + x * dx`;
    // each function has one, however many calls are differentiated
    let src = format!("fn square(x: f64) -> f64 {{ x * x }}\n{}", Sources::design("v(o, gnd) +> ddx(square(v(a, gnd)), v(a, gnd));"));
    let ir = SourceElaboration::ir(&src, "Top");
    let text = ir.to_string();
    assert!(text.contains("= square$tangent(probe(a, gnd), 1.0)") && text.contains("((x * x), ((dx * x) + (x * dx)))"), "{ir}");
    assert_eq!(ir.functions().count(), 2, "the function and its tangent: {ir}");
}

#[test]
fn a_fn_with_statements_has_one_tangent_function() {
    // §14.2.3, T757: an early `return` under an `if`, an assignment and a loop over constant bounds are statements of the tangent
    // function too, which returns the value and the tangent of the branch taken
    let early = format!("fn clipped(x: f64) -> f64 {{ if x > 1.0 {{ return 1.0; }} x }}\n{}", Sources::design("v(o, gnd) +> ddx(clipped(v(a, gnd)), v(a, gnd));"));
    let ir = SourceElaboration::ir(&early, "Top");
    assert_eq!(ir.functions().map(|function| function.name().to_string()).collect::<Vec<_>>(), ["clipped", "clipped$tangent"], "{ir}");
    let looped = format!("fn cubed(x: f64) -> f64 {{ let p = 1.0; for k in 0..3 {{ p = p * x; }} p }}\n{}", Sources::design("v(o, gnd) +> ddx(cubed(v(a, gnd)), v(a, gnd));"));
    let ir = SourceElaboration::ir(&looped, "Top");
    assert_eq!(ir.functions().map(|function| function.name().to_string()).collect::<Vec<_>>(), ["cubed", "cubed$tangent"], "{ir}");
}

#[test]
fn a_fn_form_with_no_finite_symbolic_reading_is_a_call_of_the_differentiator_inside_a_ddx() {
    // GAPS L74, then SM-05: a loop with no constant bound, a `break`, an `if let`, a `let` of a pattern have no finite
    // symbolic reading, so the call is left to the differentiator: it elaborates, the derivative a call of the tangent
    // function of `f`
    let forms = [
        "fn f(x: f64) -> f64 { let s = x; let n = 0; while n < 3 { n += 1; } s }",
        "fn f(x: f64) -> f64 { let s = x; for k in 0..3 { if k == 1 { break; } s += x; } s }",
        "fn f(x: f64) -> f64 { let s = x; for k in 0..(x as u8) { s += x; } s }",
        "fn f(x: f64) -> f64 { let o = Some(x); if let Some(g) = o { g * x } else { x } }",
        "fn f(x: f64) -> f64 { let (a, b) = (x, x); a + b }",
    ];
    for function in forms {
        let src = format!("{function}\n{}", Sources::design("v(o, gnd) +> ddx(f(v(a, gnd)), v(a, gnd));"));
        let ir = SourceElaboration::ir(&src, "Top");
        assert!(ir.functions().any(|found| found.name() == "f$tangent"), "{function}: {ir}");
    }
}

#[test]
fn ddx_against_the_flow_of_a_branch_with_no_potential_contribution_is_the_literal_zero() {
    // `i(a, gnd)` of a branch the module only gives a flow contribution is no unknown: the derivative
    // against it is 0 (§14.2.3), the same literal as for an expression that reads no probe.
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> v(a, gnd) / 1k; v(o, gnd) +> ddx(3.0 * v(a, gnd), i(a, gnd));"), "Top");
    assert!(ir.to_string().contains("potential +> direct 0.0"), "{ir}");
}

#[test]
fn an_ac_stim_read_by_a_noise_density_a_delay_input_or_a_ddx_value_is_a_site_of_the_body() {
    // §14.3.1: `ac_stim` is allowed where `ddx` is, a value input among them. Each form elaborates to a
    // well-formed body (no `P0004`) whose `ac_stim` site is numbered in the body, whatever primitive reads it.
    let forms = [
        "v(o, gnd) +> noise(ac_stim(1.0) + 1e-18, \"n\");",
        "potential(held) +> ac_stim(1.0) + v(a, gnd); v(o, gnd) +> delay(held, 1n);",
        "v(o, gnd) +> ddx(ac_stim(1.0) * v(a, gnd), v(a, gnd));",
        "v(o, gnd) +> ddx(ac_stim(1.0), v(a, gnd));",
        "potential(held) +> ac_stim(1.0) + v(a, gnd); v(o, gnd) +> k * ddt(held) * v(a, gnd);",
        "if ac_stim(1.0) > 0.5 { i(o, gnd) +> ddt(a, gnd); } else { i(o, gnd) +> 2.0; }",
    ];
    for form in forms {
        let source = if form.contains("held") { Sources::holding(form) } else { Sources::design(form) };
        let ir = SourceElaboration::ir(&source, "Top");
        let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!(body.stimuli().len(), 1, "{form}");
    }
}

#[test]
fn a_selector_of_a_potential_branch_admits_solve_and_writes_no_record() {
    // Appendix B.2.1 row 16, §11 rule 3: the kind of a branch with a potential contribution is constant during a solve, so its
    // selector reads nothing later than `solve`. An `ac_stim` (`linearized`; it was elaborated, and the form is moved here from the
    // test above) and a `convolve` are `E0414` at each contribution, and a condition that writes a record is `E0601`, once
    let selected = |condition: &str, arms: &str| format!("fn note(x: f64) -> f64 {{ emit(\"trace\", v: x); x }}\nfn counted(k: u8) -> f64 {{ if k == 0 {{ emit(\"trace\", v: 1.0); 1.0 }} else {{ counted(k - 1) }} }}\n{}", Sources::design(&format!("if {condition} > 0.5 {arms}")));
    let potential = "{ v(o, gnd) +> 1.0; } else { v(o, gnd) +> 2.0; }";
    for (condition, codes) in [
        ("ac_stim(1.0)", vec!["E0414", "E0414"]),
        ("convolve(a, |t: f64| t, 1.0, |f: f64| (1.0, 0.0))", vec!["E0414", "E0414"]),
        ("note(1.0)", vec!["E0601"]),
        // a recursion that writes records delivers them where it is called
        ("counted(2)", vec!["E0601"]),
        // a `ddx` is `linearized` whatever its value is (§14.2.1): a constant, a function of the solve, one held by a `let`
        ("ddx(2.0 * v(a, gnd), v(a, gnd))", vec!["E0414", "E0414"]),
        ("ddx(v(a, gnd) * v(a, gnd), v(a, gnd))", vec!["E0414", "E0414"]),
        ("{ let slope = ddx(2.0 * v(a, gnd), v(a, gnd)); slope }", vec!["E0414", "E0414"]),
    ] {
        let source = selected(condition, potential);
        let refused = SourceElaboration::run(&source, "Top").expect_err("the selector is refused");
        assert_eq!(SourceElaboration::codes(&refused), codes, "{condition}: {refused:?}");
    }
    // the value of a record's function read through a local is evaluated beside the selector, and a branch of flows alone has no row
    for source in [
        selected("now()", potential),
        Sources::design("let chosen = now(); emit(\"trace\", v: chosen); if chosen > 0.5 { v(o, gnd) +> 1.0; } else { v(o, gnd) +> 2.0; }"),
        selected("note(1.0)", "{ i(o, gnd) +> 1.0; } else { i(o, gnd) +> 2.0; }"),
        selected("ddx(v(a, gnd) * v(a, gnd), v(a, gnd))", "{ i(o, gnd) +> 1.0; } else { i(o, gnd) +> 2.0; }"),
    ] {
        SourceElaboration::ir(&source, "Top");
    }
}

#[test]
fn a_limit_read_by_a_condition_is_one_site() {
    // §14.7.5a with T776: the condition is read where the `if` stands and by what guards the sites of its arms; both read one local
    for form in ["i(o, gnd) +> ddt(a, gnd);", "i(o, gnd) +> 1.0;"] {
        let ir = SourceElaboration::ir(&Sources::design(&format!("if limit(a, |new, old| if new > old + 1.0 {{ old + 1.0 }} else {{ new }}, 0.0, b: gnd) > 0.5 {{ {form} }}")), "Top");
        let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!((body.limits().len(), ir.expressions().filter(|expression| matches!(expression, piperine_ir::Expression::Limit { .. })).count()), (1, 1), "{form}");
    }
}

#[test]
fn ddx_against_a_flow_with_no_potential_contribution_differentiates_the_expression() {
    // AO-01 AC 11 (§14.2.3): `ddx(5 i(a), i(a))` is the derivative of the expression, 5, not a literal chosen
    // for the branch; a derivative that still reads the value of that flow (`ddx(i * i, i)` is `2 i`) reads
    // the local that sums the contributions to it.
    let five = SourceElaboration::ir(&Sources::design("i(a, gnd) +> v(a, gnd) / 1k; v(o, gnd) +> ddx(5.0 * i(a, gnd), i(a, gnd));"), "Top");
    assert!(five.to_string().contains("potential +> direct 5.0"), "{five}");
    let squared = SourceElaboration::ir(&Sources::design("i(a, gnd) +> v(a, gnd) / 1k; v(o, gnd) +> ddx(i(a, gnd) * i(a, gnd), i(a, gnd));"), "Top");
    assert!(squared.to_string().contains("potential +> direct (flow$0 + flow$0)"), "{squared}");
}

#[test]
fn a_delay_without_max_whose_delay_varies_is_e0452() {
    // the name stays: the conformance ledger cites it; `E0452` is retired, the code is `E0188`
    // AO-02 AC 5 (§14.6.2): the `td` of a `delay` is `#[stage(analysis)]`: params, constants, `temperature()`. One that reads a
    // probe or `now()` is `E0188`, the code of every staged argument; a `delay_within` reads any `td` under its `max`.
    for td in ["v(a, gnd) * 1n", "now()", "freq()"] {
        let err = SourceElaboration::run(&Sources::design(&format!("v(o, gnd) +> delay(a, {td}, b: gnd);")), "Top").expect_err(td);
        assert_eq!(SourceElaboration::codes(&err), ["E0188"], "{td}: {:?}", err.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert!(err[0].diagnostic.message.contains("the argument of the parameter `td` admits at most `analysis`") && err[0].diagnostic.message.contains("row 5"), "{td}: {}", err[0].diagnostic.message);
    }
    for td in ["1n", "k * 1n", "temperature().unwrap_or(1.0) * 1p"] {
        let ir = SourceElaboration::ir(&Sources::design(&format!("v(o, gnd) +> delay(a, {td}, b: gnd);")), "Top");
        let m = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!(m.history_sites().of(HistoryOperator::Delay).len(), 1, "{td}");
        assert!(m.history_sites().of(HistoryOperator::Delay)[0].argument(HistoryRole::Maximum).is_none(), "{td}");
    }
    let ir = SourceElaboration::ir(&Sources::design("v(o, gnd) +> delay_within(a, v(a, gnd) * 1n, 1m, b: gnd);"), "Top");
    let m = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert!(m.history_sites().of(HistoryOperator::Delay)[0].argument(HistoryRole::Maximum).is_some());
    // a `max` that reads a probe is later than `analysis`
    let err = SourceElaboration::run(&Sources::design("v(o, gnd) +> delay_within(a, 1n, v(a, gnd), b: gnd);"), "Top").expect_err("a max on a probe");
    assert_eq!(SourceElaboration::codes(&err), ["E0188"]);
    assert!(err[0].diagnostic.message.contains("the argument of the parameter `max` admits at most `analysis`") && err[0].diagnostic.message.contains("row 5"), "{}", err[0].diagnostic.message);
    // a `td` or a `max` reached through a value input is `E0188` too, at the caller's argument; given a param, the design
    // elaborates
    for (lag, parameter) in [("module Lag(x: f64, t: f64) -> f64 { signal held: Tracked; delay(held, t) }\nanalog for Lag { potential(held) +> x; }", "td"), ("module Lag(x: f64, t: f64) -> f64 { signal held: Tracked; delay_within(held, 1n, t) }\nanalog for Lag { potential(held) +> x; }", "max")] {
        let src = |given: &str| Sources::design("v(o, gnd) +> y;").replace("{ k: f64 = 2.0; }", &format!("{{ k: f64 = 2.0; let y = Lag(v(a, gnd), {given}); }}")) + "\n" + lag;
        let err = SourceElaboration::run(&src("v(a, gnd) * 1n"), "Top").expect_err(lag);
        assert_eq!(SourceElaboration::codes(&err), ["E0188"], "{lag}: {:?}", err.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        let message = &err[0].diagnostic.message;
        assert!(message.contains(&format!("the argument of the value input `t`, read as the argument of the parameter `{parameter}` in the callee")) && message.contains("row 5"), "{message}");
        assert!(SourceElaboration::run(&src("k * 1n"), "Top").is_ok(), "{lag} given a param");
    }
}

#[test]
fn one_delay_call_is_one_site_however_often_it_is_read() {
    // §8.3.3: a body `let` that binds a call is one instance: one site `delay0`, read once by the
    // `let` and used twice through it.
    let ir = SourceElaboration::ir(&Sources::design("let d = delay(a, 1n, b: gnd); v(o, gnd) +> d + d;"), "Top");
    let m = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(m.history_sites().of(HistoryOperator::Delay).len(), 1);
    let text = ir.to_string();
    assert_eq!(text.matches("delay0.value").count(), 1, "{text}");
    assert!(text.contains("(d + d)"), "{text}");
}

#[test]
fn noise_table_places_with_its_array_param() {
    // AO-04 AC 3 (D17), generics T110a and T112: `noise_table` is a module generic over `const N` with an array param; the
    // placement binds the array at its hoisted frame and `table_model` reads the frame's constant, so the source elaborates
    // to one noise source whose density is the table (it was refused while a composite param had no hoisted frame)
    let src = "module M(a: Electrical) { }\nanalog for M { i(a, gnd) +> noise_table::<2>(\"t\") { table: [(1k, 1e-18), (10k, 4e-18)] }; }\nmodule Top() { signal a: Electrical; let m = M(a); }";
    let ir = SourceElaboration::ir(src, "Top");
    let printed = ir.to_string();
    assert!(printed.contains("= noise 0"), "one noise source: {printed}");
    assert!(printed.contains("1e-18") && printed.contains("4e-18"), "the table's samples are in the body: {printed}");
}

#[test]
fn simparam_lowers_to_one_session_parameter_per_name() {
    // AO-07 (§14.4, user decision 2026-11-23): `simparam("gmin")` read twice and `simparam("vth0")` are two
    // parameters of the body, one per name; each read is an `Option<f64>` unpacked where it stands.
    let ir = SourceElaboration::ir(&Sources::design("v(o, gnd) +> simparam(\"gmin\").unwrap_or(1e-12) + simparam(\"gmin\").unwrap_or(2e-12) + simparam(\"vth0\").unwrap_or(0.5);"), "Top");
    let m = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    let names: Vec<&str> = m.session_parameters().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["gmin", "vth0"]);
    let text = ir.to_string();
    assert!(text.contains("simparam(\"gmin\")") && text.contains("simparam(\"vth0\")"), "{text}");
    // `match` over the option takes both arms
    let matched = SourceElaboration::ir(&Sources::design("v(o, gnd) +> match simparam(\"gain\") { Some(g) => g, None => 1.0 };"), "Top");
    assert_eq!(matched.bodies().find(|b| b.name() == "M").expect("M").session_parameters().len(), 1);
}

#[test]
fn an_option_argument_of_a_core_module_is_read_whatever_its_spelling() {
    use piperine_ir::{Expression, ExpressionId, IrReal};
    // SM-23 AC 7: the phase of an `ac_stim`, the `Option` written out or not, is the constant; left out, or `None`, there is none
    let phase = |argument: &str| {
        let ir = SourceElaboration::ir(&Sources::design(&format!("v(o, gnd) +> ac_stim(1.0{argument});")), "Top");
        let sites: Vec<Option<ExpressionId>> = ir.expressions().filter_map(|expression| if let Expression::Stimulus { phase, .. } = expression { Some(*phase) } else { None }).collect();
        assert_eq!(sites.len(), 1, "{argument}: {ir}");
        sites[0].map(|phase| ir.expression(phase).clone())
    };
    for given in [", 0.5", ", Some(0.5)", ", if 1.0 > 0.0 { Some(0.5) } else { None }"] {
        assert_eq!(phase(given), Some(Expression::Real(IrReal::new(0.5))), "{given}");
    }
    for left in ["", ", None", ", if 1.0 > 0.0 { None } else { Some(0.5) }"] {
        assert_eq!(phase(left), None, "{left}");
    }
    // whether it is given is known in the run alone: the payload where it is, 0 where it is not
    let chosen = SourceElaboration::ir(&Sources::design("v(o, gnd) +> ac_stim(1.0, temperature());"), "Top");
    assert!(chosen.expressions().any(|expression| matches!(expression, Expression::VariantField { .. })), "{chosen}");
    // the seed of a `limit`; one whose presence no fold settles is refused at the input (§8.1.2)
    let limit = |seed: &str| Sources::holding(&format!("potential(held) +> v(a, gnd); v(o, gnd) +> limit(held, |new, old| 0.5 * (new + old){seed});"));
    for (seed, given) in [(", 0.6", true), (", Some(0.6)", true), (", None", false), ("", false)] {
        let ir = SourceElaboration::ir(&limit(seed), "Top");
        let seeds: Vec<bool> = ir.expressions().filter_map(|expression| if let Expression::Limit { seed, .. } = expression { Some(seed.is_some()) } else { None }).collect();
        assert_eq!(seeds, [given], "{seed}");
    }
    let refused = SourceElaboration::run(&limit(", temperature()"), "Top").expect_err("a seed only the run settles");
    assert_eq!(SourceElaboration::codes(&refused), ["E0452"]);
}

#[test]
fn an_emit_in_analog_lowers_to_a_trace_site() {
    // AO-09 (§19 rule 4): `emit("conv", v: v(a))` in `analog` is a trace: one site of the body per
    // statement, its stream `conv` with the field `v`, written where it stands (here under an `if`).
    let ir = SourceElaboration::ir(&Sources::design("emit(\"conv\", v: v(a, gnd), who: \"M\"); if v(a, gnd) > 0.5 { emit(\"conv\", v: 1.0); } v(o, gnd) +> 0.0;"), "Top");
    let m = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(m.traces().len(), 2, "one site per statement");
    assert!(m.traces().iter().all(|t| t.stream == 0), "both write the stream `conv`");
    let text = ir.to_string();
    assert!(text.contains("trace0 \"conv\"") && text.contains("trace1 \"conv\""), "{text}");
    assert!(text.contains("trace0 {f0 = probe(a, gnd), who = \"M\"}"), "{text}");
}

#[test]
fn a_field_type_conflict_across_trace_sites_is_e0605() {
    // AO-09 AC 5 (§19 rule 12): two sites of one stream give a field one type: `v` is an `f64` at the
    // first and a `bool` at the second.
    let err = SourceElaboration::run(&Sources::design("emit(\"conv\", v: v(a, gnd)); emit(\"conv\", v: true);"), "Top").expect_err("a field of two types");
    assert!(SourceElaboration::codes(&err).iter().any(|c| c == "E0605"), "{:?}", err.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
}

#[test]
fn a_definition_or_an_at_argument_reaching_frequency_through_a_fn_is_refused_by_the_checker() {
    // §8.2.5 and §13 rule 11 (GAPS §4.7): a definition and an `at` argument are discrete expressions, so one that
    // reads `freq()` through a `fn` is `E0336` and `E0188`, errors of the language, not a gap; the IR's
    // ambient-reads check is the backstop behind them.
    let definition = "fn level() -> f64 { 1.0 + freq() }\nmodule R(out q: Bit<f64> = 0.0) { q = level(); }\nmodule Top() { signal q: Bit<f64>; let r = R(q); }";
    let err = SourceElaboration::run(definition, "Top").expect_err("a definition reading freq");
    assert!(SourceElaboration::codes(&err).iter().any(|c| c == "E0336"), "{:?}", SourceElaboration::codes(&err));
    let at = "fn when() -> f64 { 1.0e-9 + freq() }\nmodule R(out q: Bit<f64> = 0.0) { }\ndigital for R { on at(when()) { q <- 1.0; } }\nmodule Top() { signal q: Bit<f64>; let r = R(q); }";
    let err = SourceElaboration::run(at, "Top").expect_err("an at argument reading freq");
    assert!(SourceElaboration::codes(&err).iter().any(|c| c == "E0188"), "{:?}", SourceElaboration::codes(&err));
}

#[test]
fn a_loop_that_yields_a_value_in_the_argument_of_a_ddx_elaborates() {
    // the tangent statements of the loop bind locals the body declares; a block that binds a `let` is read as its source
    SourceElaboration::ir(&Sources::design("v(o, gnd) +> ddx((loop { break 1.0; }) * v(a, gnd), v(a, gnd));"), "Top");
    SourceElaboration::ir(&Sources::design("v(o, gnd) +> ddx({ let t = v(a, gnd) * 2.0; t * t }, v(a, gnd));"), "Top");
}

#[test]
fn a_delay_input_reads_a_block_a_closure_or_an_option_match_where_it_stands() {
    // §6 rule 19: the signal a `delay` reads holds any `f64` expression; a `let` of a block, a closure called where it is written and
    // an `Option` bound by a `match` or an `if let` are read where they stand (a standalone input holds no local), one site each
    for form in [
        "{ let q = v(a, gnd); q * 2.0 }",
        "v(a, gnd) + { let q = v(a, gnd); q * 2.0 }",
        "{ let (p, q) = (v(a, gnd), 1.0); p * q }",
        "(|x: f64| x * 2.0)(v(a, gnd))",
        "match Some(v(a, gnd)) { Some(q) => q, None => 0.0 }",
        "if let Some(q) = Some(v(a, gnd)) { q } else { 0.0 }",
    ] {
        let ir = SourceElaboration::ir(&Sources::holding(&format!("potential(held) +> {form}; v(o, gnd) +> delay(held, 1n);")), "Top");
        let body = ir.bodies().find(|body| body.name().starts_with("M")).expect("the body of M");
        assert_eq!(body.history_sites().of(HistoryOperator::Delay).len(), 1, "{form}");
    }
}

#[test]
fn a_delay_input_that_needs_a_local_binds_it_in_the_block() {
    // a loop (`iter().sum()`) and a closure passed as a value each bind a local where the call stands: the block computes the input
    // and the site reads it, with no local of its own (§14.6.1). An `Option` compared bound one while it was a pair; since T250 (C148) it is the enum, whose
    // `==` binds none, so it is no case of this test
    for form in ["[1.0, 2.0].iter().sum()", "Some(v(a, gnd)).map(|x: f64| x * 2.0).unwrap_or(0.0)"] {
        let ir = SourceElaboration::ir(&Sources::holding(&format!("potential(held) +> {form}; v(o, gnd) +> delay(held, 1n);")), "Top");
        let body = ir.bodies().find(|body| body.name().starts_with("M")).expect("the body of M");
        assert_eq!(body.history_sites().of(HistoryOperator::Delay).len(), 1, "{form}");
        let site = &body.history_sites().of(HistoryOperator::Delay)[0];
        assert!(site.locals.is_empty() && matches!(ir.expression(site.input), piperine_ir::Expression::Local(_)), "{form}: the site reads what the block computed: {ir}");
    }
}

#[test]
fn a_user_operator_impl_differentiates() {
    // a model's `impl Mul for P` under `ddx`: `(P { x: v(a) } * P { x: v(a) }).x` is the body of `mul` read with `self.x` and
    // `rhs.x` both `v(a)`, so its tangent function gives `dself.x * rhs.x + self.x * drhs.x` (the product rule); that of `impl Add`
    // (`10 self.x + rhs.x`) gives `dself.x * 10 + drhs.x`. The caller gives each argument the tangent `P { x: 1 }`.
    let items = "#[derive(Repr)] struct P { x: f64 }\nimpl Mul for P { fn mul(self, rhs: P) -> P { P { x: self.x * rhs.x } } }\nimpl Add for P { fn add(self, rhs: P) -> P { P { x: self.x * 10.0 + rhs.x } } }";
    let product = SourceElaboration::ir(&format!("{items}\n{}", Sources::design("v(o, gnd) +> ddx((P { x: v(a, gnd) } * P { x: v(a, gnd) }).x, v(a, gnd));")), "Top");
    let text = product.to_string();
    assert!(text.contains("P.std::traits::Mul.mul$tangent\"(P(probe(a, gnd)), P(probe(a, gnd)), P(1.0), P(1.0))") && text.contains("P(((dself.0 * rhs.0) + (self.0 * drhs.0)))"), "{text}");
    let sum = SourceElaboration::ir(&format!("{items}\n{}", Sources::design("v(o, gnd) +> ddx((P { x: v(a, gnd) } + P { x: v(a, gnd) }).x, v(a, gnd));")), "Top");
    assert!(sum.to_string().contains("P(((dself.0 * 10.0) + drhs.0))"), "{sum}");
}

#[test]
fn a_structure_module_in_an_arm_of_a_conditional_if_is_placed_whatever_the_condition() {
    // §8.3.4 (PARA REVISÃO, 2026-12-22): a `delay` in an arm of a conditional `if` whose condition is a body `let` is placed
    // whatever the condition, which is not structural (§8.1.2): over a param that holds it true, over one that holds it false,
    // and over a probe, the body has the two sites of the two arms, and the condition chooses only the value read
    for (condition, k) in [("k > 1.0", "2.0"), ("k > 1.0", "0.5"), ("v(a, gnd) > 0.5", "2.0")] {
        let source = format!("module M(a: Electrical, o: Electrical) {{ k: f64 = {k}; let fitted = {condition}; }}\nanalog for M {{ v(o, gnd) +> if fitted {{ delay(a, 1n, b: gnd) }} else {{ delay(a, 2n, b: gnd) + ddt(a, gnd) }}; }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}");
        let ir = SourceElaboration::ir(&source, "Top");
        let m = ir.bodies().find(|b| b.name().starts_with('M')).expect("the body M");
        let sites: Vec<&str> = m.history_sites().of(HistoryOperator::Delay).iter().map(|site| site.name.as_str()).collect();
        assert_eq!(sites, ["delay0", "delay1"], "{condition} with k = {k}");
    }
    // a library module of state (`laplace_nd`) in an arm is placed the same way, beside the `delay` of the other arm, when the
    // param makes the condition false
    let source = "module M(a: Electrical, o: Electrical) { k: f64 = 0.5; let fitted = k > 1.0; }\nanalog for M { v(o, gnd) +> if fitted { laplace_nd::<1, 2>(v(a, gnd)) { num: [1.0], den: [1.0, 1.0n] } } else { delay(a, 2n, b: gnd) }; }\nmodule Top() { signal a: Electrical; signal o: Electrical; let m = M { }(a, o); }";
    let ir = SourceElaboration::ir(source, "Top");
    assert!(ir.to_string().contains("laplace_nd"), "{ir}");
    assert_eq!(ir.bodies().find(|b| b.name().starts_with('M')).expect("the body M").history_sites().of(HistoryOperator::Delay).len(), 1);
    // a generation `if` over the structural param places its arm alone (§8.2.7, §8.2.24), the way to choose the structure:
    // with the arm elaborated its `delay` is the one site, and without it the read of its `let` is an item that does not exist
    let source = |k: &str| format!("module M(a: Electrical, o: Electrical) {{ k: f64 = {k}; if k > 1.0 {{ let held = delay(a, 1n, b: gnd); }} }}\nanalog for M {{ v(o, gnd) +> held; }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}");
    let ir = SourceElaboration::ir(&source("2.0"), "Top");
    let m = ir.bodies().find(|b| b.name().starts_with('M')).expect("the body M");
    assert_eq!(m.history_sites().of(HistoryOperator::Delay).len(), 1);
    assert!(SourceElaboration::run(&source("0.5"), "Top").is_err(), "the arm is not elaborated, so `held` does not exist");
}

#[test]
fn a_function_that_holds_ac_stim_or_bound_step_is_used_as_a_value() {
    // §14.2.1: the value is the number of the function it is, and a call runs the body where it stands, so its site is one of the block.
    // A value one function reaches makes one site, a value two reach makes one for each, under the choice
    let items = "fn driven(x: f64) -> f64 { ac_stim(x) }\nfn capped(x: f64) -> f64 { bound_step(1.0e-9); x }\nfn given() -> fn(f64) -> f64 { driven }\n";
    for (statements, stimuli) in [
        ("let held = (driven, 1.0); v(o, gnd) +> held.0(1.0);", 1),
        ("let held = [driven, |x: f64| x]; v(o, gnd) +> held[0](1.0);", 1),
        ("v(o, gnd) +> (given())(1.0);", 1),
        ("let f = if v(a, gnd) > 0.0 { driven } else { |x: f64| ac_stim(2.0 * x) }; v(o, gnd) +> f(1.0);", 2),
        ("let f = |x: f64| x; if v(a, gnd) > 0.0 { f = driven; } v(o, gnd) +> f(1.0);", 1),
        ("let held = (capped, 1.0); v(o, gnd) +> held.0(1.0);", 0),
    ] {
        let ir = SourceElaboration::ir(&format!("{items}{}", Sources::design(statements)), "Top");
        let body = ir.bodies().find(|body| body.name() == "M").expect("the body M");
        assert_eq!(body.stimuli().len(), stimuli, "{statements}: {ir}");
        assert_eq!(ir.to_string().contains("bound_step("), statements.contains("capped"), "{statements}: {ir}");
    }
}

#[test]
fn a_rate_a_reaction_of_an_operator_reads_first_keeps_its_input_over_the_locals_of_the_body() {
    // §14.5: the state of a `ddt` is one of the body, whoever reads it first. The reaction of a hoisted operator is lowered before
    // the `analog` block of the body, and the value its site reads binds a local (`step`): the local has a number of its own, beside
    // the one the `match` of the block binds (`Ir::check` refuses two values of different types in one)
    let operator = "#[derive(Repr, PartialEq)]\nenum Way { Follow, Hold }\n\
        module Follower(x: f64) -> f64 { signal way: Bit<Way> = Way::Follow; signal held: Tracked; signal level: Tracked; let rate = ddt(held); potential(level) }\n\
        analog for Follower { potential(held) +> x; match way { Way::Follow => { potential(level) +> x; }, Way::Hold => { potential(level) +> 1.0; }, } }\n\
        digital for Follower { on above(level) { way <- if rate > 1.0 { Way::Hold } else { Way::Follow }; } }\n";
    let top = |placement: &str| format!("module Top() {{ signal go: Bit = true; let step = if go {{ 1.0 }} else {{ 0.0 }}; let y = {placement}; }}\n");
    let ir = SourceElaboration::ir(&format!("{operator}{}", top("Follower(step)")), "Top");
    let body = ir.bodies().find(|body| body.name() == "Top").expect("the body Top");
    assert_eq!(body.history_sites().of(HistoryOperator::Derivative).len(), 1, "{ir}");
    SourceElaboration::ir(&top("slew(step, Some(1.0), Some(1.0))"), "Top");
}

#[test]
fn an_operand_of_a_module_operator_reads_a_let_of_the_block() {
    // §8.1.13: an operand takes any expression of its type, a `let` of the block included, whichever code of the operator
    // reads it: a reaction (`slew`, `transition`), a `let` of its body (the rates of `slew`) or its `analog` block
    let lets = "let seen = 3.0 * v(a, gnd); let next = seen + 1.0; let rate = 2.0; let (up, down) = (1.0e6, 2.0e6);";
    for operand in ["slew(v(a, gnd), up, down)", "idtmod(seen, 0.0, 2.0, seen)", "slew(seen, 1.0e6, 1.0e6)", "slew(next, rate, rate)", "idtmod(seen, seen, rate, seen)", "transition(2.0, rate, rate, rate)", "transition(rate, 0.0, 1.0e-7, 1.0e-7)"] {
        SourceElaboration::ir(&Sources::design(&format!("{lets} v(o, gnd) +> {operand};")), "Top");
    }
}

#[test]
fn an_operand_reads_a_let_of_the_block_as_it_reads_its_source() {
    // §8.1.13, of a module of the design: its `analog` block, a `let` of its body and a reaction read the operand
    let lets = "let seen = 3.0 * v(a, gnd);";
    let bodies = [
        ("", "potential(y) +> if x > 1.0 { x } else { -1.0 };", ""),
        ("let k = x + 1.0;", "potential(y) +> k;", ""),
        ("signal m: Bit = false;", "potential(y) +> x;", "digital for U { on above(y) { m <- x > 0.0; } }"),
    ];
    for (items, analog, digital) in bodies {
        let module = format!("module U(x: f64) -> f64 {{ signal y: Tracked; {items} potential(y) }}\nanalog for U {{ {analog} }}\n{digital}\n");
        for body in ["let z = U(seen); v(o, gnd) +> z;", "v(o, gnd) +> U(seen);"] {
            SourceElaboration::ir(&format!("{module}{}", Sources::design(&format!("{lets} {body}"))), "Top");
        }
    }
}

#[test]
fn an_operand_reads_an_assigned_let_as_the_value_it_holds_where_it_is_read() {
    // §8.1.13 and §8.3.13: a `let` the block assigns has one value at each point, and the operand reads that one
    let bodies = [
        "let acc = 1.0; acc = acc + v(a, gnd); v(o, gnd) +> slew(v(a, gnd), acc, acc);",
        "let acc = 0.0; for i in 0..3 { acc = acc + v(a, gnd); } v(o, gnd) +> slew(acc, 1.0e6, 1.0e6); acc = 7.0;",
        "let acc = 0.0; if v(a, gnd) > 0.5 { acc = 3.0; } else { acc = 1.0; } v(o, gnd) +> slew(acc, 1.0e6, 1.0e6);",
        "let acc = 1.0; let up = slew(acc, 1.0e6, 1.0e6); acc = acc + v(a, gnd); let down = slew(acc, 1.0e6, 1.0e6); v(o, gnd) +> up + down;",
        "let acc = 1.0; acc = 2.0; let twice = acc * 2.0; v(o, gnd) +> transition(1.0, twice, twice, twice);",
        "let acc = 0.0; for i in 0..2 { acc = acc + v(a, gnd); v(o, gnd) +> slew(acc, 1.0e6, 1.0e6); }",
    ];
    for body in bodies {
        SourceElaboration::ir(&Sources::design(body), "Top");
    }
    let module = "module U(x: f64) -> f64 { signal y: Tracked; potential(y) }\nanalog for U { potential(y) +> x; }\n";
    let body = "let acc = 1.0; acc = acc + v(a, gnd); v(o, gnd) +> U(acc);";
    SourceElaboration::ir(&format!("{module}{}", Sources::design(body)), "Top");
}
