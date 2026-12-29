//! Scope: the type rows of `convolve` (Part IV §14.14): its value inputs, its two closures and its optional
//! tolerances type as the declaration in `std/core.msl` says; a closure of another shape, or a value of another
//! type, is the checker's plain mismatch at the argument; what it convolves is a carrier (`E0187` for an `f64`). The kernel
//! inputs and the tolerances (row 5) and a `delay`'s `max` (row 15) are judged by their content stage (P2.6).

use piperine_ir::{HistoryOperator, HistoryRole};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

const HEAD: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n";

/// The sources of a module `Top(a: E, b: E)` with an `analog` block under test.
struct ConvolveSource;

impl ConvolveSource {
    /// The source of `Top(a: E, b: E)` whose `analog` block is `body`.
    fn source(body: &str) -> String {
        format!("{HEAD}module Top(a: E, b: E) {{ tau: f64 = 1m; }}\nanalog for Top {{ {body} }}")
    }

    /// The call `convolve(a, <kernel>, <steady>, <response><rest>)`.
    fn call(kernel: &str, steady: &str, response: &str, rest: &str) -> String {
        format!("let y: f64 = convolve(a, {kernel}, {steady}, {response}{rest});")
    }
}

/// A kernel and a response that type.
const KERNEL: &str = "|lag| lag - tau * (1.0 - (-lag / tau).exp())";
const RESPONSE: &str = "|f| { let wt = 6.283185307179586 * f * tau; (1.0 / (1.0 + wt * wt), -wt / (1.0 + wt * wt)) }";

#[test]
fn convolve_types_as_an_f64_with_its_tolerances_left_out_given_or_none() {
    // §14.14: the result is an `f64`; `reltol` and `abstol` are `Option<f64>` (an `f64` is its `Some`, §3.2.3)
    for rest in ["", ", 1e-3", ", 1e-3, 1e-9", ", None, 1e-9", ", Some(1e-3), None"] {
        let src = ConvolveSource::source(&ConvolveSource::call(KERNEL, "1.0", RESPONSE, rest));
        assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&src)), Vec::<String>::new(), "{rest}");
    }
}

#[test]
fn a_kernel_or_a_response_of_another_shape_or_a_value_of_another_type_is_a_mismatch() {
    // `second_integral` is `Fn(f64) -> f64`, `response` is `Fn(f64) -> (f64, f64)`, `steady` is an `f64`:
    // anything else is the checker's mismatch `E0180`, reported at the argument (or at the closure's result)
    let cases = [
        (ConvolveSource::call("|lag| (lag, lag)", "1.0", RESPONSE, ""), "(lag, lag)"),
        (ConvolveSource::call(KERNEL, "1.0", "|f| f", ""), "f"),
        (ConvolveSource::call(KERNEL, "true", RESPONSE, ""), "true"),
    ];
    for (body, at) in cases {
        let src = ConvolveSource::source(&body);
        let d = CheckedSource::diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
}

#[test]
fn convolve_of_an_f64_is_e0187_and_a_fn_that_receives_a_carrier_calls_it() {
    // §14.14.1, §14 rule 3a: `convolve` reads the history of a carrier; a value has none, and the function places nothing
    let of_a_value = format!("{HEAD}fn f(x: f64) -> f64 {{ convolve(x, |lag| lag, 1.0, |f| (1.0, 0.0)) }}\nmodule Top(a: E, b: E) {{ }}\nanalog for Top {{ let y = f(1.0); }}");
    let found = CheckedSource::diagnostics(&of_a_value);
    assert_eq!(CheckedSource::codes(&found), ["E0187"], "{found:?}");
    assert_eq!(CheckedSource::snippet(&of_a_value, &found[0]), "x");
    let of_a_carrier = format!("{HEAD}fn f(x: E) -> f64 {{ convolve(x, |lag| lag, 1.0, |f| (1.0, 0.0)) }}\nmodule Top(a: E, b: E) {{ }}\nanalog for Top {{ let y = f(a); }}");
    assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&of_a_carrier)), Vec::<String>::new());
}

