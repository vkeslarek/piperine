//! Scope: the type rows of `convolve` (Part IV §14.14): its value inputs, its two closures and its optional
//! tolerances type as the declaration in `std/core.msl` says; a closure of another shape, or a value of another
//! type, is the checker's plain mismatch at the argument; a `fn` is no place for it (`E0350`, as for `delay`).

use piperine_language_fixtures::checked::CheckedSource;

const HEAD: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n";

/// The sources of a module `Top(a: E, b: E)` with an `analog` block under test.
struct ConvolveSource;

impl ConvolveSource {
    /// The source of `Top(a: E, b: E)` whose `analog` block is `body`.
    fn source(body: &str) -> String {
        format!("{HEAD}module Top(a: E, b: E) {{ tau: f64 = 1m; }}\nanalog for Top {{ {body} }}")
    }

    /// The call `convolve(v(a), <kernel>, <steady>, <response><rest>)`.
    fn call(kernel: &str, steady: &str, response: &str, rest: &str) -> String {
        format!("let y: f64 = convolve(v(a), {kernel}, {steady}, {response}{rest});")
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
    // `second_integral` is `Fn(f64) -> f64`, `response` is `Fn(f64) -> (f64, f64)`, `x` and `steady` are `f64`:
    // anything else is the checker's mismatch `E0180`, reported at the argument (or at the closure's result)
    let cases = [
        (ConvolveSource::call("|lag| (lag, lag)", "1.0", RESPONSE, ""), "(lag, lag)"),
        (ConvolveSource::call(KERNEL, "1.0", "|f| f", ""), "f"),
        (ConvolveSource::call(KERNEL, "true", RESPONSE, ""), "true"),
        (format!("let y = convolve(true, {KERNEL}, 1.0, {RESPONSE});"), "true"),
    ];
    for (body, at) in cases {
        let src = ConvolveSource::source(&body);
        let d = CheckedSource::diagnostics(&src);
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
    }
}

#[test]
fn convolve_in_a_fn_is_e0350() {
    // `convolve` is a core module: placed where instances go, never in a `fn` (§14.14.3, §8.3.4)
    let src = format!("{HEAD}fn f(x: f64) -> f64 {{ convolve(x, |lag| lag, 1.0, |f| (1.0, 0.0)) }}\nmodule Top(a: E, b: E) {{ }}\nanalog for Top {{ let y = f(1.0); }}");
    let codes = CheckedSource::codes(&CheckedSource::diagnostics(&src));
    assert!(codes.iter().any(|c| c == "E0350"), "{codes:?}");
}

#[test]
fn sm08_ac2_second_integral_steady_response_convolve_has_content() {
    // SM-08 AC 2 (§14.14.1): the `second_integral`, the `steady` and the `response` are judged by what they read: `now()`,
    // a probe in `steady`, a captured `let` that reads a probe, and a `fn` that reads one are `E0458` at the argument;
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
        assert_eq!(CheckedSource::codes(&d), ["E0458"], "{body}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        assert_eq!(CheckedSource::snippet(&src, &d[0]), at, "{body}");
        assert!(d[0].diagnostic.message.contains("module `Top`") && d[0].diagnostic.message.contains("§14.14.1"), "{}", d[0].diagnostic.message);
    }
    let constant = ConvolveSource::source(&ConvolveSource::call("|lag| lag * tau", "tau * 2.0", "|f| (tau * f, 0.0)", ""));
    assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&constant)), Vec::<String>::new(), "constant content is accepted");
    // a probe written in a closure is `E0458`, content that varies (§14.14.2); re-pinned from `E0450` by T223: a body admits what its
    // call site admits, so a probe in a closure is no `E0450` (only a `linearized` read is)
    let probe = ConvolveSource::source(&ConvolveSource::call("|lag| lag * v(a)", "1.0", RESPONSE, ""));
    assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&probe)), ["E0458"], "a probe in a closure");
}
