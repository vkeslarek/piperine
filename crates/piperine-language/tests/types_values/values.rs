//! Value expressions of `piperine_language::types` (and the edge cases of `let` and closures): literals, operators, `if`, blocks, `let`, calls, closures and the
//! method catalogue, one positive and one negative source per rule. Every source is a module
//! `Top` whose `analog` block holds the expressions under test.


use piperine_language::pom::{Design, BodyExpressionId, BodyExpressionKind, Reflect};
use piperine_ir::ValueMethod;
use piperine_language::types::{Callee, CalleeMethod, CheckedType, Types};
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::checked::CheckedSource;

/// A call of the function with optional slots (`OPTIONALS`), read back as the source of each slot's argument.
struct OptionalCall;

impl OptionalCall {
    /// The binding of the call `call` as the source text of each slot's argument (`None` for a slot
    /// left out), and the call's type.
    fn binding_of(call: &str) -> (Vec<Option<String>>, Option<CheckedType>) {
        let src = CheckedSource::source(OPTIONALS, &format!("let r = {call};"));
        let design = CheckedSource::design_of(&src);
        let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("expected a clean check: {:?}\n{src}", CheckedSource::codes(&d)));
        let expr = CheckedSource::expression_of(&design, &src, call);
        let slots = types.binding(expr).unwrap_or_else(|| panic!("no binding for `{call}`")).iter().map(|s| s.map(|e| src[design.expression_node(e).span.range()].to_string())).collect();
        (slots, types.value_type(expr).cloned())
    }

    fn some(text: &str) -> Option<String> {
        Some(text.to_string())
    }
}

#[test]
fn literals_are_f64_or_bool() {
    let t = CheckedSource::local_types("", "let a = 1.0; let b = 1.0_f64; let c = 2k; let d = 1e-14; let e = true; let f = false;", &["a", "b", "c", "d", "e", "f"]);
    assert_eq!(t, [CheckedType::F64, CheckedType::F64, CheckedType::F64, CheckedType::F64, CheckedType::Bool, CheckedType::Bool]);

    // An unsuffixed integer literal where `f64` is required is a type error, not a coercion.
    let (src, d) = CheckedSource::body_diagnostics("", "let x: f64 = 100;");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "100");
}

#[test]
fn operators_type_as_rust_types_them() {
    let t = CheckedSource::local_types(
        "",
        "let a = 1.0 + 2.0; let b = 1.0 - 2.0; let c = 1.0 * 2.0; let d = 1.0 / 2.0; let e = -1.0; \
         let f = 1.0 < 2.0; let g = 1.0 <= 2.0; let h = 1.0 > 2.0; let i = 1.0 >= 2.0; let j = 1.0 == 2.0; let k = 1.0 != 2.0; \
         let l = true && false; let m = true || false; let n = !true;",
        &["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n"],
    );
    assert!(t[..5].iter().all(|t| *t == CheckedType::F64));
    assert!(t[5..].iter().all(|t| *t == CheckedType::Bool));

    // Each operator refuses the other type.
    for body in ["let x = 1.0 + true;", "let x = true && 1.0;", "let x = !1.0;", "let x = -true;", "let x = 1.0 < true;"] {
        let (_, d) = CheckedSource::body_diagnostics("", body);
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{body}");
    }
}

#[test]
fn if_and_block_take_their_value_type() {
    let t = CheckedSource::local_types("", "let a = if true { 1.0 } else { 2.0 }; let b = { 1.0 }; let c = { let z = 1.0; }; let d = if 1.0 > 0.0 { true } else if false { false } else { true };", &["a", "b", "c", "d"]);
    assert_eq!(t, [CheckedType::F64, CheckedType::F64, CheckedType::Unit, CheckedType::Bool]);

    // The arms of an `if` have one type.
    let (src, d) = CheckedSource::body_diagnostics("", "let x = if true { 1.0 } else { false };");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "false");
}

#[test]
fn a_let_takes_its_initializer_type() {
    let t = CheckedSource::local_types("", "let a = true; let b = a; let c: f64 = 1.0; let d = c * 2.0;", &["a", "b", "c", "d"]);
    assert_eq!(t, [CheckedType::Bool, CheckedType::Bool, CheckedType::F64, CheckedType::F64]);
}

#[test]
fn a_mismatch_names_both_types() {
    let (src, d) = CheckedSource::body_diagnostics("", "let a = 1.0; let x: f64 = if a > 0.0 { a } else { true };");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    let message = &d[0].diagnostic.message;
    assert!(message.contains("f64") && message.contains("bool"), "{message}");

    // A `let` and its annotation.
    let (src, d) = CheckedSource::body_diagnostics("", "let x: bool = 1.0;");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "1.0");
    let message = &d[0].diagnostic.message;
    assert!(message.contains("f64") && message.contains("bool"), "{message}");
}

#[test]
fn diagnostics_come_in_source_order_one_per_expression() {
    let (src, d) = CheckedSource::body_diagnostics("", "let a: bool = 1.0; let b: f64 = true; let c: f64 = 1.0 + true;");
    assert_eq!(d.len(), 3, "{d:?}");
    let starts: Vec<usize> = d.iter().map(|d| d.diagnostic.span().start).collect();
    assert!(starts.windows(2).all(|w| w[0] < w[1]), "{starts:?}");
    assert_eq!([CheckedSource::snippet(&src, &d[0]), CheckedSource::snippet(&src, &d[1]), CheckedSource::snippet(&src, &d[2])], ["1.0", "true", "true"]);

    // One mistake inside nested parentheses is one diagnostic, not one per level.
    let (_, d) = CheckedSource::body_diagnostics("", "let x: f64 = ((true));");
    assert_eq!(d.len(), 1, "{d:?}");

    // `Top` is checked first, then `lower` (declared above it), so the worklist meets the
    // later span first; the sort puts them back in source order.
    let (src, d) = CheckedSource::body_diagnostics("fn lower() -> f64 { true }", "let a: bool = 1.0; let y = lower();");
    assert_eq!(d.len(), 2, "{d:?}");
    assert_eq!([CheckedSource::snippet(&src, &d[0]), CheckedSource::snippet(&src, &d[1])], ["true", "1.0"]);

    // Across files: the worklist goes top.msl, helper.msl, top.msl again.
    let design = PomSource::primitive_library(Design::builder())
        .source("top.msl", "mod helper;\npub fn g() -> f64 { true }\nmodule Top() { }\nanalog for Top { let a: bool = 1.0; let y = helper::f(); }")
        .source("helper.msl", "pub fn f() -> f64 { let z: bool = 1.0; super::g() }")
        .build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let d = Types::check(&design, "Top").expect_err("expected diagnostics");
    assert_eq!(d.len(), 3, "{d:?}");
    let files: Vec<_> = d.iter().map(|d| d.file).collect();
    assert!(files.windows(2).all(|w| w[0] <= w[1]), "{files:?}");
    let starts: Vec<usize> = d.iter().filter(|d| d.file == files[0]).map(|d| d.diagnostic.span().start).collect();
    assert!(starts.windows(2).all(|w| w[0] < w[1]), "{starts:?}");
}

