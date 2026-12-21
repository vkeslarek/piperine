//! One code per position (Part I §3 rule 0, P4.3, Appendix B.2.1): an expression later than the stage its position admits is
//! reported with the code of that position's row, whether it is written there or reached through a function, a `let`, a
//! closure or an operand, and the message names the chain. `E0122` is retired. Each task of the rows appends its own tests.

use piperine_language_fixtures::checked::CheckedSource;

/// A source checked over the embedded standard library, read by its first diagnostic.
struct PositionSource;

impl PositionSource {
    /// The code, the snippet and the message of the first diagnostic of checking `Top` of `src`; every diagnostic must carry
    /// that one code.
    fn refused(src: &str) -> (String, String, String) {
        let found = CheckedSource::standard_expected_diagnostics(src);
        let codes = CheckedSource::codes(&found);
        assert!(codes.iter().all(|code| *code == codes[0]), "{src}: {:?}", CheckedSource::messages(&found));
        (codes[0].clone(), CheckedSource::snippet(src, &found[0]).to_string(), found[0].diagnostic.message.clone())
    }

    /// Asserts that `src` is refused with `code` at `at`, the message naming each of `names`.
    fn assert_refused(src: &str, code: &str, at: &str, names: &[&str]) {
        let (found, snippet, message) = Self::refused(src);
        assert_eq!(found, code, "{src}: {message}");
        assert_eq!(snippet, at, "{src}");
        for name in names {
            assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}");
        }
    }
}

#[test]
fn stage03_ac1_expression_exceeds_stage_position_admits_report_code() {
    // STAGE-03 AC 1, §3 rule 0: the default of a param admits `const` and a param (row 7 †); an `analysis`-stage read there is
    // `E0323` and a later one `E0321`, written in place, through a function, through a `let` the function binds, through a
    // closure and as an operand, and the message names the chain from the position to what sets the stage
    let items = "fn env() -> Option<f64> { temperature() }\nfn bound() -> Option<f64> { let t = temperature(); t }\nfn clock() -> f64 { now() }\n";
    PositionSource::assert_refused(&format!("{items}module Top() {{ t: Option<f64> = temperature(); }}"), "E0323", "temperature()", &[]);
    PositionSource::assert_refused(&format!("{items}module Top() {{ t: Option<f64> = env(); }}"), "E0323", "env()", &["env", "temperature"]);
    PositionSource::assert_refused(&format!("{items}module Top() {{ t: Option<f64> = bound(); }}"), "E0323", "bound()", &["bound", "t", "temperature"]);
    PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = 1.0 + clock(); }}"), "E0321", "1.0 + clock()", &["clock", "now"]);
    PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = {{ let f = |x: f64| x + now(); f(1.0) }}; }}"), "E0321", "{ let f = |x: f64| x + now(); f(1.0) }", &["f", "now"]);
    let (_, _, message) = PositionSource::refused(&format!("{items}module Top() {{ k: f64 = clock(); }}"));
    assert!(message.contains("the default of a param admits at most `const` (a param read there is structural)") && message.contains("`solve`") && message.contains("row 7"), "{message}");
    // the initializer of a `const` admits `const` (row 1): `E0188`, the operand read through a function
    PositionSource::assert_refused(&format!("{items}const K: f64 = 2.0 * clock();\nmodule Top() {{ k: f64 = K; }}"), "E0188", "2.0 * clock()", &["clock", "now"]);
    // a function named as a value, given to a call or bound by a `let` and called, is read where it is called (B1 of the 5a
    // verification): the `const` that holds the call is `E0188`
    let apply = "fn apply<F: Fn() -> f64>(f: F) -> f64 { f() }\n";
    PositionSource::assert_refused(&format!("{apply}const C: f64 = apply(now);\nmodule Top() {{ k: f64 = C; }}"), "E0188", "apply(now)", &["now"]);
    PositionSource::assert_refused(&format!("{apply}const C: f64 = {{ let g = now; g() }};\nmodule Top() {{ k: f64 = C; }}"), "E0188", "{ let g = now; g() }", &["g", "now"]);
    // a read of that `const` is judged where the `const` is written, once
    let found = CheckedSource::standard_expected_diagnostics(&format!("{items}const K: f64 = clock();\nmodule Top() {{ k: f64 = K; }}"));
    assert_eq!(CheckedSource::codes(&found), ["E0188"], "{:?}", CheckedSource::messages(&found));
    // where the position admits the stage, the same calls check: a body `let` admits `continuous` (row 20), `analog` all
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ let a = clock(); let b = env(); }}\nanalog for Top {{ let c = clock(); }}"), "Top");
}