#[test]
fn sm08_ac2_second_integral_steady_response_convolve_has_content() {
    // SM-08 AC 2 (§14.14.1): the `second_integral`, the `steady` and the `response` are judged by what they read: `now()`,
    // a probe in `steady`, a captured `let` that reads a probe, and a `fn` that reads one are `E0188` at the argument;
    // what reads params, constants and the closure's own argument is accepted.
    let varying = [
        (ConvolveSource::call("|lag| lag + now()", "1.0", RESPONSE, ""), "|lag| lag + now()"),
        (ConvolveSource::call(KERNEL, "1.0", "|f| (now(), f)", ""), "|f| (now(), f)"),
        (ConvolveSource::call(KERNEL, "v(a)", RESPONSE, ""), "v(a)"),
        (format!("let g = v(a); {}", ConvolveSource::call("|lag| lag * g", "1.0", RESPONSE, "")), "|lag| lag * g"),
    ];
    for (body, at) in varying {
        let src = ConvolveSource::source(&body);
        let d = CheckedSource::diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0188"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
        // re-pinned by T227 from "module `Top`" and "§14.14.1": the position judge says it (row 5, by the content stage), and its
        // message names the position, the stage admitted and the chain to what is read
        assert!(d[0].diagnostic.message.contains("admits at most `analysis`") && d[0].diagnostic.message.contains("row 5"), "{}", d[0].diagnostic.message);
    }
    let constant = ConvolveSource::source(&ConvolveSource::call("|lag| lag * tau", "tau * 2.0", "|f| (tau * f, 0.0)", ""));
    assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&constant)), Vec::<String>::new(), "constant content is accepted");
    // a probe written in a closure is `E0188`, content that varies (§14.14.2); re-pinned from `E0450` by T223: a body admits what its
    // call site admits, so a probe in a closure is no `E0450` (only a `linearized` read is)
    let probe = ConvolveSource::source(&ConvolveSource::call("|lag| lag * v(a)", "1.0", RESPONSE, ""));
    assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&probe)), ["E0188"], "a probe in a closure");
}

/// The sources of the inputs fixed once per analysis: a placed module `M` whose `analog` block is under test, with the
/// functions a value may call.
struct AnalysisInputSource;

impl AnalysisInputSource {
    /// The functions a value may call: one of constants, one of the temperature and one that reads the solve.
    const ITEMS: &'static str = "fn span() -> f64 { let r = 1m; r * 2.0 }\nfn warm() -> f64 { temperature().unwrap_or(300.0) * 1e-12 }\nfn clock() -> f64 { now() * 1e-3 }\n\
        module Lag(x: Electrical, m: f64) -> f64 { delay_within(x, v(x) * 1n, m) }\nmodule Kernel(x: Electrical, t: f64) -> f64 { convolve(x, |lag| lag, 1.0, |f| (1.0, 0.0), t, None) }\n";

    /// The design `M` placed once in `Top`, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("{HEAD}{}module M(a: E, o: E) {{ tau: f64 = 1m; }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: E; signal o: E; let m = M {{ }}(a, o); }}", Self::ITEMS)
    }

    /// `v(o) +> convolve(a, <kernel>, 1.0, <response>, <reltol>, <abstol>)`.
    fn tolerances(reltol: &str, abstol: &str) -> String {
        Self::design(&format!("v(o) +> convolve(a, {KERNEL}, 1.0, {RESPONSE}, {reltol}, {abstol});"))
    }

    /// `v(o) +> delay_within(a, v(a) * 1n, <max>)`.
    fn delay_max(max: &str) -> String {
        Self::design(&format!("v(o) +> delay_within(a, v(a) * 1n, {max});"))
    }
}

