//! Analog forms of `piperine_language::types`: probes through `access` aliases and
//! `potential`, contributions (`+>`), and the core primitives of the subset (`ddt`, `ac_stim`,
//! `limit`, the environment functions), with the codes `E0240`, `E0410`, `E0417` and `E0450`.
//! Every source is `Top` with two `E` nodes, one `T` node and an `analog` block under test.


use piperine_language::pom::{Design, DesignDiagnostic};
use piperine_language::types::{CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;

const HEAD: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n\
nature T; impl Potential<Temperature> for T { const UNITS: str = \"K\"; const ABSTOL: f64 = 1m; } impl Flow<Power> for T { const UNITS: str = \"W\"; const ABSTOL: f64 = 1n; }\n\
module Top(a: E, b: E, t: T) { }\n";

/// The sources of a module `Top` with two `E` nodes and a `T` node (`HEAD`), and what the check says of their analog blocks.
struct ElectricalSource;

impl ElectricalSource {
    fn source(items: &str, body: &str) -> String {
        format!("{HEAD}{items}\nanalog for Top {{ {body} }}")
    }

    fn local_types(items: &str, body: &str, names: &[&str]) -> Vec<CheckedType> {
        CheckedSource::local_types_of(&ElectricalSource::source(items, body), names)
    }

    fn diagnostics(items: &str, body: &str) -> (String, Vec<DesignDiagnostic>) {
        let src = ElectricalSource::source(items, body);
        let found = CheckedSource::expected_diagnostics(&src);
        (src, found)
    }
}

#[test]
fn potential_probes_are_f64() {
    let t = ElectricalSource::local_types("", "let x = v(a); let y = v(a, b); let z = potential(a, b); let w = potential(t); let u = v(a, gnd) + v(gnd);", &["x", "y", "z", "w", "u"]);
    assert!(t.iter().all(|t| *t == CheckedType::F64), "{t:?}");

    // A flow probe is a contribution target, and read as a value it is an `f64` like a potential probe (SM-10, §6 rule 5): whether a
    // solve gives the branch a flow to read is the elaborator's (`branch_flows.rs`)
    let t = ElectricalSource::local_types("", "let x = i(a, b);", &["x"]);
    assert_eq!(t, [CheckedType::F64]);
    let src = ElectricalSource::source("", "i(a, b) +> 1.0; flow(a, b) +> 2.0;");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("flow probes as targets");
}

#[test]
fn probe_nodes_of_two_natures_are_e0240() {
    let (src, d) = ElectricalSource::diagnostics("", "let x = v(a, t);");
    assert_eq!(CheckedSource::codes(&d), ["E0240"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "v(a, t)");

    let (src, d) = ElectricalSource::diagnostics("", "potential(a, t) +> 1.0;");
    assert_eq!(CheckedSource::codes(&d), ["E0240"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "potential(a, t)");
}

#[test]
fn a_contribution_target_that_is_no_probe_is_e0410() {
    let (src, d) = ElectricalSource::diagnostics("", "let x = 1.0; x +> 2.0;");
    assert_eq!(CheckedSource::codes(&d), ["E0410"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "x");

    let (src, d) = ElectricalSource::diagnostics("", "(v(a) + 1.0) +> 0.0;");
    assert_eq!(CheckedSource::codes(&d), ["E0410"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "(v(a) + 1.0)");

    let src = ElectricalSource::source("", "v(a, b) +> 1.0; i(a, gnd) +> 2.0;");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("probe targets");
}

#[test]
fn a_contribution_that_is_not_f64_is_e0417() {
    let (src, d) = ElectricalSource::diagnostics("", "v(a, b) +> true;");
    assert_eq!(CheckedSource::codes(&d), ["E0417"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");

    let (src, d) = ElectricalSource::diagnostics("", "v(a, b) +> 1;");
    assert_eq!(CheckedSource::codes(&d), ["E0417"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1");
}

#[test]
fn ddt_ac_stim_and_environment_are_f64() {
    let t = ElectricalSource::local_types(
        "",
        "let d = ddt(a); let d2 = ddt(a, b); let s = ac_stim(1.0); let s2 = ac_stim(1.0, 0.5); \
         let tk = temperature().unwrap_or(1.0); let g = gmin(); let sc = source_scale();",
        &["d", "d2", "s", "s2", "tk", "g", "sc"],
    );
    assert!(t.iter().all(|t| *t == CheckedType::F64), "{t:?}");

    let (src, d) = ElectricalSource::diagnostics("", "let x = ac_stim(true);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    let (_, d) = ElectricalSource::diagnostics("", "let x = ac_stim();");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);
    let (_, d) = ElectricalSource::diagnostics("", "let x = temperature(1.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);

    // `delay`, `noise`, `ddx` and `simparam` left the refused-by-name list when analog-operators
    // T22 and T23 gave them rows (`types_analog_operators`); their counts are judged like any row's.
    for call in ["delay(1.0)", "noise()", "ddx(1.0)", "simparam()"] {
        let (_, d) = ElectricalSource::diagnostics("", &format!("let x = {call};"));
        assert_eq!(CheckedSource::codes(&d), ["E0141"], "{call}: {d:?}");
    }
}

#[test]
fn limit_checks_its_input_function_and_seed() {
    let items = "fn lim(new: f64, old: f64) -> f64 { new }\nfn lim3(new: f64, old: f64, k: f64) -> f64 { new }";
    let t = ElectricalSource::local_types(items, "let x = limit(a, |new, old| new); let y = limit(a, |new, old| lim(new, old), 0.6); let z = limit(a, lim); let w = limit(a, lim, 1.0);", &["x", "y", "z", "w"]);
    assert!(t.iter().all(|t| *t == CheckedType::F64), "{t:?}");

    // The input function has the type `fn(f64, f64) -> f64`.
    let (src, d) = ElectricalSource::diagnostics(items, "let x = limit(a, |new| new);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "|new| new");
    let (src, d) = ElectricalSource::diagnostics(items, "let x = limit(a, lim3);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "lim3");
    // The seed is an `f64`, and what is limited is a carrier (§14.7.1).
    let (src, d) = ElectricalSource::diagnostics(items, "let x = limit(a, lim, true);");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    let (src, d) = ElectricalSource::diagnostics(items, "let x = limit(v(a), lim);");
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0187".to_string()], "v(a)"));
}

#[test]
fn a_core_primitive_in_a_fn_is_e0450() {
    // the name is the one the msl-typeck proofs cite: since SM-23 the core modules are `E0350` in a `fn` and `ac_stim` stands there
    let (src, d) = ElectricalSource::diagnostics("fn f(x: f64) -> f64 { noise(x, None) }", "let y = f(1.0);");
    // `noise` is a core module: a placement in a `fn` is `E0350` (§14 errors, §8.3.4).
    assert_eq!(CheckedSource::codes(&d), ["E0350"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "noise(x, None)");

    // `ac_stim` in a `fn` called from `analog` stands there (SM-23, user-approved 2026-12-22)
    let src = ElectricalSource::source("fn f() -> f64 { ac_stim(1.0) }", "let y = f();");
    assert_eq!(CheckedSource::codes(&CheckedSource::diagnostics(&src)), Vec::<String>::new());

    // In a closure as well.
    let (src, d) = ElectricalSource::diagnostics("", "let y = limit(a, |new, old| noise(new, None));");
    assert_eq!(CheckedSource::codes(&d), ["E0350"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "noise(new, None)");

    // The environment is allowed everywhere.
    let src = ElectricalSource::source("fn vt() -> f64 { temperature().unwrap_or(1.0) * gmin() }", "let y = vt();");
    let design = CheckedSource::design_of(&src);
    Types::check(&design, "Top").expect("environment functions in a fn");
}

#[test]
fn the_std_vt_checks_clean() {
    // `vt` reads `temperature()` (the core table) and the constants `BOLTZMANN_CONSTANT` and `ELEMENTARY_CHARGE`.
    let design = Design::builder().source("top.msl", "use std::analog::vt;\nmodule Top() { }\nanalog for Top { let x = vt(300.15); }").build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
    let reached: Vec<&str> = types.reached().iter().filter_map(|d| design.declaration_data(*d).name.as_ref().map(|n| n.text.as_str())).collect();
    for name in ["vt", "BOLTZMANN_CONSTANT", "ELEMENTARY_CHARGE"] {
        assert!(reached.contains(&name), "`{name}` is reached: {reached:?}");
    }
}

#[test]
fn bound_step_out_of_analog_is_refused_by_its_class_e0450() {
    // code-clarity T107 (S12): `bound_step` is a function of `std::core::analog`, judged by its stage, no longer by a
    // parse-time peek (`E0404`, `E0121`): a call in a reaction body is `E0450`, and since SM-23 (user-approved 2026-12-22) a
    // `fn` called from `analog` may call it
    let src = "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { bound_step(1.0); } }";
    let d = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&d), ["E0450"], "{src}: {:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    assert_eq!(CheckedSource::snippet(src, &d[0]), "bound_step(1.0)", "{src}");
    let src = "fn cap() { bound_step(1.0); }\nmodule Top(in clk: Bit) { }\nanalog for Top { cap(); }";
    assert_eq!(CheckedSource::standard_outcome(src), Vec::new());
}

#[test]
fn frequency_analysis_kinds_and_bound_step_type() {
    // FIX-09 to FIX-11 (§14.4, §14.10): `freq()` is an `f64`, `analysis(kind)` a `bool` for each
    // of `Analysis::Dc`, `Analysis::Transient`, `Analysis::Ac` and `Analysis::Noise`, and `bound_step(dt)` a statement
    // of `analog` that takes one `f64`.
    let t = ElectricalSource::local_types("", "let f = freq(); let d = analysis(Analysis::Dc); let tr = analysis(Analysis::Transient); let ac = analysis(Analysis::Ac); let n = analysis(Analysis::Noise); bound_step(1.0e-9);", &["f", "d", "tr", "ac", "n"]);
    assert_eq!(t, [CheckedType::F64, CheckedType::Bool, CheckedType::Bool, CheckedType::Bool, CheckedType::Bool]);

    let (src, d) = ElectricalSource::diagnostics("", "bound_step(true);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    let (_, d) = ElectricalSource::diagnostics("", "bound_step();");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);
    let (_, d) = ElectricalSource::diagnostics("", "let f = freq(1.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);
    // an argument that is no kind of analysis is a mismatch (§8.5.6)
    let (_, d) = ElectricalSource::diagnostics("", "let x = analysis(Some);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    // (the messages re-pinned by finding 28: the parameter's type is the whole rule)
    assert!(d[0].diagnostic.message.contains("expected `Analysis`, found `Option<T>`"), "{}", d[0].diagnostic.message);
    // and so is the name of a module (Appendix G.68)
    let (_, d) = ElectricalSource::diagnostics("module Tran(a: Electrical) {}", "let x = analysis(Tran);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert!(d[0].diagnostic.message.contains("expected `Analysis`, found `module `Tran``"), "{}", d[0].diagnostic.message);

    // §8.2.5: `freq()` is continuous, so a definition may not read it (`E0336`); `analysis(Analysis::Dc)` is
    // constant during an analysis (§14.4.1), so it may be read there.
    let allowed = "module Top(out b: Bit) { b = analysis(Analysis::Dc); }";
    let with_prelude = |src: &str| {
        let design = Design::builder().source("top.msl", src).build();
        assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
        design
    };
    assert!(Types::check(&with_prelude(allowed), "Top").is_ok(), "analysis(Analysis::Dc) is discrete");
    let refused = "module Top(out f: Bit<f64>) { f = freq(); }";
    let codes: Vec<String> = Types::check(&with_prelude(refused), "Top").expect_err("freq() is continuous").iter().map(|d| d.diagnostic.code.to_string()).collect();
    assert_eq!(codes, ["E0336"]);
}

#[test]
fn simparam_types_with_a_name_as_an_option() {
    // FIX-10 AC 4 moved: `simparam(name)` is an `Option<f64>` since analog-operators T23 and the user decision
    // of 2026-11-23 (AO-07): no default argument. A name that is no text is a mismatch.
    let (src, d) = ElectricalSource::diagnostics("", "let x = simparam(1.0);");
    assert_eq!(CheckedSource::codes(&d).len(), 1, "{d:?}");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1.0");
}

/// `limexp` (std `analog.msl`, §22.2.4) is a module with a result whose body hands `limit` a
/// closure: the closure's parameters are bindings the module walk must not refuse (D9). It is
/// checked over the real standard library, which the helpers above replace by an empty one.
#[test]
fn limexp_checks_with_its_closure_bindings() {
    let src = "module Top(a: Electrical) { }\nanalog for Top { let x = limexp(v(a) / 0.025); }";
    let design = Design::builder().source("top.msl", src).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("expected a clean check: {:?}", d.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
    assert_eq!(*types.local(CheckedSource::binding(&design, "x")).expect("x is typed"), CheckedType::F64);
}

/// The embedded standard library with the `#[stage(S)]` attribute of a core function replaced.
struct MarkedCore;

impl MarkedCore {
    /// The declaration of `ddt` in `core.msl` with the stage `std` gives it.
    const DDT: &'static str = "#[stage(continuous)]\n    pub extern \"intrinsic\" fn ddt<";

    /// The diagnostics of checking `Top` of `src` over the library whose `ddt` is declared with `attribute` instead.
    fn diagnostics(attribute: &str, src: &str) -> Vec<DesignDiagnostic> {
        Self::with_attribute(MarkedCore::DDT, &format!("{attribute}\n    pub extern \"intrinsic\" fn ddt<"), src)
    }

    /// The diagnostics of checking `Top` of `src` over the library whose text `line` of `core.msl` reads `replacement`.
    fn with_attribute(line: &str, replacement: &str, src: &str) -> Vec<DesignDiagnostic> {
        let mut builder = Design::builder();
        for path in piperine_language::pom::StandardLibrary::paths() {
            let text = piperine_language::pom::StandardLibrary::file(path).expect("an embedded file");
            let text = if path == "std/core.msl" { text.replacen(line, replacement, 1) } else { text.to_string() };
            builder = builder.std_source(path.trim_start_matches("std/"), text);
        }
        let design = builder.source("top.msl", src).build();
        assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
        Types::check(&design, "Top").err().unwrap_or_default()
    }
}

#[test]
fn a_declared_stage_is_the_result_stage() {
    // `at` takes a discrete time (§13 rule 11). A result declared `#[stage(solve)]` reads the solve
    let src = "module Top(p: Electrical) { let e = at(ddt(p)); }";
    let found = MarkedCore::diagnostics("#[stage(solve)]", src);
    assert_eq!(CheckedSource::codes(&found), ["E0188"], "{found:?}");
    // a call of an item that declares its stage has the later of that stage and its inputs that write no limit: the carrier is a
    // reference and has no stage, so a result declared `#[stage(param)]` is one, whatever node it reads
    let found = MarkedCore::diagnostics("#[stage(param)]", src);
    assert!(found.is_empty(), "{found:?}");
    // an input that is an expression is folded in: `noise` declared so over `v(p)` is still `continuous`
    let marked = |attribute: &str, src: &str| MarkedCore::with_attribute("#[stage(continuous)]\n    pub extern \"intrinsic\" module noise(", &format!("{attribute}\n    pub extern \"intrinsic\" module noise("), src);
    let found = marked("#[stage(param)]", "module Top(p: Electrical) { let e = at(noise(v(p), None)); }");
    assert_eq!(CheckedSource::codes(&found), ["E0188"], "{found:?}");
    let found = marked("#[stage(param)]", "module Top(p: Electrical) { let e = at(noise(1.0, None)); }");
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn sm18_ac7_last_accepted_f64_e0187_fn_closure_over_carrier() {
    // SM-18 AC 7 (§14.15.1, §14.15.2): an `f64` in the place of the carrier is `E0187` wherever the call stands; over a carrier it is
    // a function, so a `fn` and a closure that receive a node may call it
    for (items, body) in [("", "let y = last_accepted(v(a) * 2.0);"), ("fn f(x: f64) -> f64 { last_accepted(x).unwrap_or(0.0) }", "let y = f(1.0);"), ("", "let g = |x: f64| last_accepted(x); let y = g(1.0);")] {
        let (_, found) = ElectricalSource::diagnostics(items, body);
        assert_eq!(CheckedSource::codes(&found), ["E0187"], "{items} {body}: {found:?}");
    }
    let src = "module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { let y = last_accepted(1.0); } }";
    let found = CheckedSource::standard_expected_diagnostics(src);
    assert_eq!(CheckedSource::codes(&found), ["E0187"], "{found:?}");
    for src in [
        "module Top(p: Electrical) { }\nanalog for Top { let y = last_accepted(p, gnd); }",
        "fn before<N: Continuous>(p: N) -> f64 { last_accepted(p).unwrap_or(potential(p)) }\nmodule Top(p: Electrical) { }\nanalog for Top { let y = before(p); }",
        "module Top(p: Electrical) { }\nanalog for Top { let before = |n: Electrical| last_accepted(n).unwrap_or(v(n)); let y = before(p); }",
    ] {
        assert_eq!(CheckedSource::standard_outcome(src), Vec::new(), "{src}");
    }
}

#[test]
fn a_probe_given_an_expression_is_e0187_at_the_expression() {
    // §5.3.12: the value of an expression has no carrier; in the place of `b` it is no node, a mismatch
    for (body, code, at) in [
        ("let x = potential(v(a) * 2.0);", "E0187", "v(a) * 2.0"),
        ("let x = v(1.0);", "E0187", "1.0"),
        ("let x = v(a, 1.0);", "E0180", "1.0"),
    ] {
        let (src, found) = ElectricalSource::diagnostics("", body);
        assert_eq!(CheckedSource::codes(&found), [code], "{body}: {found:?}");
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{body}");
    }
}

#[test]
fn a_probe_of_a_value_is_e0187_and_names_the_signal_that_replaces_it() {
    // §5.3.12: a value stands where a probe reads a carrier, as where `ddt` does; the second node of a branch is no carrier of its
    // own bound, and a value there is the mismatch it was
    for (probe, code, at) in [("potential(v(n) * 2.0)", "E0187", "v(n) * 2.0"), ("v(1.0)", "E0187", "1.0"), ("v(n, 1.0)", "E0180", "1.0")] {
        let src = format!("module Top() {{ signal n: Electrical; }}\nanalog for Top {{ i(n) +> v(n) - {probe}; }}\n");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), [code], "{probe}: {found:?}");
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{probe}");
        assert_eq!(found[0].diagnostic.help.as_deref().is_some_and(|help| help.contains("signal q: Tracked; potential(q) +> ")), code == "E0187", "{probe}: {found:?}");
    }
}

#[test]
fn name03_ac5_probe_call_checked_against_p_probe_bound() {
    // checked against the `P: Probe` bound of `ddx`, a probe call is the reference to its branch (a call of `potential`,
    // `flow`, `v`, `i`, or of a function whose body is one such call); anywhere else it is its `f64` value
    let items = "fn pr<N: Potential<Voltage>>(x: N) -> f64 { v(x) }";
    let clean = CheckedSource::diagnostics(&ElectricalSource::source(items, "let x = ddx(v(a), v(b)); let y = ddx(v(a) * v(a), i(a, b)); let z = ddx(v(a), potential(a, b)); let w = ddx(v(a), pr(b));"));
    assert_eq!(CheckedSource::codes(&clean), Vec::<String>::new(), "{:?}", clean.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    let value = ElectricalSource::local_types("", "let x = v(a); let y = x * 2.0;", &["x", "y"]);
    assert_eq!(value, [CheckedType::F64, CheckedType::F64], "a probe call outside the bound is its value");
    let (src, found) = ElectricalSource::diagnostics("", "let x = v(a); let e = ddx(v(a), x);");
    assert_eq!(CheckedSource::codes(&found), ["E0451"], "{src}");
    assert_eq!(CheckedSource::snippet(&src, &found[0]), "x");
}
