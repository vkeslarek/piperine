//! Scope: the elaboration of `convolve` (Part IV §14.14): one convolution site per call, read as
//! `convolution<k>.value`; `ddx` holds its result constant (§14.14.4); `steady` and the closures read only what is
//! constant during an analysis besides their own parameters, else `E0188` at the argument (§14.14.1); the
//! tolerances are fixed once per analysis (§14.14.2); a loop whose trip count does not fold is `E0416`.

use piperine_ir::{Expression, Ir, HistoryOperator, HistoryRole};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests.
struct ConvolveDesign;

impl ConvolveDesign {
    /// The design `M` placed once, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("module M(a: Electrical, o: Electrical) {{ tau: f64 = 1m; }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}")
    }

    /// The design of [`Self::design`] with the signal `held` of `M`, whose potential is `operand`: what a `convolve` of `body` reads.
    fn design_over(operand: &str, body: &str) -> String {
        Self::design(&format!("potential(held) +> {operand}; {body}")).replace("{ tau: f64 = 1m; }", "{ signal held: Tracked; tau: f64 = 1m; }")
    }

    /// `v(o) +> convolve(a, <kernel>, <steady>, <response><rest>)`.
    fn contribution(kernel: &str, steady: &str, response: &str, rest: &str) -> String {
        Self::design(&format!("v(o, gnd) +> convolve(a, {kernel}, {steady}, {response}{rest}, b: gnd);"))
    }

    /// Whether the kernel and the response of the first convolution site of `M` are each a choice on a local of the block, 0 where
    /// it does not hold.
    fn kernels_rest(ir: &Ir) -> [bool; 2] {
        let site = &ir.bodies().find(|body| body.name() == "M").expect("the body M").history_sites().of(HistoryOperator::Convolution)[0];
        [HistoryRole::SecondIntegral, HistoryRole::Response].map(|role| {
            let closure = site.argument(role).expect("a closure");
            let Expression::Closure { body, .. } = ir.expression(closure) else { panic!("no closure: {ir}") };
            matches!(ir.expression(*body), Expression::If { condition, .. } if matches!(ir.expression(*condition), Expression::Local(_)))
        })
    }

    /// Whether the input of the first site of `operator` of `M` is a choice with 0 where it does not hold.
    fn input_rests(ir: &Ir, operator: HistoryOperator) -> bool {
        let site = &ir.bodies().find(|body| body.name() == "M").expect("the body M").history_sites().of(operator)[0];
        matches!(ir.expression(site.input), Expression::If { otherwise, .. } if matches!(ir.expression(*otherwise), Expression::Real(value) if value.get() == 0.0))
    }

    /// The codes and messages of the elaboration of `src`, which must fail.
    fn refused(src: &str) -> (Vec<String>, Vec<String>) {
        let err = SourceElaboration::run(src, "Top").map(|_| ()).expect_err(src);
        (SourceElaboration::codes(&err).into_iter().map(String::from).collect(), err.iter().map(|d| d.diagnostic.message.clone()).collect())
    }
}

/// A kernel and a response over `tau`.
const KERNEL: &str = "|lag| lag - tau * (1.0 - (-lag / tau).exp())";
const RESPONSE: &str = "|f| { let wt = 2.0 * PI * f * tau; (1.0 / (1.0 + wt * wt), -wt / (1.0 + wt * wt)) }";

#[test]
fn a_convolve_is_one_site_read_as_its_output_pin() {
    // one call read twice through a `let` is one site; its input, kernel, gain and response are printed with it
    let src = ConvolveDesign::design(&format!("let y = convolve(a, {KERNEL}, 1.0, {RESPONSE}, b: gnd); v(o, gnd) +> y + 0.5 * y;"));
    let ir = SourceElaboration::ir(&src, "Top");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.history_sites().of(HistoryOperator::Convolution).len(), 1);
    let site = &body.history_sites().of(HistoryOperator::Convolution)[0];
    assert!(site.argument(HistoryRole::RelativeTolerance).is_none() && site.argument(HistoryRole::AbsoluteTolerance).is_none());
    let text = ir.to_string();
    assert!(text.contains("convolution0(probe(a, gnd), "), "{text}");
    assert!(text.contains("convolution0.value"), "{text}");
    // two calls are two sites, each with the tolerances it gives
    let two = ConvolveDesign::design(&format!("v(o, gnd) +> convolve(a, {KERNEL}, 1.0, {RESPONSE}, 1e-4, b: gnd) + convolve(a, {KERNEL}, 2.0, {RESPONSE}, None, 1e-9, b: gnd);"));
    let ir = SourceElaboration::ir(&two, "Top");
    let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
    assert_eq!(body.history_sites().of(HistoryOperator::Convolution).len(), 2);
    assert!(body.history_sites().of(HistoryOperator::Convolution)[0].argument(HistoryRole::RelativeTolerance).is_some() && body.history_sites().of(HistoryOperator::Convolution)[0].argument(HistoryRole::AbsoluteTolerance).is_none());
    assert!(body.history_sites().of(HistoryOperator::Convolution)[1].argument(HistoryRole::RelativeTolerance).is_none() && body.history_sites().of(HistoryOperator::Convolution)[1].argument(HistoryRole::AbsoluteTolerance).is_some());
}