#[test]
fn elab05_ac2_tolerance_convolve_max_delay_within_constant_during_analysis() {
    // ELAB-05 AC 2 (§14.14.2, §14.6.2; Appendix B.2.1, row 5): a tolerance of `convolve` or the `max` of `delay_within`
    // that is constant during the analysis is accepted, though it is no literal, param or operator: a function's result, a
    // block, an `if` over a param, the temperature; the check passes and the design elaborates to its one site
    for value in ["span()", "warm()", "{ let r = 2.0 * tau; r }", "if tau > 0.0 { 1e-3 } else { 1e-4 }", "temperature().unwrap_or(300.0) * 1e-6"] {
        let convolve = AnalysisInputSource::tolerances(value, value);
        assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&convolve)), Vec::<String>::new(), "a tolerance {value}");
        let ir = SourceElaboration::ir(&convolve, "Top");
        let m = ir.bodies().find(|body| body.name() == "M").expect("the body M");
        assert_eq!(m.history_sites().of(HistoryOperator::Convolution).len(), 1, "{value}");
        assert!(m.history_sites().of(HistoryOperator::Convolution)[0].argument(HistoryRole::RelativeTolerance).is_some() && m.history_sites().of(HistoryOperator::Convolution)[0].argument(HistoryRole::AbsoluteTolerance).is_some(), "{value}");
        let delay = AnalysisInputSource::delay_max(value);
        assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&delay)), Vec::<String>::new(), "a max {value}");
        let ir = SourceElaboration::ir(&delay, "Top");
        let m = ir.bodies().find(|body| body.name() == "M").expect("the body M");
        assert!(m.history_sites().of(HistoryOperator::Delay)[0].argument(HistoryRole::Maximum).is_some(), "{value}");
    }
    // one whose stage is later than `analysis` is the row's code at the argument, written there or reached through a
    // function, and the message names the position and the chain
    for (value, names) in [("now() * 1e-3", &["now"][..]), ("clock()", &["clock", "now"][..]), ("v(a) * 1e-3", &["v"][..])] {
        let convolve = AnalysisInputSource::tolerances(value, "None");
        let found = CheckedSource::diagnostics(&convolve);
        assert_eq!(CheckedSource::codes(&found), ["E0188"], "a tolerance {value}: {:?}", CheckedSource::messages(&found));
        assert_eq!(CheckedSource::snippet(&convolve, &found[0]), value);
        let delay = AnalysisInputSource::delay_max(value);
        let found_max = CheckedSource::diagnostics(&delay);
        assert_eq!(CheckedSource::codes(&found_max), ["E0188"], "a max {value}: {:?}", CheckedSource::messages(&found_max));
        assert_eq!(CheckedSource::snippet(&delay, &found_max[0]), value);
        assert!(found_max[0].diagnostic.message.contains("`max`") && found_max[0].diagnostic.message.contains("row 5"), "{}", found_max[0].diagnostic.message);
        for name in names {
            assert!(found[0].diagnostic.message.contains(&format!("`{name}`")) && found_max[0].diagnostic.message.contains(&format!("`{name}`")), "{name}: {}", found[0].diagnostic.message);
        }
    }
    // a value input of a placed module, given a value that varies by its caller: the row's code at the argument the caller
    // wrote; given a constant, the design elaborates. Re-pinned by lane 5e: the checker judges the argument as a position of the
    // row the callee reads the input at (`input_positions.rs`), so the message is the judge's, naming the input and that
    // position, where the lowering once judged the substituted form and named the caller's module
    for (placement, code, what) in [
        ("Lag(a, v(a) * 1e-3)", "E0188", "the argument of the value input `m`, read as the argument of the parameter `max` in the callee"),
        ("Kernel(a, v(a) * 1e-3)", "E0188", "the argument of the value input `t`, read as the argument of the parameter `reltol` in the callee"),
    ] {
        let src = AnalysisInputSource::design(&format!("v(o) +> y;")).replace("module M(a: E, o: E) { tau: f64 = 1m; }", &format!("module M(a: E, o: E) {{ tau: f64 = 1m; let y = {placement}; }}"));
        let err = SourceElaboration::run(&src, "Top").map(|_| ()).expect_err(placement);
        assert_eq!(SourceElaboration::codes(&err), [code], "{placement}: {:?}", err.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert!(err[0].diagnostic.message.contains(what), "{}", err[0].diagnostic.message);
        assert_eq!(CheckedSource::snippet(&src, &err[0]), "v(a) * 1e-3", "{placement}");
        let constant = src.replace("v(a) * 1e-3)", "tau * 2.0)");
        assert!(SourceElaboration::run(&constant, "Top").is_ok(), "{placement} given a constant");
    }
}

#[test]
fn elab05_ac3_lag_k_v_given_second_integral_convolve() {
    // ELAB-05 AC 3 (§14.14.1, P2.6): `|lag| k * v(a)` given as the `second_integral` is `E0188`: the closure's content stage is
    // that of the probe it reads, `continuous`, later than the `analysis` row 5 admits; its own stage, a closure read, is
    // `const`, so only the content stage sees it
    let src = AnalysisInputSource::design(&format!("let k = tau * 2.0; v(o) +> convolve(a, |lag| k * v(a), 1.0, {RESPONSE});"));
    let found = CheckedSource::diagnostics(&src);
    assert_eq!(CheckedSource::codes(&found), ["E0188"], "{:?}", CheckedSource::messages(&found));
    assert_eq!(CheckedSource::snippet(&src, &found[0]), "|lag| k * v(a)");
    let message = &found[0].diagnostic.message;
    assert!(message.contains("admits at most `analysis`") && message.contains("`continuous`") && message.contains("`v`") && message.contains("row 5"), "{message}");
    // a `linearized` read written in the closure is its content too: the body of a closure admits what its call site admits
    // (row 24, SM-23), so the excess is row 5's `E0188` at the argument, said once (re-pinned from `E0450`, user-approved
    // 2026-12-22)
    let linearized = AnalysisInputSource::design(&format!("v(o) +> convolve(a, |lag| lag * ddx(v(a), v(a)), 1.0, {RESPONSE});"));
    let found = CheckedSource::diagnostics(&linearized);
    assert_eq!(CheckedSource::codes(&found), ["E0188"], "{:?}", CheckedSource::messages(&found));
    assert_eq!(CheckedSource::snippet(&linearized, &found[0]), "|lag| lag * ddx(v(a), v(a))");
    // over `k` and its own argument alone the kernel is constant during the analysis
    CheckedSource::assert_clean(&AnalysisInputSource::design(&format!("let k = tau * 2.0; v(o) +> convolve(a, |lag| k * lag, 1.0, {RESPONSE});")));
}