const FUNCTIONS: &str = "fn half(a: f64) -> f64 { a / 2.0 }\nfn positive(a: f64) -> bool { a > 0.0 }\nfn apply(f: fn(f64, f64) -> f64, x: f64) -> f64 { x }\nfn fact(n: f64) -> f64 { if n <= 1.0 { 1.0 } else { n * fact(n - 1.0) } }";

#[test]
fn a_call_takes_its_declared_result() {
    let t = CheckedSource::local_types(FUNCTIONS, "let a = half(1.0); let b = positive(a);", &["a", "b"]);
    assert_eq!(t, [CheckedType::F64, CheckedType::Bool]);

    // The callee is recorded and the function is reached.
    let src = CheckedSource::source(FUNCTIONS, "let a = half(1.0);");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("clean");
    let half = design.function("half").expect("half").declaration().id();
    let call = (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).find(|e| matches!(design.expression_node(*e).kind, BodyExpressionKind::Call { .. }) && src[design.expression_node(*e).span.range()].starts_with("half(")).expect("a call");
    assert_eq!(types.callee(call), Some(Callee::Function(half)));
    assert!(types.reached().contains(&half));
    // The `apply` body is not reached: nothing calls it.
    assert!(!types.reached().contains(&design.function("apply").unwrap().declaration().id()));

    // Each argument is checked against its parameter, and the count is checked.
    let (src, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let a = half(true);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    // A wrong count is `E0141` (§3.2.6), no longer the plain mismatch.
    let (_, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let a = half(1.0, 2.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);
    let (_, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let a = half();");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);

    // A required parameter takes its argument by position: a named one is `E0140`, which the checker's one binder reports
    // (§3.2.9; the resolver links the name and judges nothing).
    let (_, named) = CheckedSource::body_diagnostics(FUNCTIONS, "let a = half(a: 1.0);");
    assert_eq!(CheckedSource::codes(&named), ["E0140"]);
}

#[test]
fn a_closure_takes_its_types_from_the_parameter() {
    let t = CheckedSource::local_types(FUNCTIONS, "let r = apply(|a, b| a + b, 2.0); let s = apply(|a: f64, b: f64| a * b, 2.0);", &["r", "s"]);
    assert_eq!(t, [CheckedType::F64, CheckedType::F64]);

    // The body is checked against the declared result.
    let (src, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let r = apply(|a, b| a > b, 2.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "a > b");
    // A parameter type written in the closure must be the declared one.
    let (src, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let r = apply(|a: bool, b| b, 2.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "bool");
    // And so must the parameter count.
    let (_, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let r = apply(|a| a, 2.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
}

#[test]
fn a_recursive_function_is_typed_from_its_signature() {
    let t = CheckedSource::local_types(FUNCTIONS, "let r = fact(5.0);", &["r"]);
    assert_eq!(t, [CheckedType::F64]);
    let src = CheckedSource::source(FUNCTIONS, "let r = fact(5.0);");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("clean");
    let fact = design.function("fact").unwrap().declaration().id();
    assert_eq!(types.reached().iter().filter(|d| **d == fact).count(), 1);
}

#[test]
fn a_closure_takes_its_parameter_types_from_where_it_stands() {
    // §1.5.14: written parameters type the closure wherever it stands (T16); one with no written
    // type and no expected function type is `E0181`, and a closure where a plain value is expected
    // is a mismatch.
    let (src, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let a = half(|x| x);");
    assert_eq!(CheckedSource::codes(&d), ["E0181"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "|x| x");
    let (src, d) = CheckedSource::body_diagnostics(FUNCTIONS, "let a = half(|x: f64| x);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "|x: f64| x");
}

#[test]
fn a_deferred_method_is_resolved() {
    // The M1 diode's own form: `(vd / nvt).exp()`, in a function the module calls.
    let items = "fn shockley(vd: f64, nvt: f64) -> f64 { (vd / nvt).exp() - 1.0 }";
    let src = CheckedSource::source(items, "let i = shockley(0.5, 0.026);");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("clean");
    let call = (0..design.expression_count()).map(|i| BodyExpressionId(i as u32)).find(|e| matches!(design.expression_node(*e).kind, BodyExpressionKind::MethodCall { .. })).expect("a method call");
    assert_eq!(types.method(call), Some(CalleeMethod::Numeric(ValueMethod::Exp)));
    assert_eq!(types.value_type(call), Some(&CheckedType::F64));

    // A method outside Appendix H.2 is `E0161` by name (CAT-01 AC 6).
    let (src, d) = CheckedSource::body_diagnostics("fn p(a: f64) -> f64 { a.cot() }", "let x = p(1.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0161"]);
    assert!(d[0].diagnostic.message.contains("cot"), "{}", d[0].diagnostic.message);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "cot");
}

#[test]
fn catalogue_methods_on_f64_are_f64() {
    let items = "fn all(a: f64) -> f64 { a.exp() + a.ln() + a.sqrt() + a.abs() + 2.0_f64.sqrt() }";
    let t = CheckedSource::local_types(items, "let r = all(1.0);", &["r"]);
    assert_eq!(t, [CheckedType::F64]);

    // A method takes no argument; a bool receiver has no `exp` row (`E0161`: H.3 is complete).
    // The count is `E0141` (§3.2.6), the code that replaces the plain mismatch for it (spec.md PI-06 AC 2).
    let (_, d) = CheckedSource::body_diagnostics("fn p(a: f64) -> f64 { a.exp(1.0) }", "let x = p(1.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);
    let (_, d) = CheckedSource::body_diagnostics("fn p(a: bool) -> f64 { a.exp() }", "let x = p(true);");
    assert_eq!(CheckedSource::codes(&d), ["E0161"]);
}

#[test]
fn the_std_pnjlim_checks_clean() {
    let design = Design::builder().source("top.msl", "use std::analog::pnjlim;\nmodule Top() { }\nanalog for Top { let r = pnjlim(0.7, 0.6, 0.026, 0.6); }").build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{:?}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
    let pnjlim = design.function("pnjlim").expect("std pnjlim").declaration().id();
    assert!(types.reached().contains(&pnjlim));
}

#[test]
fn an_unsupported_form_does_not_hide_an_independent_error() {
    // A generic function held by a `let` and never called is `E0181` (§1.4.4), and its body is checked as well.
    let (src, d) = CheckedSource::body_diagnostics("fn g<T>(x: f64) -> f64 { x + true }", "let x = g;");
    assert_eq!(CheckedSource::codes(&d), ["E0180", "E0181"]);
    assert!(d[1].diagnostic.message.contains("generic function"));
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");

    // A body that ends in a statement lacks its result whatever else it got wrong.
    let (src, d) = CheckedSource::body_diagnostics("fn f(a: f64) -> f64 { let y = a + true; }", "let z = f(1.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0180", "E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "{ let y = a + true; }");
    assert_eq!(CheckedSource::snippet(&src, &d[1]), "true");

    // A last statement that is not itself refused leaves the missing result its own error,
    // whatever it holds that is refused.
    let (src, d) = CheckedSource::body_diagnostics("fn f(a: f64) -> f64 { a % 2.0; }", "let z = f(1.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0180"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "{ a % 2.0; }");
}

#[test]
fn comparing_an_enum_without_partial_ord_is_e0180() {
    // FIX-07 AC 2: `<`, `<=`, `>` and `>=` over an enum that does not derive `PartialOrd`.
    for op in ["<", "<=", ">", ">="] {
        let (src, d) = CheckedSource::body_diagnostics("#[derive(Repr, PartialEq)]\nenum Md { Lo, Hi }", &format!("let x = Md::Lo {op} Md::Hi;"));
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{op}");
        // re-pinned (T559, H.10 rule 1): the refusal is the operator's, at the operation, and names the missing trait
        assert_eq!(CheckedSource::snippet(&src, &d[0]), format!("Md::Lo {op} Md::Hi"), "{op}");
        assert!(d[0].diagnostic.message.contains("`Md` has no `PartialOrd`"), "{}", d[0].diagnostic.message);
    }
    // FIX-07 AC 1: deriving `PartialOrd` types the comparison as `bool`.
    let got = CheckedSource::local_types("#[derive(Repr, PartialEq, PartialOrd)]\nenum Md { Lo, Hi }", "let a = Md::Lo < Md::Hi; let b = Md::Hi >= Md::Lo;", &["a", "b"]);
    assert_eq!(got, [CheckedType::Bool, CheckedType::Bool]);
}

/// The `f` of the fixtures: one required parameter and two optional ones.
const OPTIONALS: &str = "fn f(x: f64, y: Option<f64>, z: Option<f64>) -> f64 { x + y.unwrap_or(10.0) + z.unwrap_or(100.0) }";

#[test]
fn a_left_out_optional_argument_types() {
    // FIX-06 AC 1: trailing optional parameters left out; the call is the declared `f64` and the
    // binding leaves their slots empty.
    assert_eq!(OptionalCall::binding_of("f(1.0)"), (vec![OptionalCall::some("1.0"), None, None], Some(CheckedType::F64)));
    assert_eq!(OptionalCall::binding_of("f(1.0, 2.0)"), (vec![OptionalCall::some("1.0"), OptionalCall::some("2.0"), None], Some(CheckedType::F64)));
    // AC 4: `None` and `Some(v)` pass as they are.
    assert_eq!(OptionalCall::binding_of("f(1.0, None, Some(3.0))"), (vec![OptionalCall::some("1.0"), OptionalCall::some("None"), OptionalCall::some("Some(3.0)")], Some(CheckedType::F64)));
}

#[test]
fn a_named_optional_argument_types() {
    // FIX-06 AC 2: `z: 3.0` binds the last parameter and leaves `y` out; named arguments bind in
    // any order (`f(1.0, z: 3.0, y: 2.0)`); a plain value for an `Option<f64>` is `Some` of it (AC 3).
    assert_eq!(OptionalCall::binding_of("f(1.0, z: 3.0)"), (vec![OptionalCall::some("1.0"), None, OptionalCall::some("3.0")], Some(CheckedType::F64)));
    assert_eq!(OptionalCall::binding_of("f(1.0, z: 3.0, y: 2.0)"), (vec![OptionalCall::some("1.0"), OptionalCall::some("2.0"), OptionalCall::some("3.0")], Some(CheckedType::F64)));
    let src = CheckedSource::source(OPTIONALS, "let r = f(1.0, 2.0);");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").expect("a plain value for an Option");
    assert!(types.lifted(CheckedSource::expression_of(&design, &src, "2.0")).is_some(), "a plain value for an `Option<T>` is read as `Some`");
    assert!(!types.lifted(CheckedSource::expression_of(&design, &src, "1.0")).is_some(), "the required argument is no `Some`");
}

#[test]
fn a_named_argument_that_is_not_optional_or_bound_is_e0140() {
    // FIX-06 AC 5: a name that is no optional parameter, or that an earlier argument bound.
    // The message names the parameter the argument names.
    for (call, name, reason) in [
        ("f(x: 1.0)", "x", "no optional parameter"),
        ("f(1.0, w: 2.0)", "w", "no optional parameter"),
        ("f(1.0, 2.0, y: 3.0)", "y", "already bound"),
        ("f(1.0, z: 2.0, z: 3.0)", "z", "already bound"),
    ] {
        // the checker's one binder judges a named argument (§3.2.9), as for a method
        let (_, found) = CheckedSource::body_diagnostics(OPTIONALS, &format!("let r = {call};"));
        assert_eq!(CheckedSource::codes(&found), ["E0140"], "{call}");
        let message = &found[0].diagnostic.message;
        assert!(message.contains(&format!("`{name}`")) && message.contains(reason), "{call}: {message}");
    }
}

#[test]
fn a_wrong_argument_count_is_e0141() {
    // FIX-06 AC 6: too few positional arguments for the required parameters, or more arguments
    // than parameters, is E0141 naming the call, not the plain mismatch.
    for call in ["f()", "f(1.0, 2.0, 3.0, 4.0)"] {
        let (src, d) = CheckedSource::body_diagnostics(OPTIONALS, &format!("let r = {call};"));
        assert_eq!(CheckedSource::codes(&d), ["E0141"], "{call}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), call);
    }
}

#[test]
fn an_option_before_a_required_parameter_is_positional_only() {
    // FIX-06 AC 7 (§3.2.8): in `g(a: Option<f64>, b: f64)` `a` is not optional, so leaving it
    // out is E0141, and so is leaving out `b`; both given positionally is accepted, with `None`
    // or a plain value for `a`.
    let items = "fn g(a: Option<f64>, b: f64) -> f64 { b }";
    let (src, d) = CheckedSource::body_diagnostics(items, "let r = g(1.0);");
    assert_eq!((CheckedSource::codes(&d), CheckedSource::snippet(&src, &d[0])), (vec!["E0141".to_string()], "g(1.0)"));
    let (_, d) = CheckedSource::body_diagnostics(items, "let r = g();");
    assert_eq!(CheckedSource::codes(&d), ["E0141"]);
    CheckedSource::local_types(items, "let r = g(None, 2.0); let s = g(1.0, 2.0);", &["r", "s"]);
    // Named, `a` is not an optional parameter either: E0140 at the name (and the required `b` is
    // still unbound, E0141).
    let (src, d) = CheckedSource::body_diagnostics(items, "let r = g(a: 1.0);");
    assert!(CheckedSource::codes(&d).contains(&"E0140".to_string()), "{:?}", CheckedSource::codes(&d));
    assert!(d.iter().any(|d| d.diagnostic.code == "E0140" && CheckedSource::snippet(&src, d) == "a"), "at the name of the named argument");
}

#[test]
fn every_value_method_row_types_with_its_signature() {
    // CAT-01 AC 1 (Appendix H.2): 32 rows; `powi` takes an `i32`; `is_nan`, `is_finite` and
    // `is_infinite` give `bool`; every other row gives `f64`.
    use ValueMethod::*;
    let rows: [(&str, ValueMethod, CheckedType); 32] = [
        ("x.abs()", Abs, CheckedType::F64),
        ("x.sqrt()", Sqrt, CheckedType::F64),
        ("x.powf(y)", Powf, CheckedType::F64),
        ("x.powi(2)", Powi, CheckedType::F64),
        ("x.exp()", Exp, CheckedType::F64),
        ("x.ln()", Ln, CheckedType::F64),
        ("x.log10()", Log10, CheckedType::F64),
        ("x.log2()", Log2, CheckedType::F64),
        ("x.sin()", Sin, CheckedType::F64),
        ("x.cos()", Cos, CheckedType::F64),
        ("x.tan()", Tan, CheckedType::F64),
        ("x.asin()", Asin, CheckedType::F64),
        ("x.acos()", Acos, CheckedType::F64),
        ("x.atan()", Atan, CheckedType::F64),
        ("x.atan2(y)", Atan2, CheckedType::F64),
        ("x.sinh()", Sinh, CheckedType::F64),
        ("x.cosh()", Cosh, CheckedType::F64),
        ("x.tanh()", Tanh, CheckedType::F64),
        ("x.floor()", Floor, CheckedType::F64),
        ("x.ceil()", Ceil, CheckedType::F64),
        ("x.round()", Round, CheckedType::F64),
        ("x.trunc()", Trunc, CheckedType::F64),
        ("x.fract()", Fract, CheckedType::F64),
        ("x.min(y)", Min, CheckedType::F64),
        ("x.max(y)", Max, CheckedType::F64),
        ("x.clamp(y, 3.0)", Clamp, CheckedType::F64),
        ("x.signum()", Signum, CheckedType::F64),
        ("x.rem_euclid(y)", RemEuclid, CheckedType::F64),
        ("x.hypot(y)", Hypot, CheckedType::F64),
        ("x.is_nan()", IsNan, CheckedType::Bool),
        ("x.is_finite()", IsFinite, CheckedType::Bool),
        ("x.is_infinite()", IsInfinite, CheckedType::Bool),
    ];
    let lets: String = rows.iter().enumerate().map(|(i, (call, ..))| format!("let r{i} = {call}; ")).collect();
    let src = CheckedSource::source("", &format!("let x = 0.5; let y = 2.0; {lets}"));
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{:?}\n{src}", d.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>()));
    for (i, (call, method, ty)) in rows.iter().enumerate() {
        assert_eq!(types.local(CheckedSource::binding(&design, &format!("r{i}"))), Some(ty), "{call}");
        let at = (0..design.expression_count()).map(|e| BodyExpressionId(e as u32)).find(|e| matches!(design.expression_node(*e).kind, BodyExpressionKind::MethodCall { .. }) && src[design.expression_node(*e).span.range()] == **call).unwrap_or_else(|| panic!("{call}"));
        assert_eq!(types.method(at), Some(CalleeMethod::Numeric(*method)), "{call}");
    }
    // `powi` takes an `i32`: no candidate takes an `f64` exponent, `E0161` at the argument (§3.2.18; it was `E0180` until the
    // decision of 2026-12-24)
    let (src, d) = CheckedSource::body_diagnostics("", "let x = 0.5; let r = x.powi(2.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0161"]);
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "2.0");
}

#[test]
fn a_method_outside_value_method_on_f64_is_e0161() {
    // CAT-01 AC 6: `cot` is not a row of Appendix H.2; the closed catalogue refuses it naming
    // the method and `f64` (Appendix H rule 1).
    let (src, d) = CheckedSource::body_diagnostics("", "let x = 0.5; let y = x.cot();");
    assert_eq!(CheckedSource::codes(&d), ["E0161"]);
    let message = &d[0].diagnostic.message;
    assert!(message.contains("cot") && message.contains("`f64`"), "{message}");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "cot");
}

#[test]
fn an_as_between_types_without_a_row_is_e0182() {
    // §1.4.5: an `as` between two types that are not a row of the table is `E0182`, naming both types.
    let (src, d) = CheckedSource::body_diagnostics("", "let a = true as f64; let b = 1.5 as bool;");
    assert_eq!(CheckedSource::codes(&d), ["E0182", "E0182"], "{src}");
    assert!(d[0].diagnostic.message.contains("`bool`") && d[0].diagnostic.message.contains("`f64`"), "{}", d[0].diagnostic.message);
    assert!(d[1].diagnostic.message.contains("`f64`") && d[1].diagnostic.message.contains("`bool`"), "{}", d[1].diagnostic.message);
    assert_eq!(CheckedSource::snippet(&src, &d[1]), "1.5");
}

#[test]
fn a_call_through_a_function_value_with_the_wrong_arity_is_e0141() {
    // §3.2.6: the count of a call through a function value is `E0141` naming the expected and
    // found counts (PI-06 AC 2); a method call and a probe count the same way.
    let items = "fn through(f: fn(f64, f64) -> f64) -> f64 { f(1.0) }";
    let src = CheckedSource::source(items, "let a = through(|x, y| x + y);");
    let design = CheckedSource::design_of(&src);
    let d = Types::check(&design, "Top").expect_err("expected diagnostics");
    assert_eq!(CheckedSource::codes(&d), ["E0141"], "{src}");
    // re-pinned by T172: a function value binds by the one binder, whose `E0141` names the callee and its count
    assert_eq!(d[0].diagnostic.message, "`f` takes 2 argument(s), found 1");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "f(1.0)");
    let (src, d) = CheckedSource::body_diagnostics("", "let x = 0.5; let r = x.abs(1.0, 2.0);");
    assert_eq!(CheckedSource::codes(&d), ["E0141"], "{src}");
    // re-pinned when methods joined the one binder: a method binds by the one binder of every declared callable (CALL-01 AC 1), whose count names the
    // callee as a function's and a probe's do; it was the positional check of a function value
    assert!(d[0].diagnostic.message.contains("`abs` takes 0 argument(s), found 2"), "{}", d[0].diagnostic.message);
    // A probe with three nodes counts as a call does (PI-06 AC 6): it is a call of `v`, bound by the binder of every call.
    let src = "module Top(p: Electrical, q: Electrical) {\n    let a = v(p, q, p);\n}".to_string();
    let design = Design::builder().source("top.msl", &src).build();
    assert!(design.diagnostics().is_empty(), "the source must parse and resolve: {src}");
    let d = Types::check(&design, "Top").expect_err("expected diagnostics");
    assert_eq!(CheckedSource::codes(&d), ["E0141"], "{src}");
    assert!(d[0].diagnostic.message.contains("`v` takes 1 to 2 arguments, found 3"), "{}", d[0].diagnostic.message);
}

#[test]
fn a_mismatch_no_row_names_is_e0180_naming_both_types() {
    // Part I `E0180`: an expression whose type is not the one its position requires, and the
    // diagnostic names both types (PI-06 AC 1); the provisional `E0180` no longer exists.
    let (src, d) = CheckedSource::body_diagnostics("fn half(a: f64) -> f64 { a / 2.0 }", "let a = half(true); let b: bool = 1.0;");
    assert_eq!(CheckedSource::codes(&d), ["E0180", "E0180"], "{src}");
    assert_eq!(d[0].diagnostic.message, "mismatched types: expected `f64`, found `bool`");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "true");
    assert_eq!(d[1].diagnostic.message, "mismatched types: expected `bool`, found `f64`");
}

#[test]
fn a_param_hiding_a_function_is_e0180_with_a_note_at_the_function() {
    // Part I §3.5.4 (L20): a callee that is a param or a `let` of the module and not a
    // function, with a function of that name in an enclosing namespace, is `E0180` "expected a
    // function, found `<type>`" with a note at the function's declaration.
    for hider in ["half: f64 = 1.0;", "let half = 1.0;"] {
        let src = format!("fn half(a: f64) -> f64 {{ a / 2.0 }}\nmodule Top() {{ {hider} }}\nanalog for Top {{ let a = half(2.0); }}");
        let design = CheckedSource::design_of(&src);
        let d = Types::check(&design, "Top").expect_err("expected diagnostics");
        assert_eq!(CheckedSource::codes(&d), ["E0180"], "{hider}\n{src}");
        assert_eq!(d[0].diagnostic.message, "expected a function, found `f64`", "{hider}");
        assert_eq!(CheckedSource::snippet(&src, &d[0]), "half", "{hider}");
        let (note, _) = &d[0].diagnostic.secondary[0];
        assert_eq!(&src[note.range()], "half", "{hider}: the note stands at the declaration of the function");
        assert!(note.range().start < src.find("module Top").unwrap(), "{hider}: the note is on the `fn`");
    }
}

#[test]
fn include_str_outside_a_const_is_e0610() {
    // re-pinned (name kept, older ledgers cite it): `E0610` is retired. §20 rule 1 says `include_str` is legal wherever an
    // expression is, its result being `const` when its path is, so each of these positions checks with no diagnostic, and
    // the `P0001` "`include_str`" stays gone.
    let call = "include_str(\"data.txt\")";
    let analog = CheckedSource::source("", &format!("let a = {call};"));
    let module_let = format!("module Top() {{\n    let a = {call};\n}}");
    let fn_body = CheckedSource::source(&format!("fn read() -> f64 {{ let a = {call}; 1.0 }}"), "let x = read();");
    // `include_str` is a `std` function: the source is checked over the standard library. A `fn` body, an `analog` block and a
    // module body check. Re-pinned (T607): a `let` that binds the text in a module body was the refusal of a string bound by a
    // `let` (`P0001`); it binds the text as any value, which the elaborator reads (`bound_dispatch::a_literal_include_str_reads_the_file_anywhere`)
    for (position, src) in [("an `analog` let", &analog), ("a `fn` body", &fn_body), ("a module-body let", &module_let)] {
        assert!(CheckedSource::standard_outcome(src).is_empty(), "{position}: {src}");
    }
    // the default of a param is a position too: its text is a `str`, so the only fault is the type of the param
    let param_default = format!("module Top() {{ a: f64 = {call}; }}");
    let d = CheckedSource::standard_expected_diagnostics(&param_default);
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{param_default}");
    assert_eq!(CheckedSource::snippet(&param_default, &d[0]), call);
}

#[test]
fn include_str_in_a_const_is_a_str() {
    // §20 (PI-08 AC 1): in the initializer of a `const` item `include_str` is a `str`: the item
    // is read where a `str` is taken (the `msg` of a `sim` record) and nowhere else, and a
    // `const` of another type is the ordinary `E0180`.
    let src = "const T: str = include_str(\"data.txt\");\nmodule Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { emit(\"notes\", msg: T); } }";
    let design = Design::builder().source("top.msl", src).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let checked = Types::check(&design, "Top");
    assert!(checked.is_ok(), "an `include_str` const is a `str`: {src}\n{:?}", checked.err().map(|d| d.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>()));
    let (src, d) = CheckedSource::standard_body_diagnostics("const T: f64 = include_str(\"data.txt\");", "let a = T;");
    assert_eq!(CheckedSource::codes(&d), ["E0180"], "{src}");
    assert_eq!(CheckedSource::snippet(&src, &d[0]), "include_str(\"data.txt\")");
}

#[test]
fn a_borrow_outside_a_call_argument_is_not_e0102() {
    // PI-13, value-semantics V1 (G.71): `E0102` is retired, so a `&` in the position it used to
    // guard (outside a call argument) never raises it; the form is refused by another code or
    // by the parser, and the guard of spec codes lists no row for `E0102`.
    let src = CheckedSource::source("", "let x = 1.0; let r = &x;");
    let design = PomSource::with_traits(&src);
    let mut found = PomSource::codes(&design);
    if let Err(diagnostics) = Types::check(&design, "Top") {
        found.extend(CheckedSource::codes(&diagnostics));
    }
    assert!(!found.is_empty(), "a `&` outside a call argument is refused: {src}");
    assert!(found.iter().all(|code| code != "E0102"), "E0102 is retired (value-semantics V1): {found:?}");
}

#[test]
fn a_named_emitting_fn_where_emit_is_not_allowed_is_e0601() {
    // PI-12 AC 3 (§3 table, §6), re-pinned by spec-closure T211: a named function that reaches `emit`, called in a module body
    // or a const context, is `E0601` (the effect *emits*, Appendix B.2.1), as `emit` written there is, and the message names
    // the chain of functions; the same call is allowed in `analog` and in reactions (`types_events`). The test keeps its name,
    // which the ledgers of earlier features cite.
    let items = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nfn through(x: f64) -> f64 { note(x) }\n";
    for (src, at) in [
        (format!("{items}module Top() {{ let y = note(1.0); }}"), "note(1.0)"),
        (format!("{items}module Top() {{ let y = through(1.0); }}"), "through(1.0)"),
        (format!("{items}const C: f64 = note(1.0);\nmodule Top() {{ k: f64 = C; }}"), "note(1.0)"),
    ] {
        // `emit` is a `std` function: the source is checked over the standard library
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0601"], "{src}");
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{src}");
        let message = &found[0].diagnostic.message;
        assert!(message.contains("`note`") || message.contains("`through`"), "names the function: {message}");
        assert!(message.contains("`emit`"), "names the effect: {message}");
        assert!(!message.contains("emitting"), "the word `emitting` leaves the message: {message}");
    }
}

#[test]
fn a_named_solve_reading_fn_in_a_const_is_e0122() {
    // PI-12 AC 3 (§3 table): a named function that reads the solve (`now()`, directly or through another function), called in a
    // const context, was `E0122` naming the function and the class; since spec-closure T213 it is the code of the position
    // (Appendix B.2.1): `E0188` in the initializer of a `const` (row 1), `E0321` in a param default (row 7), the message naming
    // the chain and no class. The name of the test is kept, which the ledgers of earlier features cite; the call is allowed in
    // `analog`.
    let items = "fn clock() -> f64 { now() }\nfn later() -> f64 { clock() }\n";
    for (src, at, name, code) in [
        (format!("{items}const C: f64 = clock();\nmodule Top() {{ k: f64 = C; }}"), "clock()", "clock", "E0188"),
        (format!("{items}module Top() {{ k: f64 = later(); }}"), "later()", "later", "E0321"),
    ] {
        let design = CheckedSource::design_of(&src);
        let found = Types::check(&design, "Top").expect_err("the call is refused");
        assert_eq!(CheckedSource::codes(&found), [code], "{src}");
        assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{src}");
        let message = &found[0].diagnostic.message;
        assert!(message.contains(&format!("`{name}`")) && message.contains("`now`") && !message.contains("solve-reading"), "{message}");
    }
    let src = CheckedSource::source(items, "let t = clock();");
    Types::check(&CheckedSource::design_of(&src), "Top").expect("a solve-reading function is callable in `analog`");
}

/// A row of Appendix H with a call that exercises it, the type its position expects of the call, and what each name of its
/// declared signature stands for in that call.
struct ContractSample {
    /// The path of the row's declaration from the root of `std`.
    path: &'static str,
    call: &'static str,
    expected: &'static str,
    binds: [(&'static str, &'static str); 2],
}

impl ContractSample {
    /// The written return type with each bound name replaced by what the call gives it, name by name.
    fn declared_result(&self, written: &str) -> String {
        let mut result = String::new();
        let mut word = String::new();
        for character in written.chars().chain(std::iter::once(' ')) {
            if character.is_alphanumeric() || character == '_' {
                word.push(character);
                continue;
            }
            result.push_str(self.binds.iter().find(|(name, _)| *name == word).map_or(word.as_str(), |(_, bound)| bound));
            word.clear();
            result.push(character);
        }
        // `U?` is written for `Option<U>` (§1.2.9)
        match result.trim_end().strip_suffix('?') {
            Some(payload) => format!("Option<{payload}>"),
            None => result.trim_end().to_string(),
        }
    }
}

#[test]
fn name09_ac2_type_appendix_h_method_declared_signature_no() {
    // NAME-09 AC 2, H.7 and H.4: `fold`, `sum`, `zip` and `and_then` are typed from the signature the declaration writes, as any
    // generic method is: `A` of `fold` from `init` and the type its position expects, the element of `sum` by `Add` and `Zero`,
    // the argument of `zip` by `IntoIterator<U>` (an array, an integer range or an iterator) and the closure of `and_then` by any
    // `Fn`. The written result, with the call's types for the names of the signature, is what the checker gives, and no row has
    // another rule: a literal `init` is an inference variable, settled by the uses of `A` (§1.4.9), as for every generic call.
    let samples = [
        ContractSample { path: "sequences::Iterator::fold", call: "[1u8, 2].iter().fold(0, |acc, x| acc + x)", expected: ": u8", binds: [("A", "u8"), ("T", "u8")] },
        ContractSample { path: "sequences::Iterator::fold", call: "[1u8, 2].iter().fold(0.5, |acc, x| acc + (x as f64))", expected: "", binds: [("A", "f64"), ("T", "u8")] },
        ContractSample { path: "sequences::Iterator::sum", call: "[1u8, 2].iter().sum()", expected: "", binds: [("T", "u8"), ("U", "u8")] },
        ContractSample { path: "sequences::Iterator::sum", call: "[1.5, 2.5].iter().sum()", expected: "", binds: [("T", "f64"), ("U", "f64")] },
        ContractSample { path: "sequences::Iterator::zip", call: "[1u8, 2].iter().zip([1.5, 2.5].iter())", expected: "", binds: [("T", "u8"), ("U", "f64")] },
        ContractSample { path: "sequences::Iterator::zip", call: "[1u8, 2].iter().zip([1.5, 2.5])", expected: "", binds: [("T", "u8"), ("U", "f64")] },
        ContractSample { path: "sequences::Iterator::zip", call: "[1u8, 2].iter().zip(0u16..4)", expected: "", binds: [("T", "u8"), ("U", "u16")] },
        ContractSample { path: "option::Option::and_then", call: "Some(1u8).and_then(|x| Some(x + 1))", expected: "", binds: [("T", "u8"), ("U", "u8")] },
    ];
    for sample in &samples {
        let src = CheckedSource::source("", &format!("let r{} = {};", sample.expected, sample.call));
        let design = CheckedSource::design_of(&src);
        let declaration = design.std_crate().find(sample.path).expect("the row is declared in std").id();
        let function = design.declarations().into_iter().find(|decl| decl.id() == declaration).and_then(|decl| decl.as_function()).expect("a function");
        let written = function.return_type().expect("a declared result").text();
        let found = CheckedSource::local_type(&src, "r");
        assert_eq!(found.name(&design), sample.declared_result(written), "{}: `{}` declares `{written}`", sample.path, sample.call);
    }
    // a `sum` over elements with no `Add` and `Zero` is the unsatisfied bound of its `impl`
    CheckedSource::assert_refused(&CheckedSource::source("", "let r = [true, false].iter().sum();"), "E0187", "Add");
    // re-pinned (T539, §1.4.9): a literal `init` is an inference variable, which the closure's `acc + x` over `u8` settles at
    // `u8`, so the call checks clean and gives `u8`; before, the literal was `i32` where nothing expected a type (`E0180`)
    let source = CheckedSource::source("", "let r = [1u8, 2].iter().fold(0, |acc, x| acc + x);");
    assert_eq!(CheckedSource::local_type(&source, "r").name(&CheckedSource::design_of(&source)), "u8", "{source}");
    // a primitive's name is no function: `u8(1)` is the `E0180` of any call of a value that is no function
    CheckedSource::assert_refused(&CheckedSource::source("", "let r = u8(1);"), "E0180", "u8");
}

#[test]
fn name09_ac3_parse_table_parse_hex_table_model_logic() {
    // NAME-09 AC 3, §22.1.4, §22.2.15, §22.6.4: the five functions that read the characters of a `str` are typed from their
    // declarations, their const generics found from the type the position expects (or, for `table_model`, from the table), and
    // the text they read is known at stage `const`: a literal, a `const`, `include_str`, a local or a parameter bound to one.
    let items = "const ROM: [u8; 3] = parse_hex(\"0a 0b 0c\");\nconst ROWS: [(f64, f64); 2] = parse_table(\"1 2\\n3 4\\n\");\nconst WORD: str = \"1x0z\";\nconst TABLE: [(f64, f64); 2] = [(0.0, 0.0), (1.0, 2.0)];\n";
    let names = ["a", "b", "c", "d", "e", "f"];
    let types = CheckedSource::standard_local_types(items, "let a: Logic<4> = logic(WORD); let b = logic(\"10xz\"); let c = matches_bits(a, WORD); let d = table_model(0.5, TABLE, \"1L\"); let e = ROM; let f = ROWS;", &names);
    let design = CheckedSource::standard_design_of(&CheckedSource::source(items, ""));
    let expected = ["struct `L<4>`", "struct `L<4>`", "bool", "f64", "[u8; 3]", "[(f64, f64); 2]"];
    for ((name, ty), want) in names.iter().zip(&types).zip(expected) {
        assert_eq!(ty.name(&design), want, "{name}");
    }
    let refused = |body: &str, code: &str, words: &str| {
        let found = CheckedSource::standard_findings(&CheckedSource::source(items, body));
        assert_eq!(found.len(), 1, "expected one diagnostic, got {found:?}\n{body}");
        assert_eq!(found[0].0, code, "{found:?}\n{body}");
        assert!(found[0].1.contains(words), "`{}` does not name `{words}`\n{body}", found[0].1);
    };
    // a width the position gives is the one the pattern is held to; no position and no literal leaves `N` open
    refused("let a: Logic<2> = logic(\"10xz\");", "E0702", "4 characters");
    refused("let a = parse_hex(\"0a\");", "E0181", "type parameter `T` of `parse_hex`");
    // a text later than stage `const` is `E0188` wherever the call stands: its parameter is `#[stage(const)]` in `std`, a position
    // of row 5 of T1 (T620; re-pinned when the rows of the staged parameters became one, the words naming the parameter), whose message names the row and what the text reads. Re-pinned from the check keyed by function
    // (T620): `later` read no later value before (`"10"`, a const expression) and was refused for being a call; it now reads
    // `now()`, so the text is `continuous`, and the message names the chain, not the function
    let later = "fn later(x: f64) -> str { if now() > x { \"10\" } else { \"01\" } }\n";
    let refused = |body: &str| {
        let found = CheckedSource::standard_findings(&CheckedSource::source(&format!("{items}{later}"), body));
        assert_eq!(found.len(), 1, "expected one diagnostic, got {found:?}\n{body}");
        assert_eq!(found[0].0, "E0188", "{found:?}\n{body}");
        for words in ["the argument of the parameter `", "` admits at most `const`", "it reads `now` through `later`", "row 5"] {
            assert!(found[0].1.contains(words), "`{}` does not name `{words}`\n{body}", found[0].1);
        }
    };
    refused("let a: [u8; 1] = parse_hex(later(1.0));");
    refused("let a: [(f64, f64); 1] = parse_table(later(1.0));");
    refused("let a: Logic<2> = logic(later(1.0));");
    refused("let a: Logic<2> = logic(\"10\"); let b = matches_bits(a, later(1.0));");
    refused("let d = table_model(0.5, TABLE, later(1.0));");
    // a text of stage `const` is admitted, whatever its form: a call of a function that reads no later value
    let constant = "fn word() -> str { \"1x0z\" }\n";
    assert_eq!(CheckedSource::standard_findings(&CheckedSource::source(&format!("{items}{constant}"), "let a: Logic<4> = logic(word());")), Vec::<(String, String)>::new());
}

#[test]
fn eval04_ac4_enum_has_explicit_discriminants_accept_sparse_negative() {
    // EVAL-04 AC 4 (§1.3.7, §2 rule 5): a sparse or a negative discriminant is accepted under `#[repr(uN)]`, with `N` up to 128,
    // and `E0904` above 128; without it the discriminants are 0 to V - 1 and a sparse or a negative one is `E0111`.
    let enum_with = |repr: &str, variants: &str| format!("#[derive(Repr)]\n{repr}enum Op {{ {variants} }}\nfn f(o: Op) -> u8 {{ 0 }}");
    for (repr, variants) in [
        ("#[repr(u8)]\n", "A = 0, B = 0x80"),
        ("#[repr(u8)]\n", "A = -1, B = 0"),
        ("#[repr(u8)]\n", "A = -128, B = 255"),
        ("#[repr(u4)]\n", "A = 3, B = 9, C"),
        ("#[repr(u64)]\n", "A = 1 << 40, B"),
        ("#[repr(u100)]\n", "A = 1 << 90, B = 0"),
        ("#[repr(u128)]\n", "A = 0, B = 5, C = -3"),
        ("", "A = 1, B = 0"),
        ("", "A, B, C = 2"),
        // the edges of `u128` and of the wide tags (T257 fix round): 2^128 - 1 is a discriminant, and the one above 2^127 - 1 is 2^127
        ("#[repr(u128)]\n", "A = 0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, B = 0"),
        ("#[repr(u128)]\n", "A = 0x7FFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, B"),
        ("#[repr(u128)]\n", "A = 1i128 << 127, B = 0"),
        ("#[repr(u128)]\n", "A = 0x7FFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, B = 0x8000_0000_0000_0000_0000_0000_0000_0000"),
        ("#[repr(u70)]\n", "A = 0x1_0000_0000_0000_0000 + 1, B = 0"),
        ("#[repr(u127)]\n", "A = -(1i128 << 126), B = 0"),
    ] {
        CheckedSource::assert_clean(&CheckedSource::source(&enum_with(repr, variants), "let h = f;"));
    }
    for (repr, variants, code, said) in [
        ("", "A, B = 2", "E0111", "`B` is sparse"),
        ("", "A = -1, B", "E0111", "`A` is negative"),
        ("", "A = 5", "E0111", "`A` is sparse"),
        ("#[repr(u8)]\n", "A = -129", "E0111", "does not fit"),
        ("#[repr(u8)]\n", "A = -1, B = 255", "E0111", "`B` has the discriminant 255"),
        ("#[repr(u2)]\n", "A = 0, B = 4", "E0111", "does not fit"),
        ("#[repr(u128)]\n", "A = 0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, B", "E0111", "`2^128`"),
        ("#[repr(u127)]\n", "A = -(1i128 << 126) - 1", "E0111", "does not fit"),
        ("#[repr(u128)]\n", "A = (0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFFu128 as UInt<130>) + 1", "E0111", "outside"),
        ("#[repr(u129)]\n", "A = 0", "E0904", "from 1 to 128"),
        ("#[repr(u255)]\n", "A = 0", "E0904", "from 1 to 128"),
        ("#[repr(u256)]\n", "A = 0", "E0904", "from 1 to 128"),
        ("#[repr(u257)]\n", "A = 0", "E0904", "from 1 to 128"),
        ("#[repr(u0)]\n", "A = 0", "E0904", "from 1 to 128"),
    ] {
        CheckedSource::assert_refused(&CheckedSource::source(&enum_with(repr, variants), "let h = f;"), code, said);
    }
}

#[test]
fn a_discriminant_of_a_wide_tag_is_the_value_a_cast_reads() {
    // EVAL-04 AC 4, T257 fix round: a tag of 128 levels keeps `2^128 - 1` and `0`, so `as u8` reads 255 and 0 where the checker
    // evaluates the cast (a length), never 0 and 1 (the discriminants were `i128`, and `2^128 - 1` was dropped)
    let enumeration = "#[derive(Repr)]\n#[repr(u128)]\nenum Op { A = 0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, B = 0 }\n";
    let clean = CheckedSource::source(enumeration, "let a: [f64; Op::A as u8 as usize] = [0.0; 255]; let b: [f64; Op::B as u8 as usize] = [];");
    CheckedSource::assert_clean(&clean);
    CheckedSource::assert_refused(&CheckedSource::source(enumeration, "let a: [f64; Op::A as u8 as usize] = [0.0; 0];"), "E0180", "mismatched");
}

#[test]
fn elab07_ac4_written_expression_type_range_full_t_expected_type() {
    // ELAB-07 AC 4 (§1.5.11): `..` is the range with neither bound; its element type is the type of the value `contains` seeks
    let asked = "module Top(in clk: Bit, in a: Bit<u8>, out d: Bit = false) { }\ndigital for Top { on clk.rise() { d <- (..).contains(a); } }\n";
    assert_eq!(CheckedSource::standard_findings(asked), []);
    // with no type given by anything it has none (§1.4.1)
    let alone = "module Top(in clk: Bit, out d: Bit = false) { }\ndigital for Top { on clk.rise() { let r = ..; d <- true; } }\n";
    let found = CheckedSource::standard_findings(alone);
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0181"], "{found:?}");
}

#[test]
fn an_array_length_wraps_at_its_operand_type() {
    // §1 rule 6, §1.5.18 to §1.5.21: integer operators wrap, so `255u8 + 1u8` is 0 and so is the length
    let (_, found) = CheckedSource::body_diagnostics("", "let a: [f64; 255u8 + 1u8] = [0.0; 256];");
    assert_eq!(CheckedSource::codes(&found), ["E0180"]);
}

#[test]
fn an_array_holds_at_most_two_to_the_thirty_second_elements() {
    // Appendix C.2.1: 2^32 elements are the limit of every array type and repeat literal, `E0104` past it. The lengths are only
    // checked here: no value of these arrays is made
    CheckedSource::assert_clean(&CheckedSource::source("fn first(a: [f64; 4294967296]) -> f64 { a[0] }\nfn made() -> f64 { let a = [0.0; 4294967296]; a[0] }", ""));
    for (length, count) in [("4294967297", "4294967297"), ("0usize - 1usize", "18446744073709551615")] {
        for (item, body) in [(format!("fn first(a: [f64; {length}]) -> f64 {{ 1.0 }}"), "let f = first;"), (format!("fn made() -> f64 {{ let a = [0.0; {length}]; 1.0 }}"), "let f = made;")] {
            CheckedSource::assert_refused(&CheckedSource::source(&item, body), "E0104", &format!("an array of {count} elements"));
        }
    }
}

/// A model writes `Range<T>` and `Iterator<T>` on a `let`, a parameter, a result and a struct field (H.9).
#[test]
fn elab06_ac2_range_t_iterator_t_written_type_model() {
    let items = "fn total(r: Range<u32>) -> u32 { r.sum() }\nfn count_of(i: Iterator<u32>) -> usize { i.count() }\n\
                 fn span() -> Range<u8> { 0u8..4u8 }\nstruct Span { r: Range<u8> }";
    let body = "let r: Range<u8> = 0u8..4u8; let i: Iterator<u32> = (0u32..4u32).map(|x| x + 1); let a = total(0u32..4u32); \
                let b = count_of((0u32..4u32).map(|x| x)); let c = span(); let d = Span { r: 0u8..4u8 }.r;";
    let found = CheckedSource::standard_local_types(items, body, &["r", "i", "a", "b", "c", "d"]);
    let bytes = CheckedType::Range { element: Box::new(CheckedType::UnsignedInteger(8)), iterable: true };
    let words = CheckedType::Iterator { element: Box::new(CheckedType::UnsignedInteger(32)), reversible: false };
    assert_eq!(found, [bytes.clone(), words, CheckedType::UnsignedInteger(32), CheckedType::UnsignedInteger(64), bytes.clone(), bytes]);
}