#[test]
fn ddx_through_a_convolve_holds_its_result_constant() {
    // §14.14.4, §14.2.3: the result of `convolve` is held constant for `ddx`, as an instance's is, so the
    // derivative of the result against its own input is the literal zero
    let src = ConvolveDesign::design(&format!("v(o, gnd) +> ddx(convolve(a, {KERNEL}, 1.0, {RESPONSE}, b: gnd), v(a, gnd));"));
    let ir = SourceElaboration::ir(&src, "Top");
    assert!(ir.to_string().contains("potential +> direct 0.0"), "{ir}");
}

#[test]
fn a_kernel_a_response_or_a_steady_gain_that_varies_is_e0458() {
    // §14.14.1: what `steady` and the closures read besides their own parameters and `let`s is constant during an
    // analysis; `now()`, a probe in `steady` or a capture of a block `let` that reads a probe is `E0188`
    let varying = [
        ConvolveDesign::contribution("|lag| lag + now()", "1.0", RESPONSE, ""),
        ConvolveDesign::contribution(KERNEL, "1.0", "|f| (now(), f)", ""),
        ConvolveDesign::contribution(KERNEL, "v(a, gnd)", RESPONSE, ""),
        ConvolveDesign::design(&format!("let g = v(a, gnd); v(o, gnd) +> convolve(a, |lag| lag * g, 1.0, {RESPONSE}, b: gnd);")),
    ];
    for src in varying {
        let (codes, messages) = ConvolveDesign::refused(&src);
        assert_eq!(codes, ["E0188"], "{src} {messages:?}");
        // re-pinned by T227 from "module `M`" and "§14.14.1": the checker's position judge says it (row 5, by the content
        // stage) before elaboration, its message naming the position and the stage admitted
        assert!(messages[0].contains("admits at most `analysis`") && messages[0].contains("row 5"), "{}", messages[0]);
    }
    // `E0458` is retired: every late staged argument is `E0188`.
    // a probe written in a closure is `E0188` (§14.14.2, `a body admits what its call site admits`, T223): re-pinned from `E0450`,
    // which a probe in a closure no longer is, and said once, by the checker, whose message names the module
    let (codes, messages) = ConvolveDesign::refused(&ConvolveDesign::contribution("|lag| lag * v(a, gnd)", "1.0", RESPONSE, ""));
    assert_eq!(codes, ["E0188"], "{messages:?}");
    // params, constants and the temperature are constant during an analysis
    let w = ConvolveDesign::design(&format!("let w = 2.0 * tau; v(o, gnd) +> convolve(a, |lag| lag * w, 1.0, {RESPONSE}, b: gnd);"));
    // a block `let` a closure reads is its source expression, so a constant one is no capture that varies
    assert_eq!(SourceElaboration::ir(&w, "Top").bodies().find(|b| b.name() == "M").expect("M").history_sites().of(HistoryOperator::Convolution).len(), 1);
    for kernel in ["|lag| lag * tau", "|lag| lag * PI", "|lag| lag * temperature().unwrap_or(300.0)"] {
        let ir = SourceElaboration::ir(&ConvolveDesign::contribution(kernel, "tau * 2.0", RESPONSE, ""), "Top");
        assert_eq!(ir.bodies().find(|b| b.name() == "M").expect("M").history_sites().of(HistoryOperator::Convolution).len(), 1, "{kernel}");
    }
}

