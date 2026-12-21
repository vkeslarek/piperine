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

    /// The codes and the first snippet and message of checking every item of `src` (a model), as `piperine check` does, so
    /// an item no module reaches (an unused `const`) is judged too.
    fn model_refused(src: &str) -> (Vec<String>, String, String) {
        let design = CheckedSource::standard_design_of(src);
        let found = piperine_language::types::Types::check_model(&design).err().unwrap_or_default();
        assert!(!found.is_empty(), "{src}: the model checks clean");
        (CheckedSource::codes(&found), CheckedSource::snippet(src, &found[0]).to_string(), found[0].diagnostic.message.clone())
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
    // STAGE-01 AC 1, STAGE-02 AC 2 (the 5a verification rounds 2 to 4, B5): the function values an expression holds are
    // tracked part by part, by the form of the expression and never its type. A literal, a binding, a block, an `if` or a
    // `match`, a call's result keeps them all; a field or element read keeps those under its part; a call is given every one
    // its arguments hold, at any depth, a method's receiver included (`self` is a copy of it, §3.1.10), and calls the one at
    // the path it calls. A read of a part that holds none holds nothing: each of these is clean in a module body, with
    // `note` emitting
    let items = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nfn id(x: f64) -> f64 { x }\nfn run<F: Fn(f64) -> f64>(f: F) -> f64 { f(1.0) }\n\
        fn pick() -> fn(f64) -> f64 { note }\nstruct G { f: fn(f64) -> f64, x: f64 }\n\
        fn run2(h: (fn(f64) -> f64, f64)) -> f64 { (h.0)(h.1) }\nfn rung(g: G) -> f64 { (g.f)(g.x) }\nfn mk() -> G { G { f: note, x: 1.0 } }\n\
        fn runn(h: ((fn(f64) -> f64, f64), f64)) -> f64 { ((h.0).0)(h.1) }\nfn runa(a: [fn(f64) -> f64; 2], k: usize) -> f64 { a[k](1.0) }\n\
        fn wrap() -> (fn(f64) -> f64, f64) { (note, 1.0) }\n\
        impl G { fn callit(self) -> f64 { (self.f)(self.x) } fn noop(self) -> f64 { self.x } }\n\
        trait Callit { fn callit2(self) -> f64; }\nimpl Callit for (fn(f64) -> f64, f64) { fn callit2(self) -> f64 { (self.0)(self.1) } }\n\
        fn outer() -> f64 { G { f: note, x: 1.0 }.callit() }\n";
    for body in [
        "module Top() { let h = (note, 1.0); let y = id(h.1); }",
        "module Top() { let h = G { f: note, x: 1.0 }; let y = id(h.x); }",
        "module Top() { let h = ((note, 1.0), 2.0); let y = id(h.1) + id((h.0).1); }",
    ] {
        CheckedSource::assert_standard_top_clean(&format!("{items}{body}"), "Top");
    }
    // a `return` in a closure returns from the closure, not from the function that writes it (round 4): `mkr` yields `id`
    let returns = "fn mkr() -> fn(f64) -> f64 { let c = |x: f64| -> fn(f64) -> f64 { return note; }; id }\nmodule Top() { let y = mkr()(1.0); }";
    CheckedSource::assert_standard_top_clean(&format!("{items}{returns}"), "Top");
    // where a held value is called, or given to a call (whole, or inside a compound), the effect is `E0601` at that call,
    // naming the chain to `note`
    for (body, at) in [
        ("module Top() { let h = (note, 1.0); let y = (h.0)(1.0); }", "(h.0)(1.0)"),
        ("module Top() { let h = G { f: note, x: 1.0 }; let y = (h.f)(1.0); }", "(h.f)(1.0)"),
        ("module Top() { let y = pick()(1.0); }", "pick()(1.0)"),
        ("module Top() { let y = (if true { note } else { id })(1.0); }", "(if true { note } else { id })(1.0)"),
        ("module Top() { let f = note; let y = f(1.0); }", "f(1.0)"),
        ("module Top() { let g = note; let y = run(g); }", "run(g)"),
        ("module Top() { let h = (note, 1.0); let y = run2(h); }", "run2(h)"),
        ("module Top() { let y = run2((note, 1.0)); }", "run2((note, 1.0))"),
        ("module Top() { let h = G { f: note, x: 1.0 }; let y = rung(h); }", "rung(h)"),
        ("module Top() { let y = rung(mk()); }", "rung(mk())"),
        ("module Top() { let y = runa([id, note], 1); }", "runa([id, note], 1)"),
        ("module Top() { let y = run2(wrap()); }", "run2(wrap())"),
        ("module Top() { let h = ((note, 1.0), 2.0); let y = ((h.0).0)(1.0); }", "((h.0).0)(1.0)"),
        ("module Top() { let h = ((note, 1.0), 2.0); let y = runn(h); }", "runn(h)"),
        ("module Top() { let h = ((note, 1.0), 2.0); let y = run2(h.0); }", "run2(h.0)"),
        ("module Top() { let y = { let h = (note, 1.0); h }.0(1.0); }", "{ let h = (note, 1.0); h }.0(1.0)"),
        // a method's receiver is given to the call like any argument (round 4): a method that calls the receiver's function,
        // and one that only holds it, as `keep(note)` does; `h.len()` over `[note, id]` was clean before round 4, when the
        // receiver was an exception, and is `E0601` by the one rule
        ("module Top() { let h = G { f: note, x: 1.0 }; let y = h.callit(); }", "h.callit()"),
        ("module Top() { let y = G { f: note, x: 1.0 }.callit(); }", "G { f: note, x: 1.0 }.callit()"),
        ("module Top() { let h = (note, 1.0); let y = h.callit2(); }", "h.callit2()"),
        ("module Top() { let y = outer(); }", "outer()"),
        ("module Top() { let h = G { f: note, x: 1.0 }; let y = h.noop(); }", "h.noop()"),
        ("module Top() { let h = [note, id]; let y = id(1.0) + h.len() as f64; }", "h.len()"),
        // a struct pattern binds each field to its part, as a tuple pattern binds each component (round 4)
        ("module Top() { let h = G { f: note, x: 1.0 }; let y = match h { G { f, x } => f(x) }; }", "f(x)"),
    ] {
        PositionSource::assert_refused(&format!("{items}{body}"), "E0601", at, &["note"]);
    }
    PositionSource::assert_refused(&format!("{items}module Top() {{ let h = [note, id]; let y = h.len(); }}"), "E0601", "h.len()", &["h", "note"]);
    let unused = format!("{items}const K: f64 = G {{ f: note, x: 1.0 }}.callit();\nmodule Top() {{ }}");
    let (codes, snippet, message) = PositionSource::model_refused(&unused);
    assert_eq!((codes, snippet.as_str()), (vec!["E0601".to_string()], "G { f: note, x: 1.0 }.callit()"), "{unused}: {message}");
    // the stage follows the same rule, in a param default (row 7) and in a `const` (row 1, unused): a part that holds no
    // function value reads nothing of the others; a held function called, or given to a call that calls it, is the code
    let stage_items = "fn id(x: f64) -> f64 { x }\nfn later() -> f64 { now() }\nfn st2(h: (fn() -> f64, f64)) -> f64 { (h.0)() }\n\
        struct L { f: fn() -> f64 }\nimpl L { fn callit(self) -> f64 { (self.f)() } }\n\
        trait Callit { fn callit2(self) -> f64; }\nimpl Callit for (fn() -> f64, f64) { fn callit2(self) -> f64 { (self.0)() } }\n";
    CheckedSource::assert_standard_top_clean(&format!("{stage_items}module Top() {{ k: f64 = {{ let h = (now, 1.0); id(h.1) }}; }}"), "Top");
    let unused = format!("{stage_items}const K: f64 = {{ let h = (later, 1.0); id(h.1) }};\nmodule Top() {{ }}");
    assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&unused)).is_ok(), "{unused}");
    for (value, names) in [
        ("{ let h = (now, 1.0); (h.0)() }", &["h", "now"][..]),
        ("st2((later, 1.0))", &["later", "now"][..]),
        ("{ let h = ((later, 1.0), 2.0); ((h.0).0)() }", &["h", "later", "now"][..]),
        ("L { f: later }.callit()", &["later", "now"][..]),
        ("{ let h = L { f: later }; h.callit() }", &["h", "later", "now"][..]),
        ("(later, 1.0).callit2()", &["later", "now"][..]),
        ("{ let L { f } = L { f: later }; f() }", &["f", "later", "now"][..]),
    ] {
        PositionSource::assert_refused(&format!("{stage_items}module Top() {{ k: f64 = {value}; }}"), "E0321", value, names);
        // an unused `const` is judged by the check of the model
        let src = format!("{stage_items}const K: f64 = {value};\nmodule Top() {{ }}");
        let (codes, snippet, message) = PositionSource::model_refused(&src);
        assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], value), "{src}: {message}");
        names.iter().for_each(|name| assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}"));
    }
}

