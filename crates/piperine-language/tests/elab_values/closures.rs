//! Scope: the exits of a closure (docs/spec Part I §1.5.14, §1.5.15, Appendix H.10): a `return` and a `?` inside a closure leave
//! the closure with a value of its result type, never the function or the body around it, in a param value, an analog body and a
//! reaction. The values the bodies and reactions run to are read in `piperine-parity`'s `source_values` (`fixes.rs`).

use super::control::ThreePositions;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

/// The items of the tests: `Reading` with an `impl Try` whose `Break` gives the value itself, and `pick`, whose closures leave
/// early through a `return`, a `?` of an `Option` and a `?` of the `impl Try`.
struct ClosureExitItems;

impl ClosureExitItems {
    /// `pick()` is `r(2) + r(0.25) + 100 (o(Some 1) + o(None)) + 1000 (t(failed 3) + t(3))` = `10 + 0.5 + 100 (2 - 1) + 1000 (3 +
    /// 3.25)` = 6 360.5: `r` returns 10 above 1, `o` returns `None` for `None`, `t` returns the value of a failed reading.
    const ITEMS: &'static str = "struct Reading { ok: bool, value: f64 }\n\
        impl Try<f64, f64> for Reading { fn branch(self) -> ControlFlow<f64, f64> { if self.ok { ControlFlow::Continue(self.value) } else { ControlFlow::Break(self.value) } } }\n\
        fn pick() -> f64 {\n\
            let r = |y: f64| -> f64 { if y > 1.0 { return 10.0; } y * 2.0 };\n\
            let o = |q: Option<f64>| -> Option<f64> { let w = q?; Some(w + 1.0) };\n\
            let t = |m: Reading| -> f64 { m? + 0.25 };\n\
            r(2.0) + r(0.25) + 100.0 * (o(Some(1.0)).unwrap_or(-1.0) + o(None).unwrap_or(-1.0)) + 1000.0 * (t(Reading { ok: false, value: 3.0 }) + t(Reading { ok: true, value: 3.0 }))\n\
        }";
}

/// `return` and `?` (of a model's own `impl Try` and of an `Option`) inside a closure give the closure's value: the param
/// value folds to 6 360.5, and the analog body and the reaction lower each exit as the closure's own `return`, which `Ir::check`
/// admits inside a closure, the function around it returning only its tail.
#[test]
fn a_return_and_a_try_leave_the_closure_alone() {
    for (position, source) in ThreePositions::sources(ClosureExitItems::ITEMS, "pick()") {
        let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|refused| panic!("{position}: {refused:?}"));
        if position == "a param value" {
            let values: Vec<String> = ir.instance_at("Top.s").expect("the instance").params().iter().map(|value| value.to_string()).collect();
            assert_eq!(values, ["6360.5"], "{position}");
            continue;
        }
        let text = ir.print_structural();
        let lines: Vec<&str> = text.lines().skip_while(|line| !line.starts_with("fn pick(")).take_while(|line| !line.starts_with("instance ")).collect();
        let bound = |name: &str| lines.iter().find(|line| line.starts_with(&format!("  let {name} = |"))).copied().unwrap_or_else(|| panic!("{position}: no closure {name}: {text}"));
        assert_eq!(bound("r"), "  let r = |y| { if (y > 1.0) { (return 10.0 : ()) } else { () }; (y * 2.0) }", "{position}");
        // re-pinned by T250 (C148): the `?` of an `Option` is the call of its `Try::branch`, as the `?` of `Reading` is, and the
        // closure's `return` gives the `Break`'s `Option<f64>`; `Some` builds the enum
        let option = format!("t{}", ir.types().iter().position(|ty| ty.path == "std::option::Option<f64>").expect("`Option<f64>` is in the arena"));
        let branch = "\"std::option::Option<T>.std::traits::Try.branch::<T, std::option::Option<U>>::<f64, f64>\"(q)";
        let tested = "if matches!(branch, \"ControlFlow<f64, std::option::Option<f64>>\"::Continue)";
        let exits = format!("{{ (^7 as variant 0 .0 : f64) }} else {{ (return (^7 as variant 1 .0 : {option}) : f64) }} }}; (\"Option<f64>\"::Some((w + 1.0)) : {option})");
        assert!(bound("o").contains(&format!("let w = {{ let branch = {branch}; {tested} {exits}")), "{position}: {text}");
        assert!(bound("t").contains("\"Reading.std::traits::Try.branch::<f64, f64>\"(m)") && bound("t").contains("as variant 1 .0 : f64) : f64) } } + 0.25)"), "{position}: {text}");
        // the function returns its tail: every `return` is a closure's
        let tail = lines.iter().rev().find(|line| !line.trim().is_empty()).expect("the tail");
        assert!(tail.starts_with("  (((r(2.0) + r(0.25))") && !tail.contains("return"), "{position}: {text}");
    }
}

/// The designs of the closures chosen at run time (ELAB-01, COMPAT-02).
struct ChosenClosures;

impl ChosenClosures {
    /// `f` reassigns a closure under an `if`, `w` inside a `while`, `wrap` wraps it in itself (probe `q1c.msl`), `p` takes the
    /// one a `bool` chooses.
    const ITEMS: &'static str = "fn f(c: u8, x: u8) -> u8 { let g = |y: u8| y + 1; if c > 1 { g = |y: u8| y * 2; } g(x) }\n\
        fn w(n: u8) -> u8 { let g = |y: u8| y; let i = 0u8; while i < n { g = |y: u8| y + i; i += 1; } g(10) }\n\
        fn wrap(n: u8) -> u8 { let g = |x: u8| x; let i = 0u8; while i < n { g = |x: u8| g(x) + i; i += 1; } g(10) }\n\
        fn p(c: bool, x: u8) -> u8 { let g = if c { |y: u8| y + 3 } else { |y: u8| y * 3 }; g(x) }";