#[test]
fn a_tolerance_that_is_not_a_constant_or_a_param_is_p0001() {
    // §14.14.2: `reltol` and `abstol` are fixed once per analysis, as a `delay`'s `max` is. Re-pinned by T227 from `P0001`
    // ("a `convolve` reltol that is not a constant or a param", a refusal by the form written): the tolerance is judged by its
    // stage (row 5), so one that probes is `E0188` (`E0458` retired) naming the probe, and one constant during the analysis is accepted
    // (`types_analog` `convolve::elab05_ac2_…`). The name stays: older ledgers cite it.
    let (codes, messages) = ConvolveDesign::refused(&ConvolveDesign::contribution(KERNEL, "1.0", RESPONSE, ", v(a, gnd)"));
    assert_eq!(codes, ["E0188"], "{messages:?}");
    assert!(messages[0].contains("admits at most `analysis`") && messages[0].contains("`v`") && messages[0].contains("row 5"), "{}", messages[0]);
}

#[test]
fn a_closure_inside_the_input_of_a_convolve_is_one_site() {
    // SM-08 (was `P0001`, GAPS.md L103): the input is a signal whose expression is lowered with the site, so a closure called in it
    // is the closure's body where the call stands, and the call is the one site it writes
    let src = ConvolveDesign::design_over("(|q: f64| q * 2.0)(v(a, gnd))", &format!("v(o, gnd) +> convolve(held, {KERNEL}, 1.0, {RESPONSE});"));
    let ir = SourceElaboration::ir(&src, "Top");
    assert_eq!(ir.bodies().find(|b| b.name() == "M").expect("the body M").history_sites().of(HistoryOperator::Convolution).len(), 1, "{src}");
}

#[test]
fn an_option_binding_or_a_closure_inside_the_input_or_the_steady_gain_of_a_convolve_is_one_site() {
    // SM-08 (was `P0001`, GAPS.md L103): an `Option` bound by a `match` in the input or in the `steady` gain, and a closure
    // called in the `steady` gain, elaborate to the one site each design writes
    let option = "match simparam(\"gain\") { Some(g) => g, None => 1.0 }";
    for (operand, body) in [
        (format!("v(a, gnd) * {option}"), format!("v(o, gnd) +> convolve(held, {KERNEL}, 1.0, {RESPONSE});")),
        ("v(a, gnd)".to_string(), format!("v(o, gnd) +> convolve(held, {KERNEL}, {option}, {RESPONSE});")),
        ("v(a, gnd)".to_string(), format!("v(o, gnd) +> convolve(held, {KERNEL}, (|q: f64| q * 2.0)(1.0), {RESPONSE});")),
    ] {
        let src = ConvolveDesign::design_over(&operand, &body);
        let ir = SourceElaboration::ir(&src, "Top");
        assert_eq!(ir.bodies().find(|b| b.name() == "M").expect("the body M").history_sites().of(HistoryOperator::Convolution).len(), 1, "{body}");
    }
}

#[test]
fn a_convolve_in_a_loop_whose_count_does_not_fold_is_e0416() {
    // each call is a site of its own, so a loop that holds one must unroll
    let src = ConvolveDesign::design(&format!("let s = 0.0; for k in 0..(v(a, gnd) as u8) {{ s += convolve(a, {KERNEL}, 1.0, {RESPONSE}, b: gnd); }} v(o, gnd) +> s;"));
    let (codes, messages) = ConvolveDesign::refused(&src);
    assert_eq!(codes, ["E0416"], "{messages:?}");
    assert!(messages[0].contains("a loop whose body adds structure must have a constant trip count"), "{}", messages[0]);
}

#[test]
fn sm08_ac1_input_x_steady_convolve_calls_closure_binds() {
    // SM-08 AC 1: the input `x` and the `steady` of a `convolve` call a closure bound by a `let` and read an `Option`
    // param bound by a `match`; each design elaborates to the one site it writes, with no `P0001`.
    let closure = ConvolveDesign::design(&format!("let gain = |x: f64| 2.0 * x; potential(held) +> gain(v(a, gnd)); v(o, gnd) +> convolve(held, {KERNEL}, gain(0.5), {RESPONSE});")).replace("{ tau: f64 = 1m; }", "{ signal held: Tracked; tau: f64 = 1m; }");
    let ir = SourceElaboration::ir(&closure, "Top");
    assert_eq!(ir.bodies().find(|b| b.name() == "M").expect("the body M").history_sites().of(HistoryOperator::Convolution).len(), 1, "{closure}");
    let bound = "module M(a: Electrical, o: Electrical) { signal held: Tracked; tau: f64 = 1m; scale: Option<f64>; }\nanalog for M { potential(held) +> match scale { Some(k) => k * v(a, gnd), None => v(a, gnd) }; v(o, gnd) +> convolve(held, KERNEL_, match scale { Some(k) => k, None => 1.0 }, RESPONSE_); }\nmodule Top() { signal a: Electrical; signal o: Electrical; let m = M { scale: Some(3.0) }(a, o); }"
        .replace("KERNEL_", KERNEL)
        .replace("RESPONSE_", RESPONSE);
    let ir = SourceElaboration::ir(&bound, "Top");
    assert_eq!(ir.bodies().find(|b| b.name() == "M").expect("the body M").history_sites().of(HistoryOperator::Convolution).len(), 1, "{bound}");
}