#[test]
fn a_function_value_carries_what_its_call_yields() {
    // STAGE-01 AC 1, STAGE-02 AC 2 (the 5a verification round 5): every function value carries the function values a call
    // of it yields, a closure's as a named function's: its body and its own `return`s. A call that calls it holds them, so
    // calling what it returns reads what that reads. `mkr` returning `early` while its closure returns `later` is clean
    let items = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nfn id(x: f64) -> f64 { x }\nfn later() -> f64 { now() }\nfn early() -> f64 { 1.0 }\n";
    let clean = format!("{items}fn mkr() -> fn() -> f64 {{ let c = || -> fn() -> f64 {{ return later; }}; early }}\nconst K: f64 = mkr()();\nmodule Top() {{ }}");
    assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&clean)).is_ok(), "{clean}");
    // in an unused `const` (row 1), `E0188` at the call of the returned value, naming the chain to `later`
    for (definitions, value, names) in [
        ("fn mkr() -> fn() -> f64 { let c = || -> fn() -> f64 { return later; }; c() }\n", "mkr()()", &["mkr", "later", "now"][..]),
        ("fn mkr() -> fn() -> f64 { let c = || later; c() }\n", "mkr()()", &["mkr", "later", "now"][..]),
        ("", "{ let c = || later; c()() }", &["c", "later", "now"][..]),
        ("", "{ let c = |b: bool| -> fn() -> f64 { if b { return later; } early }; c(true)() }", &["c", "later", "now"][..]),
    ] {
        let src = format!("{items}{definitions}const K: f64 = {value};\nmodule Top() {{ }}");
        let (codes, snippet, message) = PositionSource::model_refused(&src);
        assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], value), "{src}: {message}");
        names.iter().for_each(|name| assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}"));
    }
    // the effect follows the same rule: `E0601` at the call in a module body, naming the chain to `note`
    let emits = format!("{items}fn mkr() -> fn(f64) -> f64 {{ let c = || -> fn(f64) -> f64 {{ return note; }}; c() }}\nmodule Top() {{ let y = mkr()(1.0); }}");
    PositionSource::assert_refused(&emits, "E0601", "mkr()(1.0)", &["mkr", "note"]);
}