#[test]
fn stage03_ac2_not_raise_e0122_cases_carry_code_position() {
    // STAGE-03 AC 2, CODE-01 AC 1: each case `E0122` was raised for carries the code of its position instead: a `const` (row 1,
    // `E0188`), a param default (row 7, `E0321`), the `where` of a param (row 9, `E0318`) and of a module (row 9, `E0304`), the
    // initial value of a signal (row 10, `E0210`), a closure and a recursion read through; a function that reaches `emit`
    // called in a module body, or a function value that does given to a call or called, is the effect's `E0601` (rows 20 and 12)
    let items = "fn tick() -> f64 { now() }\nfn a(n: u8) -> f64 { if n == 0 { now() } else { b(n - 1) } }\nfn b(n: u8) -> f64 { a(n) }\nfn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\n";
    for (body, code, at) in [
        ("const C: f64 = tick();\nmodule Top() { k: f64 = C; }", "E0188", "tick()"),
        ("module Top() { k: f64 = tick(); }", "E0321", "tick()"),
        ("module Top() { k: f64 = 1.0 where tick() > 0.0; }", "E0318", "tick() > 0.0"),
        ("module Top() where tick() > 0.0 { }", "E0304", "tick() > 0.0"),
        ("module Top() { signal s: Bit<f64> = tick(); }", "E0210", "tick()"),
        ("module Top() { r: f64 = { let f = || b(3); f() }; }", "E0321", "{ let f = || b(3); f() }"),
        ("module Top() { let y = note(1.0); }", "E0601", "note(1.0)"),
        ("module Top(out q: Bit<f64>) { q = note(1.0); }", "E0601", "note(1.0)"),
        // a function value carries its effect to where it is called or given to a call (B3 of the 5a verification): a closure
        // given to a function, a closure called where it is written, a function named as a value
        ("fn run<F: Fn(f64) -> f64>(f: F) -> f64 { f(1.0) }\nmodule Top() { let y = run(|x| { emit(\"trace\", v: x); x }); }", "E0601", "run(|x| { emit(\"trace\", v: x); x })"),
        ("module Top() { let y = (|x: f64| { emit(\"trace\", v: x); x })(1.0); }", "E0601", "(|x: f64| { emit(\"trace\", v: x); x })(1.0)"),
        ("fn run<F: Fn(f64) -> f64>(f: F) -> f64 { f(1.0) }\nmodule Top() { let y = run(note); }", "E0601", "run(note)"),
    ] {
        let src = format!("{items}{body}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert!(!CheckedSource::codes(&found).iter().any(|found| found == "E0122"), "{src}: {:?}", CheckedSource::messages(&found));
        let (found, snippet, message) = PositionSource::refused(&src);
        assert_eq!((found.as_str(), snippet.as_str()), (code, at), "{src}: {message}");
    }
}

#[test]
fn stage03_ac3_function_impl_module_called_judge_what_reads() {
    // STAGE-03 AC 3, §3.1.4: a function of an `impl` on a module type is a function like any, judged at its call: one that reads
    // the solve is no error in itself, is the code of a param default where a param default calls it (`E0321`), and checks
    // where its call site admits the solve; one that reads the template's params checks in a param default (row 7 †)
    let items = "module Bsim4(d: Electrical) { vth0: f64 = 0.4; }\nimpl Bsim4 { fn late(self) -> f64 { now() } fn vth(self) -> f64 { self.vth0 } }\nconst N1: Bsim4 = Bsim4 { vth0: 0.3 };\n";
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ }}"), "Top");
    PositionSource::assert_refused(&format!("{items}module Top() {{ vt: f64 = N1.late(); }}"), "E0321", "N1.late()", &["late", "now"]);
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ vt: f64 = N1.vth(); let x = N1.late(); }}\nanalog for Top {{ let y = N1.late(); }}"), "Top");
}


#[test]
fn a_function_value_reaches_only_what_calls_it_or_is_given_it() {
    // STAGE-01 AC 1, STAGE-02 AC 2 (the 5a verification round 2, B5): a function value carries what its call reads and its
    // effect only where an expression yields it (a binding read, an `if` that chooses it, a field or element read of its
    // type, a call's result) and reaches a call that calls it or is given it. A compound that merely holds one gives nothing
    // to a read of its other parts: each of these is clean in a module body, with `note` emitting
    let items = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nfn id(x: f64) -> f64 { x }\nfn run<F: Fn(f64) -> f64>(f: F) -> f64 { f(1.0) }\n\
        fn pick() -> fn(f64) -> f64 { note }\nstruct G { f: fn(f64) -> f64, x: f64 }\n";
    for body in [
        "module Top() { let h = (note, 1.0); let y = id(h.1); }",
        "module Top() { let h = G { f: note, x: 1.0 }; let y = id(h.x); }",
        "module Top() { let h = [note, id]; let y = id(1.0) + h.len() as f64; }",
    ] {
        CheckedSource::assert_standard_top_clean(&format!("{items}{body}"), "Top");
    }
    // where the value is called, or given to a call, the effect is `E0601` at that call, naming the chain to `note`
    for (body, at) in [
        ("module Top() { let h = (note, 1.0); let y = (h.0)(1.0); }", "(h.0)(1.0)"),
        ("module Top() { let h = G { f: note, x: 1.0 }; let y = (h.f)(1.0); }", "(h.f)(1.0)"),
        ("module Top() { let y = pick()(1.0); }", "pick()(1.0)"),
        ("module Top() { let y = (if true { note } else { id })(1.0); }", "(if true { note } else { id })(1.0)"),
        ("module Top() { let f = note; let y = f(1.0); }", "f(1.0)"),
        ("module Top() { let g = note; let y = run(g); }", "run(g)"),
    ] {
        PositionSource::assert_refused(&format!("{items}{body}"), "E0601", at, &["note"]);
    }
    // the stage follows the same rule: a tuple that holds `now` gives nothing to a read of its other part in a param default
    // (row 7), and the part that is `now`, called there, is `E0321`
    let stage_items = "fn id(x: f64) -> f64 { x }\n";
    CheckedSource::assert_standard_top_clean(&format!("{stage_items}module Top() {{ k: f64 = {{ let h = (now, 1.0); id(h.1) }}; }}"), "Top");
    PositionSource::assert_refused(&format!("{stage_items}module Top() {{ k: f64 = {{ let h = (now, 1.0); (h.0)() }}; }}"), "E0321", "{ let h = (now, 1.0); (h.0)() }", &["h", "now"]);
}