#[test]
fn a_convolve_input_that_needs_a_local_binds_it_in_the_block() {
    // a loop (`iter().sum()`) and a closure passed as a value each bind a local where the call stands: the block computes the
    // input and the site reads it, with no local of its own (§14.14). An `Option` compared binds none, and the signal over it is
    // bound by the block all the same (T777)
    for form in ["if Some(v(a, gnd)) == None { 1.0 } else { v(a, gnd) }", "[1.0, 2.0].iter().sum()", "Some(v(a, gnd)).map(|x: f64| x * 2.0).unwrap_or(0.0)"] {
        let src = ConvolveDesign::design_over(form, &format!("v(o, gnd) +> convolve(held, {KERNEL}, 1.0, {RESPONSE});"));
        let ir = SourceElaboration::ir(&src, "Top");
        let body = ir.bodies().find(|b| b.name() == "M").expect("the body M");
        assert_eq!(body.history_sites().of(HistoryOperator::Convolution).len(), 1, "{form}");
        let site = &body.history_sites().of(HistoryOperator::Convolution)[0];
        assert!(site.locals.is_empty(), "{form}: {ir}");
        assert!(matches!(ir.expression(site.input), piperine_ir::Expression::Local(_)), "{form}: the site reads what the block computed: {ir}");
    }
}

#[test]
fn a_convolution_in_an_arm_off_for_the_whole_analysis_asks_for_no_kernel() {
    // §14 rule 9: a condition over params and the running analysis holds one value in an analysis, so where it is off nothing reads
    // the convolution in it, and its kernel and its response are zero there. One that moves with the solution keeps what they compute.
    for (condition, rests) in [("tau > 0.5", true), ("!analysis(Analysis::Transient)", true), ("tau > 0.5 && !analysis(Analysis::Transient)", true), ("v(o, gnd) > 0.5", false)] {
        let block = format!("let y = if {condition} {{ convolve(a, {KERNEL}, 1.0, {RESPONSE}, b: gnd) }} else {{ 0.0 }}; i(o, gnd) +> y;");
        assert_eq!(ConvolveDesign::kernels_rest(&SourceElaboration::ir(&ConvolveDesign::design(&block), "Top")), [rests, rests], "{condition}");
    }
}

#[test]
fn a_history_no_arm_of_the_analysis_reads_holds_no_input() {
    // §17.2 rule 1: the history of a `convolve` and of a `delay` in an arm off for the whole analysis holds 0 there
    let convolved = |condition: &str| format!("i(o, gnd) +> if {condition} {{ convolve(a, {KERNEL}, 1.0, {RESPONSE}, b: gnd) }} else {{ 0.0 }};");
    let delayed = |condition: &str| format!("i(o, gnd) +> if {condition} {{ delay(a, tau) }} else {{ 0.0 }};");
    for (condition, rests) in [("!analysis(Analysis::Transient)", true), ("v(o, gnd) > 0.5", false)] {
        let ir = SourceElaboration::ir(&ConvolveDesign::design(&convolved(condition)), "Top");
        assert_eq!(ConvolveDesign::input_rests(&ir, HistoryOperator::Convolution), rests, "convolve under {condition}");
        let ir = SourceElaboration::ir(&ConvolveDesign::design(&delayed(condition)), "Top");
        assert_eq!(ConvolveDesign::input_rests(&ir, HistoryOperator::Delay), rests, "delay under {condition}");
    }
    // read outside every arm as well: the history is kept
    let ir = SourceElaboration::ir(&ConvolveDesign::design("i(o, gnd) +> delay(a, tau) + if !analysis(Analysis::Transient) { delay(a, tau) } else { 0.0 };"), "Top");
    assert!(!ConvolveDesign::input_rests(&ir, HistoryOperator::Delay));
}