    /// A design whose `Top` holds the param `sel` and reacts with `body`.
    fn chosen_by_a_param(items: &str, body: &str) -> String {
        format!("{items}\nmodule Top(in clk: Bit, out q: Bit<u8> = 0) {{ sel: bool = true; }}\ndigital for Top {{ on clk.rise() {{ {body} }} }}")
    }

    /// Whether the param `sel` of `Top` of `ir` is structural.
    fn selector_is_structural(ir: &piperine_ir::Ir) -> bool {
        let top = ir.bodies().find(|body| body.name() == "Top").expect("Top");
        top.params().iter().find(|param| param.name == "sel").expect("the param `sel`").structural
    }
}

/// C105 (ELAB-01 AC 2): a closure reassigned under a run-time `if`, inside a `while`, wrapped in itself or chosen by a settable
/// param runs: each lowers as a dispatch over its leaves, the param stays settable, and the same source evaluated at elaboration
/// gives `f(2, 5) = 10`, `f(0, 5) = 6`, `w(3) = 10 + 2`, `w(0) = 10`, `wrap(7) = 10 + 0 + .. + 6 = 31` and `p(c, 4) = 7, 12`.
#[test]
fn elab01_ac2_closure_reassigned_under_run_time_reassigned_inside() {
    let body = "q <- f(q, 5) + w(q) + wrap(q) + p(sel, q);";
    let ir = SourceElaboration::ir(&ChosenClosures::chosen_by_a_param(ChosenClosures::ITEMS, body), "Top");
    for name in ["f", "w", "wrap", "p"] {
        let dispatched = ir.functions().filter(|function| function.name().starts_with(&format!("{name}$leaves"))).count();
        assert_eq!(dispatched, 1, "`{name}`: {}", ir.print_structural());
    }
    assert!(!ChosenClosures::selector_is_structural(&ir));
    for (call, expected) in [("f(2, 5)", "10"), ("f(0, 5)", "6"), ("w(3)", "12"), ("w(0)", "10"), ("wrap(7)", "31"), ("p(true, 4)", "7"), ("p(false, 4)", "12")] {
        let values = IrReading::param_values(&ElaborationForms::with_params(ChosenClosures::ITEMS, &format!("r: u8 = {call};")));
        assert_eq!(values, vec![expected.to_string()], "{call}");
    }
}

/// C106 (ELAB-01 AC 3): a capture takes the value the local had when the closure was made: `f(1)` is 2 though `k` is 5 by then,
/// in a param value and in a reaction, where the closure holds a copy of `k`.
#[test]
fn elab01_ac3_closure_captures_local_capture_value_local_had() {
    let items = "fn held() -> u8 { let k = 1u8; let f = |x: u8| x + k; k = 5; f(1u8) }";
    let values = IrReading::param_values(&ElaborationForms::with_params(items, "r: u8 = held();"));
    assert_eq!(values, vec!["2".to_string()]);
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- held();"), "Top");
    let text = IrReading::function_text(&ir, "held");
    assert!(text.contains("k$copy"), "{text}");
}

/// C107 (ELAB-01 AC 4): a chain of 2 000 environments passes the call depth of Appendix C.2. A required evaluation of it is
/// `E0104`; a run holds it as the recursion of the dispatch function, which the run bounds and fails `E0105` (run in
/// `piperine-api`, `bound_dispatch::a_call_chain_through_environments_past_the_call_depth_panics`).
#[test]
fn elab01_ac4_call_chain_through_environments_passes_call_depth() {
    let items = "fn chain(n: u16) -> u16 { let g = |x: u16| x; let i = 0u16; while i < n { g = |x: u16| g(x) + 1u16; i += 1u16; } g(0u16) }";
    let refused = SourceElaboration::run(&ElaborationForms::with_params(items, "r: u16 = chain(2000u16);"), "Top").expect_err("a chain past the call depth");
    assert_eq!(SourceElaboration::codes(&refused), ["E0104"]);
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- chain(q as u16) as u8;"), "Top");
    let dispatch = ir.functions().find(|function| function.name().starts_with("chain$leaves")).expect("the dispatch of the chain");
    let text = IrReading::function_text(&ir, dispatch.name());
    assert_eq!(text.matches(&format!("{}(", dispatch.name())).count(), 2, "its signature and the call of itself: {text}");
}

/// C376 (COMPAT-02 AC 2): a closure wrapped in a loop, an iterator built in a loop and a text chosen at run time keep running,
/// and the param that chooses one stays settable.
#[test]
fn compat02_ac2_while_closure_iterator_text_chosen_assigned_built() {
    let items = "fn wrap(n: u8) -> u8 { let g = |x: u8| x; let i = 0u8; while i < n { g = |x: u8| g(x) + i; i += 1; } g(10) }\n\
        fn sums(n: u8) -> u8 { let s = 0u8; let i = 0u8; while i < n { s += [1u8, 2u8].iter().map(|v| v + i).sum(); i += 1; } s }\n\
        fn label(c: bool) -> str { let s = if c { \"high\" } else { \"low\" }; s }";
    let ir = SourceElaboration::ir(&ChosenClosures::chosen_by_a_param(items, "q <- wrap(q) + sums(q) + (label(sel) == \"high\") as u8;"), "Top");
    assert!(!ChosenClosures::selector_is_structural(&ir));
    assert!(IrReading::function_text(&ir, "sums").contains("while (i < n)"), "{}", ir.print_structural());
}