#[test]
fn a_for_pattern_binds_an_element_of_what_it_iterates() {
    // STAGE-01 AC 1, STAGE-02 AC 2 (the 5a verification round 5): every binding form binds its part, and a `for` binds its
    // pattern to an element of what it iterates, as an array pattern binds its items. A call of a bound function value
    // reads what it reads; a part that holds none reads nothing: each of these is clean
    let items = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nfn id(x: f64) -> f64 { x }\nfn later() -> f64 { now() }\n\
        struct G { f: fn(f64) -> f64, x: f64 }\nstruct L { f: fn() -> f64 }\n";
    CheckedSource::assert_standard_top_clean(&format!("{items}fn sumit() -> f64 {{ let s = 0.0; for g in [id] {{ s = s + g(1.0); }} s }}\nmodule Top() {{ let y = sumit(); }}"), "Top");
    CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ k: f64 = {{ let s = 0.0; for (g, v) in [(later, 1.0)] {{ s = s + v; }} s }}; }}"), "Top");
    // the effect: `E0601` at the call of the function that loops, naming the chain to `note`
    for definition in [
        "fn sumit() -> f64 { let s = 0.0; for g in [note, id] { s = s + g(1.0); } s }",
        "fn sumit() -> f64 { let a = [G { f: note, x: 1.0 }, G { f: id, x: 2.0 }]; let s = 0.0; for G { f, x } in a { s = s + f(x); } s }",
    ] {
        PositionSource::assert_refused(&format!("{items}{definition}\nmodule Top() {{ let y = sumit(); }}"), "E0601", "sumit()", &["sumit", "note"]);
    }
    // the stage: `E0321` in a param default (row 7) and `E0188` in an unused `const` (row 1), naming the chain to `later`
    for (value, names) in [
        ("{ let s = 0.0; for g in [later] { s = s + g(); } s }", &["g", "later", "now"][..]),
        ("{ let s = 0.0; for (g, v) in [(later, 1.0)] { s = s + g(); } s }", &["g", "later", "now"][..]),
        ("{ let s = 0.0; for L { f } in [L { f: later }] { s = s + f(); } s }", &["f", "later", "now"][..]),
    ] {
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = {value}; }}"), "E0321", value, names);
        let src = format!("{items}const K: f64 = {value};\nmodule Top() {{ }}");
        let (codes, snippet, message) = PositionSource::model_refused(&src);
        assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], value), "{src}: {message}");
        names.iter().for_each(|name| assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}"));
    }
    let through = format!("{items}fn sumit() -> f64 {{ let a = [L {{ f: later }}, L {{ f: early }}]; let s = 0.0; for L {{ f }} in a {{ s = s + f(); }} s }}\nfn early() -> f64 {{ 1.0 }}\nconst K: f64 = sumit();\nmodule Top() {{ }}");
    let (codes, snippet, message) = PositionSource::model_refused(&through);
    assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], "sumit()"), "{through}: {message}");
    ["sumit", "later", "now"].iter().for_each(|name| assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}"));
}
