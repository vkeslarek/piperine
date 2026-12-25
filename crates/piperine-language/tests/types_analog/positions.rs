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

/// The const rows of T1 (rows 1 and 2): each written in place and reached through a `fn`.
mod const_rows {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    /// The sources of the const rows.
    struct ConstSource;

    impl ConstSource {
        /// Asserts that `src` is refused with `E0103` at `at`: a width the checker's folder does not reach is a width that is
        /// not a const expression, which Appendix B.2.1 row 2 and the Part I `E0103` row give `E0103`, said once.
        fn assert_unfolded_width(src: &str, at: &str) {
            let found = CheckedSource::standard_expected_diagnostics(src);
            let codes = CheckedSource::codes(&found);
            // re-pinned: Appendix B.2.1 row 2 gives a width that is not a const expression `E0103`, not `E0188`; the `P0001` that
            // said the same unfolded width again is gone, one fault is said once
            assert_eq!(codes, ["E0103"], "{src}: {:?}", CheckedSource::messages(&found));
            assert_eq!(CheckedSource::snippet(src, &found[0]), at, "{src}");
        }
    }

    #[test]
    fn pos01_ac1_initializer_const_array_length_bound_range_index() {
        // POS-01 AC 1, row 1: the initializer of a `const`, an array length, the bound of a range index, a const generic
        // argument, a discriminant and an argument of a `#[stage(const)]` parameter admit `const`, so a read of the run is
        // `E0188` whether it is written there or reached through a function, and the message names the chain
        let items = "fn clock() -> f64 { now() }\nfn count() -> usize { 3 }\n";
        PositionSource::assert_refused(&format!("{items}const K: f64 = now();\nmodule Top() {{ k: f64 = K; }}"), "E0188", "now()", &[]);
        PositionSource::assert_refused(&format!("{items}const K: f64 = clock();\nmodule Top() {{ k: f64 = K; }}"), "E0188", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}const K: f64 = 1.0 + 2.0 * clock();\nmodule Top() {{ k: f64 = K; }}"), "E0188", "1.0 + 2.0 * clock()", &["clock", "now"]);
        // the length of an array type, the bound of a range index and a const generic argument
        // re-pinned (T244, EVAL-02 AC 2, P3.2): a call the checker did not fold was `E0188`; it is now typed, what it calls
        // checked, then evaluated, so `count()` is a length, a bound, a width and a discriminant as `3` is. A read of the run
        // through a function stays `E0188` (`E0103` for the width)
        // re-pinned by T257: the discriminants 3 and 4 are sparse, so the enum is written `#[repr(u3)]` (§1.3.7); the position is the one under test
        CheckedSource::assert_standard_top_clean(&format!("{items}#[repr(u3)] enum E {{ A = count(), B }}\nmodule Top() {{ a: [f64; count()] = [0.0; 3]; b: UInt<{{ count() }}> = 1; e: E = E::A; let c = [1, 2, 3]; let d = c[..count()]; }}"), "Top");
        // re-pinned: the fault is the length, not the whole type, where the judge of row 1 said the same fault a second time
        PositionSource::assert_refused(&format!("{items}module Top() {{ a: [f64; clock() as usize] = [0.0; 3]; }}"), "E0188", "clock() as usize", &[]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ let a = [1, 2, 3]; let b = a[..clock() as usize]; }}"), "E0188", "clock() as usize", &[]);
        ConstSource::assert_unfolded_width(&format!("{items}module Top() {{ a: UInt<{{ clock() as usize }}> = 1; }}"), "clock() as usize");
        // a discriminant that is an integer and no const expression is `E0188` (and `E0180` when no integer)
        PositionSource::assert_refused(&format!("{items}enum E {{ A = clock() as usize, B }}\nmodule Top() {{ e: E = E::A; }}"), "E0188", "clock() as usize", &[]);
        PositionSource::assert_refused("enum E { A = 1.5, B }\nmodule Top() { e: E = E::A; }", "E0180", "1.5", &[]);
        // the argument of a parameter written `#[stage(const)]`: the name of `simparam`
        PositionSource::assert_refused(&format!("{items}fn name() -> str {{ if now() > 0.0 {{ \"a\" }} else {{ \"b\" }} }}\nmodule Top() {{ let s = simparam(name()); }}"), "E0188", "name()", &["name", "now"]);
        // the `where` of a `fn` admits `const`, a false one is `E0127` and no stage
        PositionSource::assert_refused(&format!("{items}fn f(x: f64) -> f64 where clock() > 0.0 {{ x }}\nmodule Top() {{ k: f64 = f(1.0); }}"), "E0188", "clock() > 0.0", &["clock", "now"]);
        // where the position admits the stage, the same forms check: a module param is structural there (row 1 †)
        CheckedSource::assert_standard_top_clean("const N: usize = 4;\nmodule Top() { n: usize = 3; a: [f64; N] = [0.0; 4]; b: [f64; n] = [0.0; 3]; }", "Top");
    }

    #[test]
    fn pos01_ac2_integer_float_width_later_than_const_report() {
        // POS-01 AC 2, row 2: the width of `Int<W>`, `UInt<W>` and `Float<W>` admits `const`: a read of the run is `E0103`
        // as is one out of range, the code of the width and no stage (B.2.1 row 2)
        // re-pinned (T244, EVAL-02 AC 2, P3.2): `wide()` was a width the checker did not fold (`E0103`); it is now evaluated,
        // so `Int<{ wide() }>` is `Int<8>` and `Float<{ wide() }>` is `Float<8>`, out of range (`E0103`); a read of the run
        // through a function stays `E0103`
        let items = "fn wide() -> usize { 8 }\nfn clock() -> f64 { now() }\n";
        CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ a: Int<{{ wide() }}> = 1; }}"), "Top");
        PositionSource::assert_refused(&format!("{items}module Top() {{ a: Float<{{ wide() }}> = 1.0; }}"), "E0103", "Float<{ wide() }>", &[]);
        ConstSource::assert_unfolded_width(&format!("{items}module Top() {{ a: Int<{{ clock() as usize }}> = 1; }}"), "clock() as usize");
        PositionSource::assert_refused("module Top() { a: UInt<0> = 0; }", "E0103", "UInt<0>", &[]);
        PositionSource::assert_refused("module Top() { a: Float<48> = 0.0; }", "E0103", "Float<48>", &[]);
        CheckedSource::assert_standard_top_clean("module Top() { a: UInt<8> = 1; b: Float<32> = 0.0; }", "Top");
    }
}

/// The `include_str` row of T1 (row 6): its path admits `const`, and the call stands wherever an expression does.
mod include_str_row {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn pos01_ac4_argument_include_str_later_than_const_report() {
        // POS-01 AC 4, row 6: a path later than `const` is `E0611`, written in the position, reached through a function or a
        // `let`, and the message names the chain; `E0610` (outside a `const` item) is retired, so the call checks in a module
        // body, an `analog` block and a function
        let items = "fn pick() -> str { if now() > 0.0 { \"a\" } else { \"b\" } }\n";
        let top = "module Top() { let x = read(); }";
        PositionSource::assert_refused(&format!("{items}fn read() -> f64 {{ let t = include_str(pick()); 1.0 }}\n{top}"), "E0611", "pick()", &["pick", "now"]);
        PositionSource::assert_refused(&format!("fn read() -> f64 {{ let t = include_str(if now() > 0.0 {{ \"a\" }} else {{ \"b\" }}); 1.0 }}\n{top}"), "E0611", "if now() > 0.0 { \"a\" } else { \"b\" }", &["now"]);
        PositionSource::assert_refused(&format!("{items}fn read() -> f64 {{ let p = pick(); let t = include_str(p); 1.0 }}\n{top}"), "E0611", "p", &["pick", "now"]);
        // in the initializer of a `const` the path is a position inside a position: the initializer (row 1) and the path (row 6)
        // each report the excess they hold
        let src = format!("{items}const T: str = include_str(pick());\nmodule Top() {{ }}\nanalog for Top {{ let t = T; }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0188", "E0611"], "{:?}", CheckedSource::messages(&found));
        // where the path is a literal the call checks in a `const` and in a function called from a module body
        CheckedSource::assert_standard_top_clean(&format!("const T: str = include_str(\"a.txt\");\nfn read() -> f64 {{ let t = include_str(\"a.txt\"); 1.0 }}\n{top}"), "Top");
    }
}

/// The param default row of T1 (row 7) and the placements the table refuses.
mod param_default_row {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn pos01_ac5_default_param_later_than_const_report_e0321() {
        // POS-01 AC 5, row 7: the default of a param admits `const` (a param read there is structural): a later read is `E0321`,
        // `E0323` for an `analysis`-stage one, written in the default, through a function, a closure or an operand
        let items = "fn clock() -> f64 { now() }\nfn env() -> Option<f64> { temperature() }\n";
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = now(); }}"), "E0321", "now()", &[]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = clock(); }}"), "E0321", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = 2.0 * clock(); }}"), "E0321", "2.0 * clock()", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: Option<f64> = temperature(); }}"), "E0323", "temperature()", &[]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: Option<f64> = env(); }}"), "E0323", "env()", &["env", "temperature"]);
        PositionSource::assert_refused(&format!("{items}module Top(a: Electrical) {{ k: f64 = v(a); }}"), "E0321", "v(a)", &[]);
        CheckedSource::assert_standard_top_clean("module Top() { n: f64 = 3.0; k: f64 = n * 2.0; }", "Top");
    }

    #[test]
    fn pos01_ac6_module_placed_const_row_param_position_report() {
        // POS-01 AC 6, rows 1, 7 and 9: an instance placed in a const position or in the default of a param is `E0352`, the
        // code the "Places" cell names; a row that names none (the `where` of a module) reports the row's own code, once. A core
        // module is a placement too
        let items = "module Leaf(a: Electrical) { }\nconst N: usize = 3;\n";
        PositionSource::assert_refused(&format!("{items}module Top() {{ signal x: Electrical; k: f64 = Leaf(x); }}"), "E0352", "Leaf(x)", &["Leaf"]);
        PositionSource::assert_refused("module Top() { k: f64 = noise(1.0); }", "E0352", "noise(1.0)", &["noise"]);
        PositionSource::assert_refused("module Top() where noise(1.0) > 0.0 { }", "E0304", "noise(1.0)", &["noise"]);
        PositionSource::assert_refused("fn two(x: f64) -> f64 { x }\nmodule Top() { signal x: Electrical; k: f64 = two(noise(1.0)); }", "E0352", "noise(1.0)", &["noise"]);
        // a closure literal in the default is a position of row 24, and places nothing here
        CheckedSource::assert_standard_top_clean("module Top() { k: f64 = 1.0; }", "Top");
    }
}

/// The `param` rows of T1 (rows 8 to 10): a bound param value, the `where` of a param and the initial value.
mod param_rows {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn pos02_ac1_bound_param_value_placement_s_block_alias() {
        // POS-02 AC 1, row 8: a bound param value admits `param`: a read of the solve is `E0321` and an `analysis`-stage one
        // `E0323`, written in the block of a placement or of an alias or reached through a function, and an instance placed in
        // it is `E0352`
        let items = "module Leaf(a: Electrical) { gain: f64 = 1.0; }\nfn clock() -> f64 { now() }\nfn env() -> f64 { temperature().unwrap_or(1.0) }\nalias Fast = Leaf { gain: 2.0 };\n";
        let place = |value: &str| format!("{items}module Top() {{ signal n: Electrical; let l = Leaf {{ gain: {value} }}(n); }}");
        PositionSource::assert_refused(&place("now()"), "E0321", "now()", &[]);
        PositionSource::assert_refused(&place("clock()"), "E0321", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&place("2.0 * clock()"), "E0321", "2.0 * clock()", &["clock", "now"]);
        PositionSource::assert_refused(&place("env()"), "E0323", "env()", &["env", "temperature"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ signal n: Electrical; let l = Fast {{ gain: clock() }}(n); }}"), "E0321", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ signal n: Electrical; let l = Leaf {{ gain: noise(1.0) }}(n); }}"), "E0352", "noise(1.0)", &["noise"]);
        CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ k: f64 = 2.0; signal n: Electrical; let l = Leaf {{ gain: k * 3.0 }}(n); let m = Fast(n); }}"), "Top");
    }

    #[test]
    fn a_template_held_in_a_let_has_its_block_judged() {
        // POS-02 AC 1, §8.1.19: the block of a template held in a `let` and called is a position of row 8 like the block of a
        // placement: a probe or a read of the solve is `E0321`, and a value over the params is admitted
        let items = "module Leaf(a: Electrical) { gain: f64 = 1.0; }\nfn clock() -> f64 { now() }\n";
        let held = |value: &str| format!("{items}module Top() {{ k: f64 = 2.0; signal n: Electrical; let t = Leaf {{ gain: {value} }}; let l = t(n); }}");
        PositionSource::assert_refused(&held("v(n)"), "E0321", "v(n)", &["v"]);
        PositionSource::assert_refused(&held("clock()"), "E0321", "clock()", &["clock", "now"]);
        CheckedSource::assert_standard_top_clean(&held("k * 3.0"), "Top");
    }

    #[test]
    fn pos02_ac2_where_param_reads_later_param_carrier_probe() {
        // POS-02 AC 2, row 9: the `where` of a param reads this param and earlier ones: a later param, a carrier, a probe or
        // the solve is `E0318`, and a condition that is no `bool` too; a read through a function names the chain
        let items = "fn clock() -> f64 { now() }\n";
        PositionSource::assert_refused(&format!("{items}module Top(a: Electrical) {{ k: f64 = 1.0 where clock() > 0.0; }}"), "E0318", "clock() > 0.0", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}module Top(a: Electrical) {{ k: f64 = 1.0 where v(a) > 0.0; }}"), "E0318", "v(a) > 0.0", &["v"]);
        PositionSource::assert_refused(&format!("{items}module Top(in c: Bit<f64>) {{ k: f64 = 1.0 where c > 0.0; }}"), "E0318", "c > 0.0", &["c"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = 1.0 where later > 0.0; later: f64 = 2.0; }}"), "E0318", "later", &["later"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ k: f64 = 1.0 where k + 1.0; }}"), "E0318", "k + 1.0", &[]);
        CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ a: f64 = 1.0; k: f64 = 2.0 where k > a; }}"), "Top");
    }

    #[test]
    fn pos02_ac4_initial_value_signal_port_bundle_field_node() {
        // POS-02 AC 4, row 10: the initial value of a signal, a port or a node admits `param`: a read of the solve, a carrier
        // or a probe is `E0210` and an `analysis`-stage read is `E0323`, written there or reached through a function
        let items = "fn clock() -> f64 { now() }\nfn env() -> f64 { temperature().unwrap_or(1.0) }\n";
        PositionSource::assert_refused(&format!("{items}module Top() {{ signal s: Bit<f64> = clock(); }}"), "E0210", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ signal s: Bit<f64> = env(); }}"), "E0323", "env()", &["env", "temperature"]);
        PositionSource::assert_refused(&format!("{items}module Top(a: Electrical) {{ signal s: Bit<f64> = v(a); }}"), "E0210", "v(a)", &["v"]);
        PositionSource::assert_refused(&format!("{items}module Top(in c: Bit<f64>) {{ signal s: Bit<f64> = c; }}"), "E0210", "c", &["c"]);
        PositionSource::assert_refused(&format!("{items}module Top(out q: Bit<f64> = clock()) {{ }}"), "E0210", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}module Top() {{ signal n: Electrical = clock(); }}"), "E0210", "clock()", &["clock", "now"]);
        CheckedSource::assert_standard_top_clean(&format!("{items}module Top() {{ k: f64 = 2.0; signal s: Bit<f64> = k * 2.0; }}"), "Top");
    }
}

/// The `discrete` rows of T1 (rows 12 to 14): a definition and its `after`, an argument of an `in` port, the argument of `at`.
mod discrete_rows {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn pos03_ac1_definition_anonymous_definition_delay_after_later_than() {
        // POS-03 AC 1, row 12: a definition, an anonymous definition and the delay of its `after` admit `discrete`: a later
        // read is `E0336`, written there or reached through a `let` or a function, and the message names the chain
        let items = "fn clock() -> f64 { now() }\n";
        let top = |body: &str| format!("{items}module Top(p: Electrical, in x: Bit, out f: Bit<f64>) {{ {body} }}");
        let delayed = |body: &str| format!("{items}module Top(p: Electrical, in x: Bit, out s: Bit = false) {{ {body} }}");
        PositionSource::assert_refused(&top("f = v(p);"), "E0336", "v(p)", &["v"]);
        PositionSource::assert_refused(&top("f = clock();"), "E0336", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&top("let k = v(p) * 2.0; f = k;"), "E0336", "k", &["v"]);
        PositionSource::assert_refused(&delayed("s = x after clock();"), "E0336", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&delayed("s = x after v(p);"), "E0336", "v(p)", &["v"]);
        // a value input a definition of the callee reads is held by `types_modules/structure.rs`: the argument is the position
        CheckedSource::assert_standard_top_clean(&top("f = 2.0 * 3.0;"), "Top");
    }

    #[test]
    fn pos03_ac2_argument_port_later_than_discrete_report_e0316() {
        // POS-03 AC 2, row 13: the argument of an `in` port is an anonymous definition and admits `discrete`: a later read is
        // `E0316`, written there or reached through a `let` or a function
        let items = "fn clock() -> f64 { now() }\nmodule Child(in a: Bit<f64>) { }\n";
        let top = |body: &str| format!("{items}module Top(p: Electrical, in x: Bit<f64>) {{ {body} }}");
        PositionSource::assert_refused(&top("let c = Child(v(p));"), "E0316", "v(p)", &["v"]);
        PositionSource::assert_refused(&top("let c = Child(clock());"), "E0316", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&top("let k = v(p) * 2.0; let c = Child(k);"), "E0316", "k", &["v"]);
        CheckedSource::assert_standard_top_clean(&top("let c = Child(2.0 * x + 1.0);"), "Top");
    }

    #[test]
    fn an_argument_of_an_array_port_is_judged_as_one_of_a_single_port() {
        // POS-03 AC 2, row 13: an `in` port of an array takes an anonymous definition too, and admits `discrete` alone
        let items = "fn clock() -> f64 { now() }\nmodule Child(in a: [Bit<f64>; 2]) { }\n";
        let top = |body: &str| format!("{items}module Top(p: Electrical, in x: Bit<f64>) {{ {body} }}");
        PositionSource::assert_refused(&top("let c = Child([v(p), 1.0]);"), "E0316", "[v(p), 1.0]", &["v"]);
        PositionSource::assert_refused(&top("let c = Child([1.0, clock()]);"), "E0316", "[1.0, clock()]", &["clock", "now"]);
        PositionSource::assert_refused(&top("let k = [v(p), 1.0]; let c = Child(k);"), "E0316", "k", &["v"]);
        CheckedSource::assert_standard_top_clean(&top("let c = Child([2.0 * x, 1.0]);"), "Top");
    }

    #[test]
    fn pos03_ac3_argument_later_than_discrete_written_there_through() {
        // POS-03 AC 3, row 14: the argument of `at` admits `discrete`: a later read is `E0442`, written in the call, through a
        // `let` or a function, or read through a value input of the module that calls `at`
        let items = "fn clock() -> f64 { now() }\n";
        PositionSource::assert_refused(&format!("{items}module Top(p: Electrical) {{ let e = at(v(p)); }}"), "E0442", "v(p)", &["v"]);
        PositionSource::assert_refused(&format!("{items}module Top(p: Electrical) {{ let e = at(clock()); }}"), "E0442", "clock()", &["clock", "now"]);
        PositionSource::assert_refused(&format!("{items}module Top(p: Electrical) {{ let t = v(p) * 2.0; let e = at(t); }}"), "E0442", "t", &["v"]);
        CheckedSource::assert_standard_top_clean(&format!("{items}module Top(in x: Bit<f64>) {{ let e = at(x + 1.0); }}"), "Top");
    }
}

/// The `delay` row of T1 (row 15): the `td` of a `delay` that has no `max`.
mod delay_row {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn a_delay_td_written_with_a_none_max_is_e0452() {
        // row 15: `None` written as the `max` is the same as leaving it out
        let top = |call: &str| format!("module Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ v(o, gnd) +> {call}; }}");
        PositionSource::assert_refused(&top("delay(a, v(a, gnd) * 1n, None, b: gnd)"), "E0452", "v(a, gnd) * 1n", &["v"]);
        PositionSource::assert_refused(&top("delay(a, v(a, gnd) * 1n, (None), b: gnd)"), "E0452", "v(a, gnd) * 1n", &["v"]);
    }

    #[test]
    fn a_td_assigned_after_a_conditional_break_is_e0452() {
        // row 15 and §1.4.7: whether the statements of a loop after a `break` run is decided by the condition around it, so a
        // value assigned there is of that condition's stage
        let src = "module Top(a: Electrical, o: Electrical) { }\nanalog for Top { let lt = 1n; for q in 0..2 { if v(a, gnd) > 0.0 { break; } lt = 2n; } v(o, gnd) +> delay(a, lt, b: gnd); }";
        PositionSource::assert_refused(src, "E0452", "lt", &["lt", "v"]);
    }

    #[test]
    fn pos03_ac4_td_delay_whose_max_left_out_later() {
        // POS-03 AC 4, row 15: the `td` of a `delay` with no `max` admits `analysis`: a later read is `E0452`, written there or
        // reached through a `let` or a function; with a `max` the `td` is free, and an `analysis` read is allowed
        let items = "fn clock() -> f64 { now() }\n";
        let top = |call: &str| format!("{items}module Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ v(o, gnd) +> {call}; }}");
        PositionSource::assert_refused(&top("delay(a, v(a, gnd) * 1n, b: gnd)"), "E0452", "v(a, gnd) * 1n", &["v"]);
        PositionSource::assert_refused(&top("delay(a, clock(), b: gnd)"), "E0452", "clock()", &["clock", "now"]);
        CheckedSource::assert_standard_top_clean(&top("delay(a, v(a, gnd) * 1n, 1m, b: gnd)"), "Top");
        CheckedSource::assert_standard_top_clean(&top("delay(a, temperature().unwrap_or(1.0) * 1p, b: gnd)"), "Top");
    }
}

/// The selector row of T1 (row 16): judged at elaboration, where the branch of a contribution is known.
mod selector_rows {
    use piperine_language_fixtures::elaboration::SourceElaboration;

    /// Sources of a device `M(p, n)` placed in `Top`.
    struct SelectorSource;

    impl SelectorSource {
        /// A device `M(p, n)` with `analog` as its `analog` block and `items` ahead of it, placed in `Top`.
        fn device(items: &str, analog: &str) -> String {
            format!("{items}\nmodule M(p: Electrical, n: Electrical) {{ k: f64 = 1.0; }}\nanalog for M {{ {analog} }}\nmodule Top() {{ signal s: Electrical; let m = M {{ }}(s, gnd); }}")
        }

        /// The codes elaborating the device refuses it with, empty when it elaborates.
        fn codes(items: &str, analog: &str) -> Vec<String> {
            SourceElaboration::run(&Self::device(items, analog), "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default()
        }
    }

    #[test]
    fn pos03_ac5_selector_contribution_branch_has_potential_contribution_later() {
        // POS-03 AC 5, row 16: a selector later than `solve` (a probe) of a contribution to a branch that has a potential
        // contribution is `E0414`, written in the condition, through a `let` or through a function; the same selector between
        // the flow contributions of a branch with no potential one is clean
        let items = "fn hot(x: f64) -> bool { x > 0.5 }";
        for analog in ["if v(p) > 0.5 { v(p, n) +> 1.0; }", "let hot_probe = v(p) > 0.5; if hot_probe { v(p, n) +> 1.0; }", "if hot(v(p)) { v(p, n) +> 1.0; }", "v(p, n) +> 1.0; if hot(v(p)) { i(p, n) +> 1.0; }"] {
            assert_eq!(SelectorSource::codes(items, analog), ["E0414"], "{analog}");
        }
        assert!(SelectorSource::codes(items, "if hot(v(p)) { i(p, n) +> 1.0; } else { i(p, n) +> 2.0; }").is_empty());
        // a selector of stage `param` or earlier is no excess: both kinds enabled by one param are `E0415` at elaboration
        assert_eq!(SelectorSource::codes(items, "if k > 0.5 { v(p, n) +> 1.0; } if k > 0.5 { i(p, n) +> 1.0; }"), ["E0415"]);
        assert!(SelectorSource::codes(items, "if k > 0.5 { v(p, n) +> 1.0; } else { i(p, n) +> 1.0; }").is_empty());
    }
}

/// The `continuous` rows of T1 (rows 20 and 22) and the placements their "Places" cells refuse (rows 22 and 24).
mod continuous_rows {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn pos04_ac1_body_let_argument_value_input_result_expression() {
        // POS-04 AC 1, as SM-23 amends it (user-approved 2026-12-22): row 20 admits `linearized`, so `ac_stim` in a body `let`,
        // in the argument of an operand, in a result expression, in an input of a core module and in the contribution to the
        // signal `ddt` or `last_accepted` reads is legal, as in the `analog` block; a reaction body (row 22) is `E0450`, written there or reached
        // through a body `let`
        for body in [
            "module Top() { let x = ac_stim(1.0); }",
            "module Top() { signal s: Tracked; let x = ddt(s); }\nanalog for Top { potential(s) +> ac_stim(1.0); }",
            "module twice(x: f64) -> f64 { x * 2.0 }\nmodule Top() { let y = twice(ac_stim(1.0)); }",
            "module good() -> f64 { ac_stim(1.0) }\nmodule Top() { let y = good(); }",
            "module Top(p: Electrical) { let y = noise(ac_stim(1.0)); }",
            "module Top(p: Electrical) { signal s: Tracked; }\nanalog for Top { potential(s) +> ac_stim(1.0); let y = last_accepted(s); }",
            "module Top(p: Electrical) { }\nanalog for Top { let x = ac_stim(1.0); }",
        ] {
            CheckedSource::assert_standard_top_clean(body, "Top");
        }
        PositionSource::assert_refused("module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { bound_step(1.0); } }", "E0450", "bound_step(1.0)", &["bound_step"]);
        PositionSource::assert_refused("module Top(in clk: Bit) { let s = ac_stim(1.0); }\ndigital for Top { on clk.rise() { let x = s; } }", "E0450", "s", &[]);
    }

    #[test]
    fn pos04_ac2_module_placed_reaction_body_body_fn_method() {
        // POS-04 AC 2, rows 22 and 24: a module placed in a reaction body, or in the body of a `fn`, a method or a closure, an
        // event source (`at`) included, is `E0350`, at the placement, written there or through a `let`
        let items = "module Child() { }\nmodule Top(in clk: Bit, p: Electrical) { }\n";
        for (body, at) in [("let c = Child();", "Child()"), ("let t = at(1.0);", "at(1.0)")] {
            PositionSource::assert_refused(&format!("{items}digital for Top {{ on clk.rise() {{ {body} }} }}"), "E0350", at, &[]);
        }
        for (src, at) in [
            ("module Child() { }\nfn place() -> f64 { let c = Child(); 1.0 }\nmodule Top() { let x = place(); }", "Child()"),
            ("fn g() -> bool { let e = at(1.0); true }\nmodule Top() { let a = g(); }", "at(1.0)"),
            ("fn f(x: f64) -> f64 { noise(x, None) }\nmodule Top() { let y = f(1.0); }", "noise(x, None)"),
            ("module Child() { }\nmodule Top(p: Electrical) { }\nanalog for Top { let x = limit(p, |new, old| { let c = Child(); new }); }", "Child()"),
        ] {
            PositionSource::assert_refused(src, "E0350", at, &[]);
        }
    }
}

/// The port and statement rows of T1 (rows 21 and 23): kind checks, not stages. The judge reads no stage at a reference row, and
/// a trace in an `analog` block admits every stage, so each fault is said where its form is typed or parsed, once.
mod port_rows {
    use super::PositionSource;
    use piperine_language_fixtures::pom::PomSource;

    #[test]
    fn pos04_ac3_expression_stands_out_port_report_e0314_carrier() {
        // POS-04 AC 3, row 21: an expression at an `out` port is `E0314`, at a carrier port that is no `in` port `E0315`
        let items = "module Source(out q: Bit = false) { }\nmodule Pair(p: Electrical, n: Electrical) { }\n";
        PositionSource::assert_refused(&format!("{items}module Top(in x: Bit) {{ let a = Source(true); }}"), "E0314", "true", &[]);
        PositionSource::assert_refused(&format!("{items}module Top(in x: Bit) {{ let a = Source(x); }}"), "E0314", "x", &[]);
        PositionSource::assert_refused(&format!("{items}module Top(a: Electrical) {{ let r = Pair(1.0, gnd); }}"), "E0315", "1.0", &["p"]);
        PositionSource::assert_refused(&format!("{items}module Top(a: Electrical) {{ let r = Pair(a, true); }}"), "E0315", "true", &["n"]);
    }

    #[test]
    fn pos04_ac4_site_reached_analog_writes_sim_checks_report() {
        // POS-04 AC 4, row 23: a site reached from `analog` that writes `sim` or `checks` is `E0603`, written there or through a
        // `fn`; a trace on another stream is no such site
        let items = "fn guard(ok: bool) { require(\"g\", ok); }\nmodule Top(p: Electrical) { }\n";
        PositionSource::assert_refused(&format!("{items}analog for Top {{ require(\"n\", v(p) < 1.0); }}"), "E0603", "require(\"n\", v(p) < 1.0)", &[]);
        PositionSource::assert_refused(&format!("{items}analog for Top {{ guard(v(p) < 1.0); }}"), "E0603", "guard(v(p) < 1.0)", &[]);
        PositionSource::assert_refused(&format!("{items}analog for Top {{ emit(\"sim\", finish: true); }}"), "E0603", "emit(\"sim\", finish: true)", &[]);
    }

    #[test]
    fn pos04_ac5_written_block_wrong_kind_report_e0404_fn() {
        // POS-04 AC 5: `<-` or `+>` in a block of the wrong kind is `E0404`, `+>` in a `fn` is `E0121`, and a loose statement in
        // a `digital` block is `E0434`
        let items = "module Top(out q: Bit, p: Electrical) { }\n";
        for (src, code) in [
            (format!("{items}analog for Top {{ q <- true; }}"), "E0404"),
            (format!("{items}digital for Top {{ on q.rise() {{ i(p) +> 1.0; }} }}"), "E0404"),
            ("fn f(p: Electrical) { i(p) +> 1.0; }".to_string(), "E0121"),
            (format!("{items}digital for Top {{ q <- true; }}"), "E0434"),
        ] {
            let design = PomSource::build(&src);
            // the source is built with no library, so a type it names may be refused too: the code of the form is among them
            assert!(PomSource::codes(&design).contains(&code.to_string()), "{src}: {:?}", PomSource::codes(&design));
        }
    }
}

/// The row of the body of a function (row 24).
mod function_bodies {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn pos04_ac6_function_called_body_admit_what_call_site() {
        // POS-04 AC 6, row 24: a body admits what its call site admits (SM-23). A function that probes is no
        // error in itself (§3.1.4): called where `continuous` is admitted it checks, called in a definition (`discrete`) it is
        // `E0336` at the call, naming the function and the probe; a read of the solve called in a param default is `E0321`
        let probe = "fn level(a: Electrical) -> f64 { v(a) }\nfn clock() -> f64 { now() }\n";
        CheckedSource::assert_standard_top_clean(&format!("{probe}module Top(a: Electrical) {{ let x = level(a); }}\nanalog for Top {{ v(a) +> level(a); }}"), "Top");
        PositionSource::assert_refused(&format!("{probe}module Top(a: Electrical, out q: Bit<f64>) {{ q = level(a); }}"), "E0336", "level(a)", &["level", "v"]);
        PositionSource::assert_refused(&format!("{probe}module Top() {{ k: f64 = clock(); }}"), "E0321", "clock()", &["clock", "now"]);
        // a probe of anything in a function is no `E0450`, whether or not it is a handle: `potential(gnd)` called in `analog`
        CheckedSource::assert_standard_top_clean("fn level(a: Electrical) -> f64 { potential(gnd) }\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> level(o); }", "Top");
        // the stage `linearized` stands in a body when the call site admits it (SM-23, user-approved 2026-12-22): called from
        // `analog` or from a body `let` it checks; called from a reaction it is `E0450` at the call
        CheckedSource::assert_standard_top_clean("fn s() -> f64 { ac_stim(1.0) }\nmodule Top(p: Electrical) { let b = s(); }\nanalog for Top { v(p) +> s() + b; }", "Top");
        CheckedSource::assert_standard_top_clean("fn cap() { bound_step(1.0); }\nmodule Top(p: Electrical) { }\nanalog for Top { cap(); }", "Top");
        CheckedSource::assert_standard_top_clean("module Top(p: Electrical) { }\nanalog for Top { let f = |x: f64| ac_stim(x); v(p) +> f(1.0); }", "Top");
        PositionSource::assert_refused("fn s() -> f64 { ac_stim(1.0) }\nmodule Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { let x = s(); } }", "E0450", "s()", &["s", "ac_stim"]);
    }
}

/// The three forms of stage `linearized` (`ddx`, `ac_stim`, `bound_step`) and the positions that refuse or admit them.
mod linearized_forms {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    /// The forms of stage `linearized`, each as an expression of `f64` or a statement, with the name the message holds.
    const FORMS: [(&str, &str); 3] = [("ddx(v(p), v(p))", "ddx"), ("ac_stim(1.0)", "ac_stim"), ("bound_step(1.0)", "bound_step")];

    #[test]
    fn stage06_ac1_ddx_ac_stim_bound_step_written_body() {
        // STAGE-06 AC 1, as SM-23 amends it (user-approved 2026-12-22): `ddx`, `ac_stim` or `bound_step` written in a reaction,
        // or in the body of a `fn` a reaction calls, is `E0450`, at the form (the call, for the `fn`), naming it. Written in a
        // definition it is `E0336`, the code of its row 12, and its message names the first later part it reads
        for (form, name) in FORMS {
            let bound = form.starts_with("bound_step");
            let value = if bound { "{ bound_step(1.0); 1.0 }".to_string() } else { form.to_string() };
            let at = if bound { value.as_str() } else { form };
            PositionSource::assert_refused(&format!("module Top(in clk: Bit, p: Electrical) {{ }}\ndigital for Top {{ on clk.rise() {{ let x = {value}; }} }}"), "E0450", at, &[name]);
            PositionSource::assert_refused(&format!("fn f(p: Electrical) -> f64 {{ {value} }}\nmodule Top(in clk: Bit, p: Electrical) {{ }}\ndigital for Top {{ on clk.rise() {{ let x = f(p); }} }}"), "E0450", "f(p)", &[]);
            PositionSource::assert_refused(&format!("module Top(p: Electrical, out q: Bit<f64>) {{ q = {value}; }}"), "E0336", at, &[]);
        }
    }

    #[test]
    fn stage06_ac2_ddx_ac_stim_bound_step_written_statement() {
        // STAGE-06 AC 2, as SM-23 amends it: the same forms are legal in a statement of an `analog` block (as a statement, the
        // value of a `let`, the right side of a contribution, an input of `noise` and `white_noise`, the contribution to a signal `delay` and `last_accepted` read),
        // in a body `let`, in the argument of an operand, in the input of a core module placed in the body and in the body of
        // a `fn` called from the `analog` block or from a body `let` (rows 20, 23 and 24 of B.2.1)
        for (form, _) in FORMS {
            let value = if form.starts_with("bound_step") { "{ bound_step(1.0); 1.0 }" } else { form };
            let analog = format!("let x = {value}; v(p) +> {value}; let n = noise({value}); potential(s) +> {value}; let d = delay(s, 1n, 2n); let w = white_noise({value}); let l = last_accepted(s);");
            CheckedSource::assert_standard_top_clean(&format!("module Top(p: Electrical) {{ signal s: Tracked; }}\nanalog for Top {{ {analog} }}"), "Top");
            let body = format!("module twice(x: f64) -> f64 {{ x * 2.0 }}\nfn f(p: Electrical) -> f64 {{ {value} }}\nmodule Top(p: Electrical) {{ signal s: Tracked; let x = {value}; let y = twice({value}); let d = delay(s, 1n, 2n); let l = last_accepted(s); let z = f(p); }}\nanalog for Top {{ potential(s) +> {value}; v(p) +> x + y + d + f(p) + z; }}");
            CheckedSource::assert_standard_top_clean(&body, "Top");
        }
        CheckedSource::assert_standard_top_clean("module Top(p: Electrical) { }\nanalog for Top { bound_step(1.0); }", "Top");
    }

    #[test]
    fn sm23_ac4_reaction_reading_linearized_is_e0450() {
        // SM-23 AC 4: a reaction reads `ddx` written there, through a body `let` and through a `fn`: `E0450`, the code of row 22,
        // the one position left that refuses `linearized` (no small-signal sweep exists at an event instant)
        let items = "fn rate(p: Electrical) -> f64 { ddx(v(p) * v(p), v(p)) }\n";
        let top = |body: &str, reaction: &str| format!("{items}module Top(in clk: Bit, p: Electrical) {{ {body} }}\ndigital for Top {{ on clk.rise() {{ let x = {reaction}; }} }}");
        PositionSource::assert_refused(&top("", "ddx(v(p), v(p))"), "E0450", "ddx(v(p), v(p))", &["ddx"]);
        PositionSource::assert_refused(&top("let g = ddx(v(p) * v(p), v(p));", "g"), "E0450", "g", &[]);
        PositionSource::assert_refused(&top("", "rate(p)"), "E0450", "rate(p)", &[]);
        // `ac_stim` and `bound_step`, the two other small-signal functions, are refused there as `ddx` is
        PositionSource::assert_refused(&top("", "ac_stim(1.0)"), "E0450", "ac_stim(1.0)", &["ac_stim"]);
        PositionSource::assert_refused("module Top(in clk: Bit, p: Electrical) { }\ndigital for Top { on clk.rise() { bound_step(1.0); } }", "E0450", "bound_step(1.0)", &["bound_step"]);
    }
}

#[test]
fn a_late_cross_tolerance_has_its_code() {
    // POS-03, row 5 (D-3): the `ttol` and `etol` of `cross` are `#[stage(param)]`, so a value later than `param` is `E0444`
    // (not the `P0001` the elaborator once refused it with), written in the call, through a `let`, through a function or through
    // an `analysis`-stage read; a constant, a param and a function of params are clean
    let top = |items: &str, head: &str| format!("{items}module Top(in clk: Bit, p: Electrical, out level: Bit<f64> = 1.0) {{ tol: f64 = 1p; }}\ndigital for Top {{ on {head} {{ }} }}");
    let items = "fn later(x: f64) -> f64 { x + v(gnd) }\nfn scaled(x: f64) -> f64 { x * 2.0 }\n";
    for (head, at) in [
        ("cross(p, ttol: v(p))", "v(p)"),
        ("cross(p, gnd, 1p, v(p))", "v(p)"),
        ("cross(p, etol: level)", "level"),
        ("cross(p, ttol: temperature())", "temperature()"),
        ("cross(p, ttol: later(1p))", "later(1p)"),
        ("cross(p, etol: later(tol))", "later(tol)"),
    ] {
        PositionSource::assert_refused(&top(items, head), "E0444", at, &[]);
    }
    for head in ["cross(p, gnd, 1p, 1u)", "cross(p, ttol: tol)", "cross(p, gnd, scaled(tol), None)", "cross(p)"] {
        CheckedSource::assert_standard_top_clean(&top(items, head), "Top");
    }
}

#[test]
fn a_known_bad_cross_tolerance_is_e0510_at_elaboration() {
    // D-3, row 5: a `ttol` or `etol` known at elaboration that is not finite and positive is `E0510` there (Part V §17.3); a
    // positive one elaborates
    use piperine_language_fixtures::elaboration::SourceElaboration;
    let top = |head: &str| format!("module Top(in clk: Bit, p: Electrical) {{ }}\ndigital for Top {{ on {head} {{ }} }}");
    for head in ["cross(p, ttol: 0.0)", "cross(p, etol: -1.0)", "cross(p, gnd, 1p, 0.0)"] {
        let found = SourceElaboration::run(&top(head), "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default();
        assert_eq!(found, ["E0510"], "{head}");
    }
    assert!(SourceElaboration::run(&top("cross(p, gnd, 1p, 1u)"), "Top").is_ok());
}

/// The positions a value input leads to, and the faults the judge says once.
mod value_input_positions {
    use super::PositionSource;

    #[test]
    fn an_at_through_a_value_input_is_e0442() {
        // T605 (F3): the argument of a value input that the `at` of the callee reads is a position of row 14, as for a
        // definition (row 12): a probe given there is `E0442` at the argument, no `P0004` at elaboration
        let items = "module Det(x: f64) -> Event { at(x) }\nmodule Top(in clk: Bit, p: Electrical) { }\n";
        PositionSource::assert_refused(&format!("{items}digital for Top {{ on Det(v(p)) {{ }} }}"), "E0442", "v(p)", &[]);
    }

    #[test]
    fn a_fault_in_another_file_is_not_hidden_by_the_outer_first_skip() {
        // T602 (F1), T644: the faults already reported are keyed by file as well as by row and span; two files with a same-row
        // fault whose byte offsets nest (the second file's value inside the first's) say both
        use piperine_language::pom::{Design, StandardLibrary};
        use piperine_language::types::Types;
        let lib = "mod two;\nmodule One(in c: Bit) { }\ndigital for One { on c.rise() { let y = ac_stim(1.0) + 0.0 + 0.0 + 0.0 + 0.0 + 0.0 + 0.0 + 0.0 + 0.0; } }\n";
        let other = "// padding\nmodule Two(in c: Bit) { }\ndigital for Two { on c.rise() { let y = ac_stim(2.0); } }\n";
        let mut builder = Design::builder();
        for path in StandardLibrary::paths() {
            builder = builder.std_source(path.trim_start_matches("std/"), StandardLibrary::file(path).expect("an embedded file").to_string());
        }
        let design = builder.source("one.msl", lib).source("two.msl", other).build();
        let found = Types::check_model(&design).expect_err("both are refused");
        let codes: Vec<&str> = found.iter().map(|d| d.diagnostic.code.as_ref()).collect();
        assert_eq!(codes, ["E0450", "E0450"], "one per file: {found:?}");
        let spans: Vec<(usize, usize)> = found.iter().map(|d| (d.diagnostic.primary.0.start, d.diagnostic.primary.0.end)).collect();
        assert_ne!(found[0].file, found[1].file, "one per file: {found:?}");
        let (first, second) = if spans[0].1 - spans[0].0 > spans[1].1 - spans[1].0 { (spans[0], spans[1]) } else { (spans[1], spans[0]) };
        assert!(first.0 <= second.0 && second.1 <= first.1, "the second file's span {second:?} nests inside the first's {first:?}");
    }
}

/// One fault is said once.
mod one_fault_once {
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn the_e0103_of_a_width_names_the_width() {
        // T647: the `E0103` of a width that does not fold names the width and its row, not the words of a generic argument
        let found = FaultSource::diagnostics_of("fn clock() -> f64 { now() }\nmodule Top() { a: UInt<{ clock() as usize }> = 1; }");
        assert_eq!(found.iter().map(|(code, _, _)| code.as_str()).collect::<Vec<_>>(), ["E0103"], "{found:?}");
        assert!(found[0].2.contains("width") && found[0].2.contains("row 2") && !found[0].2.contains("generic argument"), "{}", found[0].2);
    }

    #[test]
    fn a_fault_already_said_is_not_the_chain() {
        // T645: the `E0450` at `y` says `ac_stim`; the one at `z` names the `ac_stim` written in it, not `y`
        let found = FaultSource::diagnostics_of("module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { let y = ac_stim(1.0); let z = y + ac_stim(2.0); } }");
        assert_eq!(found.iter().map(|(code, at, _)| (code.as_str(), at.as_str())).collect::<Vec<_>>(), [("E0450", "ac_stim(1.0)"), ("E0450", "y + ac_stim(2.0)")], "{found:?}");
        assert!(found[1].2.contains("`ac_stim`") && !found[1].2.contains("`y`"), "{}", found[1].2);
    }

    /// The sources of the single-fault cases.
    struct FaultSource;

    impl FaultSource {
        /// The codes of the diagnostics checking `src` gives, in order.
        fn codes_of(src: &str) -> Vec<String> {
            CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(src))
        }

        /// The code, the snippet and the message of each diagnostic checking `src` gives, in order.
        fn diagnostics_of(src: &str) -> Vec<(String, String, String)> {
            let found = CheckedSource::standard_expected_diagnostics(src);
            found.iter().map(|found| (found.diagnostic.code.to_string(), CheckedSource::snippet(src, found).to_string(), found.diagnostic.message.clone())).collect()
        }
    }

    #[test]
    fn a_continuous_let_in_a_param_default_is_said_once() {
        // T655 (T229 verification): a continuous `let` read in a param default is one fault, said by the position it stands at (row 7,
        // `E0321`) with the chain through `g`, and not again by the const read of it (`E0354`, §8.3.10): once per position
        let head = "module Top(a: Electrical) { let g = v(a) * 2.0; ";
        for (default, at) in [("g + 1.0", "g + 1.0"), ("g + g", "g + g"), ("[g, 1.0]", "[g, 1.0]")] {
            let src = format!("{head}q: {} = {default}; }}", if default.starts_with('[') { "[f64; 2]" } else { "f64" });
            let found = FaultSource::diagnostics_of(&src);
            assert_eq!(found.iter().map(|(code, _, _)| code.as_str()).collect::<Vec<_>>(), ["E0321"], "{src}: {found:?}");
            assert_eq!(found[0].1, at, "{src}");
            assert!(found[0].2.contains("`g`"), "the chain names `g`: {}", found[0].2);
        }
    }

    #[test]
    fn e0354_names_only_a_probe_that_is_there() {
        // T655 (merge-5 verification, later item 1): the continuous result `o` of `Some(later)` holds a function value and no
        // probe, so the one fault of the default is the `E0321` of what calling it reads, never an `E0354` that claims a probe
        let held = "fn later() -> f64 { now() }\nmodule Top() { let o = Some(later); q: f64 = if let Some(g) = o { g() } else { 0.0 }; }";
        assert_eq!(FaultSource::codes_of(held), ["E0321"], "{held}");
        // a `let` that does probe is the same one fault, said by its position with the chain through the `let`
        let probed = "module Top() { signal a: Electrical; let g = ddt(a); q: f64 = g; }";
        let found = FaultSource::diagnostics_of(probed);
        assert_eq!(found.iter().map(|(code, snippet, _)| (code.as_str(), snippet.as_str())).collect::<Vec<_>>(), [("E0321", "g")], "{found:?}");
        assert!(found[0].2.contains("`g`") && found[0].2.contains("`ddt`"), "{}", found[0].2);
    }

    #[test]
    fn a_value_input_default_is_said_once() {
        // T655 (merge-5 verification, later item 4): a default written on a value input is one fault (`E0311`); the `E0452` that a
        // `td` would add beside it, through a `max` the default gives, is derived from it and not said
        let lag = "module Lag(x: Electrical, t: f64, m: Option<f64> = Some(1u)) -> f64 { delay(x, t, m) }\n";
        let src = format!("{lag}module Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ v(o) +> Lag(a, v(a) * 1n); }}");
        let found = FaultSource::diagnostics_of(&src);
        assert_eq!(found.iter().map(|(code, _, _)| code.as_str()).collect::<Vec<_>>(), ["E0311"], "{found:?}");
        // v6a-check finding 5: a call that gives the input itself (`None`) is its own fault, a `td` read beside no `max`
        let src = format!("{lag}module Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ v(o) +> Lag(a, v(a) * 1n, None); }}");
        let found = FaultSource::diagnostics_of(&src);
        assert_eq!(found.iter().map(|(code, _, _)| code.as_str()).collect::<Vec<_>>(), ["E0311", "E0452"], "{found:?}");
    }

    #[test]
    fn a_fault_is_said_once() {
        // T604 (F4): a value already reported at its binding is not reported where it is read; a const generic argument and a
        // width that do not fold are one fault each (`E0188`, and `E0103` for the width, B.2.1 row 2), not that and the judge's,
        // and not a `P0001` besides
        // re-pinned by SM-23 (a body `let` admits `ac_stim`): the value is reported at its binding in a reaction, the one
        // position left that refuses it, and not where the reaction reads it
        assert_eq!(FaultSource::codes_of("module Top(in clk: Bit) { }\ndigital for Top { on clk.rise() { let y = ac_stim(1.0); let z = y; let w = { y }; } }"), ["E0450"]);
        // re-pinned (T244, P3.2): the argument is typed before it is evaluated, so `temperature() as usize`, which has no `As`
        // impl from `Option<f64>` (§1.4.5), is its own fault `E0182` the checker never typed before; the stage is still one `E0188`
        assert_eq!(FaultSource::codes_of("module Taps<const N: usize>(a: Electrical) { }\nmodule Top() { signal x: Electrical; let t = Taps::<{ temperature() as usize }>(x); }"), ["E0188", "E0182"]);
        assert_eq!(FaultSource::codes_of("module Taps<const N: usize>(a: Electrical) { }\nmodule Top() { signal x: Electrical; let t = Taps::<{ now() as usize }>(x); }"), ["E0188"]);
        // the same for the width (re-pinned, T244): `E0103` for the width and `E0182` for the cast
        assert_eq!(FaultSource::codes_of("module Top() { a: Int<{ temperature() as usize }> = 1; }"), ["E0103", "E0182"]);
        assert_eq!(FaultSource::codes_of("module Top() { a: Int<{ now() as usize }> = 1; }"), ["E0103"]);
        // and for an array length (T244, round 1): the same pair as the generic argument (the type fault first here, the checker types the length before its position is judged)
        assert_eq!(FaultSource::codes_of("module Top() { a: [f64; temperature() as usize]; }"), ["E0182", "E0188"]);
        assert_eq!(FaultSource::codes_of("fn wide() -> usize { 8 }\nmodule Top() { a: Float<{ wide() }> = 1.0; }"), ["E0103"]);
    }
}

/// An intrinsic function value called out of place, and a closure in a statement that already reported.
mod function_value_positions {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn an_intrinsic_function_value_called_out_of_place_has_its_position_code() {
        // T610 (5a round 2, candidate 3): an intrinsic function value (`now`, `gmin`) chosen by an `if` or taken from a tuple and
        // called where it is written is judged by the row it stands at, never a `P0001` from elaboration: one `E0336` in a
        // definition (row 12), one `E0321` in a param default (row 7) and one `E0188` in a `const` (row 1), each naming `now`
        let chosen = "(if true { now } else { gmin })()";
        let taken = "{ let h = (now, 1.0); (h.0)() }";
        for (value, names) in [(chosen, &["now"][..]), (taken, &["h", "now"][..])] {
            let definition = format!("module Top(out q: Bit<f64>) {{ q = {value}; }}");
            PositionSource::assert_refused(&definition, "E0336", value, names);
            assert_eq!(CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(&definition)), ["E0336"], "{definition}");
            let default = format!("module Top() {{ k: f64 = {value}; }}");
            PositionSource::assert_refused(&default, "E0321", value, names);
            assert_eq!(CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(&default)), ["E0321"], "{default}");
            let constant = format!("const K: f64 = {value};\nmodule Top() {{ }}");
            let (codes, snippet, message) = PositionSource::model_refused(&constant);
            assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], value), "{constant}: {message}");
            names.iter().for_each(|name| assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}"));
        }
    }

    #[test]
    fn a_closure_in_a_reported_statement_is_judged() {
        // T609 (5b verification F2), re-pinned by SM-23: the body of a closure admits what its call site admits (row 24), so the
        // one position that still refuses `linearized`, a reaction (row 22), says its `let` once, whatever the closure holds
        let reaction = |value: &str| format!("module Top(in clk: Bit) {{ }}\ndigital for Top {{ on clk.rise() {{ let y = {value}; }} }}");
        let inner = "{ let z = ac_stim(2.0); x }";
        for body in ["{ bound_step(x); x }", inner] {
            for result in ["0.0", "g(0.0)"] {
                let src = reaction(&format!("ac_stim(1.0) + {{ let g = |x: f64| {body}; {result} }}"));
                let found = CheckedSource::standard_expected_diagnostics(&src);
                assert_eq!(CheckedSource::codes(&found), ["E0450"], "{src}: {:?}", CheckedSource::messages(&found));
            }
        }
        let src = reaction("ac_stim(1.0) + { let z = ac_stim(2.0); 0.0 }");
        assert_eq!(CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(&src)), ["E0450"], "{src}");
        // the discriminating case (v6a-check, finding 1): the closure is never called, row 24 says nothing of its body, and the
        // `td` of the `delay` written in it is its own fault beside the one the outer `td` says
        let src = "module Top(a: Electrical, o: Electrical) { }\nanalog for Top { v(o) +> delay(a, v(a) * 1n + { let g = |y: Electrical| delay(y, v(a) * 2n); 0.0 }); }";
        let found = CheckedSource::standard_expected_diagnostics(src);
        let said: Vec<(String, String)> = found.iter().map(|found| (found.diagnostic.code.to_string(), CheckedSource::snippet(src, found).to_string())).collect();
        assert_eq!(said, [
            ("E0452".to_string(), "v(a) * 1n + { let g = |y: Electrical| delay(y, v(a) * 2n); 0.0 }".to_string()),
            ("E0452".to_string(), "v(a) * 2n".to_string()),
        ], "{:?}", CheckedSource::messages(&found));
        // and a local `const` inside a closure inside a `const`
        let src = "fn later() -> f64 { now() }\nconst K: f64 = later() + { let g = || { const J: f64 = later(); J }; 0.0 };\nmodule Top() { }";
        let (codes, _, _) = PositionSource::model_refused(src);
        assert_eq!(codes, ["E0188", "E0188"], "the outer read, and the inner read in the item of a block the outer skip no longer hides");
    }
}

/// The function values a local, a `loop`, a `const` and a variant constructor hold.
mod held_function_values {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    /// The functions the cases call.
    const ITEMS: &str = "fn early() -> f64 { 1.0 }\nfn later() -> f64 { now() }\nfn quiet(x: f64) -> f64 { x }\nfn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\n";

    #[test]
    fn a_function_value_assigned_to_a_field_or_an_element_is_held() {
        // T657 (STAGE-02): a function value assigned to a component, an element or a field of a local joins what that part
        // holds, so the call of the part reads what `later` reads: one `E0188` in a `const`, naming `s` and `later`
        let items = format!("{ITEMS}struct H {{ f: fn() -> f64 }}\n");
        for (bound, assignment, call) in [
            ("(early, 1.0)", "s.0", "(s.0)()"),
            ("[early, early]", "s[0]", "(s[0])()"),
            ("H { f: early }", "s.f", "(s.f)()"),
        ] {
            let assigned = format!("{{ let s = {bound}; {assignment} = later; {call} }}");
            let (codes, snippet, message) = PositionSource::model_refused(&format!("{items}const K: f64 = {assigned};\nmodule Top() {{ }}"));
            assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], assigned.as_str()), "{message}");
            for name in ["s", "later"] {
                assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}");
            }
            let clean = format!("{{ let s = {bound}; {assignment} = early; {call} }}");
            let source = format!("{items}const K: f64 = {clean};\nmodule Top() {{ }}");
            assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&source)).is_ok(), "{source}");
        }
    }

    #[test]
    fn a_function_value_assigned_to_a_local_is_held() {
        // T651 (5a verification round 6, as1 and as4; §1.2.11): the value of a local is the join of its initial value and of every
        // value assigned to it, so the call of `g` reads what `later` reads: `E0188` in a `const`, `E0321` in a param default, each
        // naming `g` and `later`, and `E0601` for an emitting function called in a module body
        let assigned = "{ let g = early; g = later; g() }";
        let (codes, snippet, message) = PositionSource::model_refused(&format!("{ITEMS}const K: f64 = {assigned};\nmodule Top() {{ }}"));
        assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], assigned), "{message}");
        for name in ["g", "later"] {
            assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}");
        }
        PositionSource::assert_refused(&format!("{ITEMS}module Top() {{ k: f64 = {assigned}; }}"), "E0321", assigned, &["g", "later"]);
        let emitting = "{ let g = quiet; g = note; g(1.0) }";
        PositionSource::assert_refused(&format!("{ITEMS}module Top() {{ let y = {emitting}; }}"), "E0601", "g(1.0)", &["g", "note"]);
        // a local assigned only `early` stays clean, and so does one assigned before it is bound by a `let` with no value
        let clean = "{ let g = early; g = early; g() }";
        assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&format!("{ITEMS}const K: f64 = {clean};\nmodule Top() {{ }}"))).is_ok());
        CheckedSource::assert_standard_top_clean(&format!("{ITEMS}module Top() {{ k: f64 = {clean}; }}"), "Top");
    }

    #[test]
    fn a_recursive_chain_names_its_leaf() {
        // T653 (5a verification round 6, rc1 to rc5; P4.3): the chain of a fault reached through a recursive function names each
        // declaration read through and the leaf: `rec` and `later` or `now` for the stage, `rec` and `note` for the effect; the
        // codes and spans are the ones the fault has without the names
        let stage_items = "fn later() -> f64 { now() }\nfn rec(n: u8) -> f64 { if n == 0 { later() } else { rec(n - 1) } }\n\
            fn ping(n: u8) -> f64 { if n == 0 { later() } else { pong(n - 1) } }\nfn pong(n: u8) -> f64 { ping(n) }\n\
            fn viac(n: u8) -> f64 { let f = || viac(n - 1); if n == 0 { now() } else { f() } }\n";
        for (call, names) in [("rec(3)", &["rec", "later", "now"][..]), ("pong(3)", &["pong", "ping", "later", "now"][..]), ("viac(3)", &["viac", "now"][..])] {
            PositionSource::assert_refused(&format!("{stage_items}module Top() {{ k: f64 = {call}; }}"), "E0321", call, names);
            let (codes, snippet, message) = PositionSource::model_refused(&format!("{stage_items}const K: f64 = {call};\nmodule Top() {{ }}"));
            assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], call), "{message}");
            names.iter().for_each(|name| assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}"));
        }
        let emit_items = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nfn rec(n: u8) -> f64 { if n == 0 { note(1.0) } else { rec(n - 1) } }\n";
        PositionSource::assert_refused(&format!("{emit_items}module Top() {{ let y = rec(3); }}"), "E0601", "rec(3)", &["rec", "note"]);
    }

    #[test]
    fn a_const_that_holds_a_function_value_is_called() {
        // T654 (5a verification round 6, cn1; §1.2.11): a `const` that holds a function value is called as a `let` that holds one
        // is: over `later` the program is one `E0188` and no `P0001`; over `early` it elaborates
        use piperine_language_fixtures::elaboration::SourceElaboration;
        use piperine_language_fixtures::elaboration_forms::IrReading;
        let program = |inner: &str| format!("{ITEMS}const GG: fn() -> fn() -> f64 = || {inner};\nconst K: f64 = GG()();\nmodule Top() {{ k: f64 = K; }}");
        let found = CheckedSource::standard_expected_diagnostics(&program("later"));
        assert_eq!(CheckedSource::codes(&found), ["E0188"], "{:?}", CheckedSource::messages(&found));
        let run = SourceElaboration::run(&program("later"), "Top").err().map(|found| SourceElaboration::codes(&found));
        assert_eq!(run, Some(vec!["E0188".to_string()]), "elaboration says the same fault, once, and no `P0001`");
        let ir = SourceElaboration::run(&program("early"), "Top");
        assert!(ir.is_ok(), "{:?}", ir.err().map(|found| SourceElaboration::codes(&found)));
        // `GG()` gives `early`, whose call gives 1.0: the value of `K`, which `k` takes
        assert_eq!(IrReading::param_values(&program("early")), ["1.0"]);
    }

    #[test]
    fn a_variant_constructor_holds_the_function_value_it_is_given() {
        // T656 (merge-5 verification, later item 2; §1.2.11): `Some(later)` builds a value that holds `later` at its field and
        // reads nothing; only a call of what it holds reads the solve
        let held = "{ let o = Some(later); 1.0 }";
        assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&format!("{ITEMS}const K: f64 = {held};\nmodule Top() {{ }}"))).is_ok());
        let called = "{ let o = Some(later); if let Some(g) = o { g() } else { 0.0 } }";
        let (codes, snippet, message) = PositionSource::model_refused(&format!("{ITEMS}const K: f64 = {called};\nmodule Top() {{ }}"));
        assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], called), "{message}");
        for name in ["o", "later"] {
            assert!(message.contains(&format!("`{name}`")), "the message names `{name}`: {message}");
        }
        let clean = "{ let o = Some(early); if let Some(g) = o { g() } else { 0.0 } }";
        assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&format!("{ITEMS}const K: f64 = {clean};\nmodule Top() {{ }}"))).is_ok());
    }

    #[test]
    fn a_loop_break_value_holds_its_function_value() {
        // T652 (5a verification round 6, lp1): a `loop` yields the join of the values of its `break`s, as a block yields its tail,
        // so the call of `loop { break later; }` reads what `later` reads: `E0188` in a `const`, `E0601` for an emitting one in a
        // module body; a `loop` that breaks with `early` stays clean
        let looped = "{ let g = loop { break later; }; g() }";
        let (codes, snippet, message) = PositionSource::model_refused(&format!("{ITEMS}const K: f64 = {looped};\nmodule Top() {{ }}"));
        assert_eq!((codes, snippet.as_str()), (vec!["E0188".to_string()], looped), "{message}");
        assert!(message.contains("`later`"), "the message names `later`: {message}");
        let emitting = "{ let g = loop { break note; }; g(1.0) }";
        PositionSource::assert_refused(&format!("{ITEMS}module Top() {{ let y = {emitting}; }}"), "E0601", "g(1.0)", &["note"]);
        let clean = "{ let g = loop { break early; }; g() }";
        assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&format!("{ITEMS}const K: f64 = {clean};\nmodule Top() {{ }}"))).is_ok());
        // a `break` inside a nested loop ends that loop, so it gives the outer one nothing
        let nested = "{ let g = loop { loop { break later; } break early; }; g() }";
        assert!(piperine_language::types::Types::check_model(&CheckedSource::standard_design_of(&format!("{ITEMS}const K: f64 = {nested};\nmodule Top() {{ }}"))).is_ok());
    }
}

/// The content stage at a position (P2.6; Part III §8.1.19): a position judges the content stage of what stands there, so a
/// function value is judged by what its call reads, its parameters `const`.
mod content_stage {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    /// A `Top` that places `Mid`, whose param `s` is a function of an `f64`.
    struct PlacedFunction;

    impl PlacedFunction {
        /// The source of `Top` placing `Mid` with `value` bound to `s`.
        fn source(value: &str) -> String {
            format!(
                "fn env(x: f64) -> f64 {{ x * temperature().unwrap_or(300.0) }}\nfn clock(x: f64) -> f64 {{ x + now() }}\n\
                 module Mid<C: Fn(f64) -> f64>(a: Electrical) {{ s: C; }}\n\
                 module Top(a: Electrical) {{ k: f64 = 2.0; let m = Mid {{ s: {value} }}(a); }}"
            )
        }
    }

    #[test]
    fn a_bound_param_value_is_judged_by_its_content() {
        let placed = PlacedFunction::source;
        // a bound param value admits `param` (row 8): a closure over params, constants and its own parameter is a param value
        CheckedSource::assert_standard_top_clean(&placed("|x: f64| x * k + 1.0"), "Top");
        CheckedSource::assert_standard_top_clean(&placed("if k > 1.0 { |x: f64| x } else { |x: f64| x * 2.0 }"), "Top");
        // one whose call probes or reads the solve is `E0321`, one that reads `temperature()` `E0323`, written in the closure,
        // reached through a function its body calls, or chosen by a selector that reads the solve
        PositionSource::assert_refused(&placed("|x: f64| x * v(a, gnd)"), "E0321", "|x: f64| x * v(a, gnd)", &["v"]);
        PositionSource::assert_refused(&placed("|x: f64| clock(x)"), "E0321", "|x: f64| clock(x)", &["clock", "now"]);
        PositionSource::assert_refused(&placed("clock"), "E0321", "clock", &["clock", "now"]);
        PositionSource::assert_refused(&placed("|x: f64| env(x)"), "E0323", "|x: f64| env(x)", &["env", "temperature"]);
        PositionSource::assert_refused(&placed("if now() > 1.0 { |x: f64| x } else { |x: f64| x * 2.0 }"), "E0321", "if now() > 1.0 { |x: f64| x } else { |x: f64| x * 2.0 }", &["now"]);
        let (_, _, message) = PositionSource::refused(&placed("|x: f64| x * v(a, gnd)"));
        assert!(message.contains("admits at most `param`") && message.contains("`continuous`") && message.contains("row 8"), "{message}");
    }
}

/// What a limited position of a callee reads through a value input, judged at each caller's argument with that position's
/// row and code (`input_positions.rs`): one rule for rows 5, 12, 14 and 15, through a `let` or a function of the callee,
/// forwarded through a module between, and whichever of the two is declared first.
mod input_positions {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn a_local_assigned_under_a_probe_condition_is_e0452_at_the_delay() {
        // row 15: the stage of a local is the join of its values and of the conditions that reach their assignments, so `lt`
        // assigned under a probe is `continuous`: the check reports it at the position and no ill-formed IR is built
        let top = |condition: &str, delayed: &str| format!("module Top(a: Electrical, o: Electrical) {{ k: bool = true; }}\nanalog for Top {{ let lt = 1n; if {condition} {{ lt = 2n; }} v(o) +> {delayed}; }}\n");
        for delayed in ["delay(a, 1n, Some(lt))", "delay(a, lt)"] {
            PositionSource::assert_refused(&top("v(a) > 0.0", delayed), "E0452", "lt", &[]);
            CheckedSource::assert_standard_top_clean(&top("k", delayed), "Top");
        }
    }

    /// The sources of the callers.
    struct CallerSource;

    impl CallerSource {
        /// The functions a callee and a caller call.
        const ITEMS: &'static str = "fn sc(x: f64) -> f64 { x * 2.0 }\n";

        /// `Top` reacting to `head`, after `callee` (or before it, when `callee_last`).
        fn digital(callee: &str, head: &str, callee_last: bool) -> String {
            let top = format!("module Top(p: Electrical, in c: Bit<f64>) {{ tol: f64 = 1p; }}\ndigital for Top {{ on {head} {{ }} }}\n");
            if callee_last { format!("{}{top}{callee}\n", Self::ITEMS) } else { format!("{}{callee}\n{top}", Self::ITEMS) }
        }

        /// `Top` contributing `value` in its `analog` block, after `callee`.
        fn analog(callee: &str, value: &str) -> String {
            format!("{}{callee}\nmodule Top(a: Electrical, o: Electrical) {{ tau: f64 = 1m; }}\nanalog for Top {{ v(o) +> {value}; }}\n", Self::ITEMS)
        }

        /// The delay sites of `src` elaborated, as the text of the IR prints them; the codes of the refusal instead.
        fn delay_sites(src: &str) -> Result<Vec<String>, Vec<String>> {
            Self::delay_sites_with(src, &[])
        }

        /// As `delay_sites`, with the host binding each `(<instance>.<param>, text)` of `texts` before the run.
        fn delay_sites_with(src: &str, texts: &[(&str, &str)]) -> Result<Vec<String>, Vec<String>> {
            use piperine_language_fixtures::elaboration::SourceElaboration;
            use piperine_language::elaboration::{Elaborator, StructuralOverrides};
            let texts: Vec<(String, String)> = texts.iter().map(|(entry, text)| (entry.to_string(), text.to_string())).collect();
            let design = SourceElaboration::design(src);
            match Elaborator::new(&design).run_with("Top", &StructuralOverrides::none().with_texts(&texts)) {
                Ok(ir) => Ok(ir.to_string().lines().filter(|line| line.contains("delay0(")).map(|line| line.trim().split(" \"delay0\"").next().unwrap_or("").to_string()).collect()),
                Err(found) => Err(found.iter().map(|found| found.diagnostic.code.to_string()).collect()),
            }
        }

        /// For each param named in `names` of `src` (checked over the embedded library), whether the checker marks it structural.
        fn structural(src: &str, names: &[&str]) -> Vec<bool> {
            let design = CheckedSource::standard_design_of(src);
            let types = CheckedSource::checked(&design, src);
            names.iter().map(|name| types.is_structural_param(CheckedSource::declaration(&design, name, |kind| matches!(kind, piperine_language::pom::DeclarationKind::Param(_))))).collect()
        }

        /// Asserts the argument `at` of `src` is refused with `code` at `row`, its message naming the input `input` and each of
        /// `names`.
        fn assert_refused(src: &str, code: &str, at: &str, input: &str, row: u8, names: &[&str]) {
            PositionSource::assert_refused(src, code, at, names);
            let (_, _, message) = PositionSource::refused(src);
            assert!(message.contains(&format!("the argument of the value input `{input}`")) && message.contains(&format!("row {row})")), "{src}: {message}");
        }
    }

    #[test]
    fn a_cross_tolerance_through_a_value_input_is_e0444_at_the_argument() {
        // row 5 (D-3, §13 rule 21): a value input the `ttol` of the callee's `cross` reads is a position of row 5 at each
        // caller's argument: an `analysis`-stage read, a probe and a discrete carrier there are `E0444` at the argument, never
        // the `P0004` of an ill-formed IR or a silent run; the callee's `cross` reads it in place, through a `let`, through a
        // function, and a module between forwards it; the callee declared after its caller too
        let det = "module Det(a: Electrical, tt: f64) -> Event { cross(a, ttol: tt) }";
        for (given, names) in [("temperature().unwrap_or(300.0) * 1e-12", &["temperature"][..]), ("v(p)", &["v"][..]), ("c", &["c"][..])] {
            for callee_last in [false, true] {
                CallerSource::assert_refused(&CallerSource::digital(det, &format!("Det(p, {given})"), callee_last), "E0444", given, "tt", 5, names);
            }
        }
        for callee in [
            "module Det(a: Electrical, tt: f64) -> Event { let t = tt * 2.0; cross(a, ttol: t) }",
            "module Det(a: Electrical, tt: f64) -> Event { cross(a, etol: sc(tt)) }",
        ] {
            CallerSource::assert_refused(&CallerSource::digital(callee, "Det(p, v(p))", false), "E0444", "v(p)", "tt", 5, &["v"]);
        }
        let forwarded = format!("{det}\nmodule Outer(a: Electrical, t: f64) -> Event {{ Det(a, t) }}");
        CallerSource::assert_refused(&CallerSource::digital(&forwarded, "Outer(p, c)", false), "E0444", "c", "t", 5, &["c"]);
        // a constant, a param and a function of params stand there
        for given in ["1p", "tol", "sc(tol)"] {
            CheckedSource::assert_standard_top_clean(&CallerSource::digital(det, &format!("Det(p, {given})"), false), "Top");
            CheckedSource::assert_standard_top_clean(&CallerSource::digital(&forwarded, &format!("Outer(p, {given})"), true), "Top");
        }
    }

    #[test]
    fn an_at_through_a_value_input_is_e0442_at_the_argument() {
        // row 14 (§13 rule 11): the same rule for the argument of `at`, through a `let` and forwarded; a carrier stands there
        let at = "module At(x: f64) -> Event { let y = x + 1n; at(y) }";
        CallerSource::assert_refused(&CallerSource::digital(at, "At(v(p))", true), "E0442", "v(p)", "x", 14, &["v"]);
        let forwarded = format!("{at}\nmodule Outer(t: f64) -> Event {{ At(t) }}");
        CallerSource::assert_refused(&CallerSource::digital(&forwarded, "Outer(v(p))", false), "E0442", "v(p)", "t", 14, &["v"]);
        CheckedSource::assert_standard_top_clean(&CallerSource::digital(&forwarded, "Outer(c)", false), "Top");
    }

    #[test]
    fn a_delay_bound_through_a_value_input_is_e0452_at_the_argument() {
        // row 15 (§14.6.2): the `td` of a `delay` with no `max`, and its `max`, read through a value input: a probe or the solve
        // given there is `E0452` at the argument, in the checker; a param or a function of params stands there
        for lag in ["module Lag(x: Electrical, t: f64) -> f64 { delay(x, t) }", "module Lag(x: Electrical, t: f64) -> f64 { delay(x, 1n, sc(t)) }"] {
            CallerSource::assert_refused(&CallerSource::analog(lag, "Lag(a, v(a) * 1n)"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
            CallerSource::assert_refused(&CallerSource::analog(lag, "Lag(a, now())"), "E0452", "now()", "t", 15, &["now"]);
            CheckedSource::assert_standard_top_clean(&CallerSource::analog(lag, "Lag(a, sc(tau))"), "Top");
        }
    }

    #[test]
    fn a_delay_td_through_a_value_input_depends_on_the_max_the_caller_gives() {
        // row 15 (§14.6.2): the `td` of a callee's `delay` is limited exactly where its `max` is left out or `None`, so a `max`
        // that is a value input makes the caller's `td` argument a position only for a caller that gives it `None`: directly, left
        // out, forwarded through a module that passes its own `max` on, or through one that gives `None` itself
        let lag = "module Lag(x: Electrical, t: f64, m: Option<f64>) -> f64 { delay(x, t, m) }";
        CallerSource::assert_refused(&CallerSource::analog(lag, "Lag(a, v(a) * 1n, None)"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        CallerSource::assert_refused(&CallerSource::analog(lag, "Lag(a, v(a) * 1n)"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        let passed_on = format!("{lag}\nmodule Out(x: Electrical, t: f64, m: Option<f64>) -> f64 {{ Lag(x, t, m) }}");
        CallerSource::assert_refused(&CallerSource::analog(&passed_on, "Out(a, v(a) * 1n, None)"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        let none_inside = format!("{lag}\nmodule Out(x: Electrical, t: f64) -> f64 {{ Lag(x, t, None) }}");
        CallerSource::assert_refused(&CallerSource::analog(&none_inside, "Out(a, v(a) * 1n)"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        // the value is what counts, not its spelling: parentheses around the `None` or around the forwarded input change nothing
        CallerSource::assert_refused(&CallerSource::analog(lag, "Lag(a, v(a) * 1n, (None))"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        let parenthesized_pass = format!("{lag}\nmodule Out(x: Electrical, t: f64, m: Option<f64>) -> f64 {{ Lag(x, t, (m)) }}");
        CallerSource::assert_refused(&CallerSource::analog(&parenthesized_pass, "Out(a, v(a) * 1n, None)"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        let parenthesized_max = "module Lag(x: Electrical, t: f64, m: Option<f64>) -> f64 { delay(x, t, (m)) }";
        CallerSource::assert_refused(&CallerSource::analog(parenthesized_max, "Lag(a, v(a) * 1n, None)"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        CheckedSource::assert_standard_top_clean(&CallerSource::analog(parenthesized_max, "Lag(a, v(a) * 1n, Some(1u))"), "Top");
        CheckedSource::assert_standard_top_clean(&CallerSource::analog(&parenthesized_pass, "Out(a, v(a) * 1n, (Some(1u)))"), "Top");
        // a `max` given is the delay line's size and `td` may vary up to it: nothing is refused at the `td`
        CheckedSource::assert_standard_top_clean(&CallerSource::analog(lag, "Lag(a, v(a) * 1n, Some(1u))"), "Top");
        CheckedSource::assert_standard_top_clean(&CallerSource::analog(&passed_on, "Out(a, v(a) * 1n, Some(1u))"), "Top");
        CheckedSource::assert_standard_top_clean(&CallerSource::analog(lag, "Lag(a, sc(tau), None)"), "Top");
    }

    #[test]
    fn a_module_where_over_a_value_input_is_e0304_at_the_argument() {
        // row 9 (§8.1.2, T648): the `where` of a module reads a value input, so the argument a caller gives it is a position of
        // row 9, `E0304` at the argument, as for every other limited row; a param stands there
        let guarded = "module Guard(x: f64, o: Electrical) -> f64 where x > 0.0 { x }";
        CallerSource::assert_refused(&CallerSource::analog(guarded, "Guard(v(a), o)"), "E0304", "v(a)", "x", 9, &["v"]);
        CallerSource::assert_refused(&CallerSource::analog(guarded, "Guard(v(a), o)"), "E0304", "v(a)", "x", 9, &["v"]);
        let forwarded = format!("{guarded}\nmodule Outer(t: f64, o: Electrical) -> f64 {{ Guard(t, o) }}");
        CallerSource::assert_refused(&CallerSource::analog(&forwarded, "Outer(v(a), o)"), "E0304", "v(a)", "t", 9, &["v"]);
        // placed in a module body and a digital block, with a node port before the input
        let node = "module Node(a: Electrical, x: f64) -> f64 where x > 0.0 { x }";
        for src in [
            format!("{node}\nmodule Top(a: Electrical) {{ k: f64 = 1.0; let y = Node(a, v(a)); }}"),
            format!("{node}\nmodule Top(a: Electrical) {{ k: f64 = 1.0; }}\nanalog for Top {{ let y = Node(a, v(a)); }}"),
        ] {
            PositionSource::assert_refused(&src, "E0304", "v(a)", &["v"]);
        }
        CheckedSource::assert_standard_top_clean(&format!("{node}\nmodule Top(a: Electrical) {{ k: f64 = 1.0; let y = Node(a, k); }}"), "Top");
        CheckedSource::assert_standard_top_clean(&CallerSource::analog(guarded, "Guard(tau, o)"), "Top");
        CheckedSource::assert_standard_top_clean(&CallerSource::analog(&forwarded, "Outer(sc(tau), o)"), "Top");
    }

    #[test]
    fn a_signal_initial_value_through_a_value_input_is_judged_by_its_row() {
        // row 10 (T649): the initial value of a signal admits `param`; a value input it reads is judged at each caller's
        // argument by that row: a param or a constant is clean, a probe is `E0210` at the argument, never the `E0321` that
        // over-refused the clean ones
        let init = "module Init(a: Electrical, x: f64) -> f64 { signal s: Bit<f64> = x; x }";
        let top = |given: &str| format!("{init}\nmodule Top(a: Electrical) {{ k: f64 = 1.0; let m = Init(a, {given}); }}");
        for given in ["k", "1.0", "k * 2.0"] {
            CheckedSource::assert_standard_top_clean(&top(given), "Top");
        }
        {
            use piperine_language_fixtures::elaboration::SourceElaboration;
            for given in ["1.0", "k"] {
                let found = SourceElaboration::run(&top(given), "Top").err().map(|found| found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>());
                assert_eq!(found, None, "{given}");
            }
        }
        CallerSource::assert_refused(&top("v(a)"), "E0210", "v(a)", "x", 10, &["v"]);
        // the input read inside an expression or through a `let` of the callee, and placed in each order
        for callee in ["module Init(a: Electrical, x: f64) -> f64 { signal s: Bit<f64> = x * 2.0 + 1.0; x }", "module Init(a: Electrical, x: f64) -> f64 { let y = x + 1.0; signal s: Bit<f64> = y; x }"] {
            CheckedSource::assert_standard_top_clean(&format!("{callee}\nmodule Top(a: Electrical) {{ k: f64 = 1.0; let m = Init(a, 1.0); let n = Init(a, k); }}"), "Top");
            CheckedSource::assert_standard_top_clean(&format!("module Top(a: Electrical) {{ k: f64 = 1.0; let m = Init(a, 1.0); let n = Init(a, k); }}\n{callee}"), "Top");
            CallerSource::assert_refused(&format!("{callee}\nmodule Top(a: Electrical) {{ let m = Init(a, v(a)); }}"), "E0210", "v(a)", "x", 10, &["v"]);
        }
        let forwarded = format!("{init}\nmodule Outer(a: Electrical, t: f64) -> f64 {{ Init(a, t) }}\nmodule Top(a: Electrical) {{ k: f64 = 1.0; let o = Outer(a, v(a)); }}");
        CallerSource::assert_refused(&forwarded, "E0210", "v(a)", "t", 10, &["v"]);
        // a param forwarded through a module between folds the same, and elaborates
        {
            use piperine_language_fixtures::elaboration::SourceElaboration;
            let through = format!("{init}\nmodule Outer(a: Electrical, t: f64) -> f64 {{ Init(a, t) }}\nmodule Top(a: Electrical) {{ k: f64 = 1.0; let o = Outer(a, k * 2.0); }}");
            assert!(SourceElaboration::run(&through, "Top").is_ok(), "{through}");
        }
    }

    #[test]
    fn a_none_max_passed_on_through_a_param_a_const_a_let_an_if_or_a_fn_is_judged() {
        // row 15 (T650, §14.6.2): a `max` that is `None` or `Some(..)` is read by its value however it is passed on: through a
        // param, a `const`, a `let`, an `if` or a function, each written in the caller and read by the callee through its value input `m`
        // (an `if` over a param of the caller: `a_max_a_caller_gives_a_value_input_is_decided_by_the_callers_params`). None gives no `P0001`; the `td` that
        // reaches a probe with a `max` of `None` is `E0452` at the argument, one with a `Some` is clean, and the `td` is never left
        // as a conditional position that no caller settles
        let items = "const NO_MAX: Option<f64> = None;\nconst SOME_MAX: Option<f64> = Some(1u);\nfn no_max() -> Option<f64> { None }\nfn some_max() -> Option<f64> { Some(1u) }\n";
        let lag = "module Lag(x: Electrical, t: f64, m: Option<f64>) -> f64 { delay(x, t, m) }";
        let top = |setup: &str, max: &str| format!("{items}{lag}\nmodule Top(a: Electrical, o: Electrical) {{ {setup} }}\nanalog for Top {{ v(o) +> Lag(a, v(a) * 1n, {max}); }}\n");
        for (setup, none, some) in [
            ("pn: Option<f64> = None; ps: Option<f64> = Some(1u);", "pn", "ps"),
            ("", "NO_MAX", "SOME_MAX"),
            ("let ln = None::<f64>; let ls = Some(1u);", "ln", "ls"),
            ("", "if true { None } else { None }", "if true { Some(1u) } else { Some(2u) }"),
            ("", "no_max()", "some_max()"),
        ] {
            CallerSource::assert_refused(&top(setup, none), "E0452", "v(a) * 1n", "t", 15, &["v"]);
            CheckedSource::assert_standard_top_clean(&top(setup, some), "Top");
        }
        // no form reaches elaboration as the `P0001` of an expression with no value type: a `None` or a `Some` max with a
        // constant `td` builds, whichever way it is passed on
        for (setup, max) in [("pn: Option<f64> = None;", "pn"), ("", "NO_MAX"), ("let ln = None::<f64>;", "ln"), ("", "if true { None } else { None }"), ("", "no_max()"), ("ps: Option<f64> = Some(1u);", "ps"), ("", "SOME_MAX"), ("", "some_max()")] {
            use piperine_language_fixtures::elaboration::SourceElaboration;
            let src = format!("{items}{lag}\nmodule Top(a: Electrical, o: Electrical) {{ {setup} }}\nanalog for Top {{ v(o) +> Lag(a, 1n, {max}); }}\n");
            let found = SourceElaboration::run(&src, "Top").err().map(|found| found.iter().map(|d| (d.diagnostic.code.to_string(), CheckedSource::snippet(&src, d).to_string())).collect::<Vec<_>>());
            assert_eq!(found, None, "{src}");
        }
    }

    #[test]
    fn a_block_max_that_is_some_is_typed() {
        // T650 (merge-5 verification, later item 3): a `max` written as a block, `{ m }` over a `Some` or `{ Some(1u) }`, is typed
        // like any optional value: it builds, and the `td` is free beside it
        use piperine_language_fixtures::elaboration::SourceElaboration;
        for (setup, max) in [("let m = Some(1u);", "{ m }"), ("", "{ Some(1u) }"), ("m: Option<f64> = Some(1u);", "{ m }")] {
            let src = format!("module Top(a: Electrical, o: Electrical) {{ {setup} }}\nanalog for Top {{ v(o) +> delay(a, v(a) * 1n, {max}); }}\n");
            CheckedSource::assert_standard_top_clean(&src, "Top");
            let found = SourceElaboration::run(&src, "Top").err().map(|found| found.iter().map(|d| (d.diagnostic.code.to_string(), CheckedSource::snippet(&src, d).to_string())).collect::<Vec<_>>());
            assert_eq!(found, None, "{src}");
        }
    }

    #[test]
    fn a_max_a_placement_binds_is_the_value_of_that_instance() {
        // T650 (v6a-check finding 3, a and b; L1): the `max` a param holds is what the placements bind to it, the default only where
        // one leaves it out. A hoisted placement through a template written in parentheses binds its block (`(Lag { pm: None })(..)`
        // lowered the default before), so the binding is the value built; one that binds `None` gives the `td` of the callee a
        // position, `E0452` at the argument; a module placed in a body is read the same way
        let hoisted = "module Lag(x: Electrical, t: f64) -> f64 { pm: Option<f64> = Some(1u); delay(x, t, pm) }\nmodule Top(a: Electrical, o: Electrical) { }\n";
        let analog = |placement: &str, td: &str| format!("{hoisted}analog for Top {{ v(o) +> {placement}(a, {td}); }}");
        assert_eq!(CallerSource::delay_sites(&analog("(Lag { pm: None })", "1n")), Ok(vec!["delay0(probe(a, gnd), 1e-9)".to_string()]));
        assert_eq!(CallerSource::delay_sites(&analog("(Lag { pm: Some(2u) })", "1n")), Ok(vec!["delay0(probe(a, gnd), 1e-9, 2e-6)".to_string()]));
        assert_eq!(CallerSource::delay_sites(&analog("Lag", "1n")), Ok(vec!["delay0(probe(a, gnd), 1e-9, 1e-6)".to_string()]));
        CallerSource::assert_refused(&analog("(Lag { pm: None })", "v(a) * 1n"), "E0452", "v(a) * 1n", "t", 15, &["v"]);
        CheckedSource::assert_standard_top_clean(&analog("(Lag { pm: Some(2u) })", "v(a) * 1n"), "Top");
        CheckedSource::assert_standard_top_clean(&analog("Lag", "v(a) * 1n"), "Top");
        // L1: any param a parenthesized template binds is the value built, not its default
        let gain = "module Delayed(x: Electrical) -> f64 { lag: f64 = 1n; delay(x, lag) }\nmodule Top(a: Electrical, o: Electrical) { }\nanalog for Top { v(o) +> (Delayed { lag: 5n })(a); }";
        assert_eq!(CallerSource::delay_sites(gain), Ok(vec!["delay0(probe(a, gnd), 5e-9)".to_string()]));
        // a module placed in a body, its `analog` block reading the param
        let body = "module Lag(a: Electrical, o: Electrical) { pm: Option<f64> = Some(1u); }\nanalog for Lag { v(o) +> delay(a, v(a) * 1n, pm); }\n";
        let top = |binding: &str| format!("{body}module Top(a: Electrical, o: Electrical) {{ let i = Lag{binding}(a, o); }}");
        PositionSource::assert_refused(&top(" { pm: None }"), "E0452", "v(a) * 1n", &["v"]);
        CheckedSource::assert_standard_top_clean(&top(" { pm: Some(2u) }"), "Top");
        CheckedSource::assert_standard_top_clean(&top(""), "Top");
    }

    #[test]
    fn a_max_that_every_placement_gives_is_not_the_default() {
        // T650 (v6a-check finding 3, c): a param whose default is `None` but that every placement binds to `Some(..)` holds
        // `Some` in each instance, so a `td` that reads a probe is free; a placement that leaves it out holds the default
        let body = "module Lag(a: Electrical, o: Electrical) { pm: Option<f64> = None; }\nanalog for Lag { v(o) +> delay(a, v(a) * 1n, pm); }\n";
        let top = |placements: &str| format!("{body}module Top(a: Electrical, o: Electrical) {{ {placements} }}");
        CheckedSource::assert_standard_top_clean(&top("let i = Lag { pm: Some(1u) }(a, o);"), "Top");
        CheckedSource::assert_standard_top_clean(&top("let i = Lag { pm: Some(1u) }(a, o); let j = Lag { pm: Some(2u) }(a, o);"), "Top");
        PositionSource::assert_refused(&top("let i = Lag(a, o);"), "E0452", "v(a) * 1n", &["v"]);
        // one instance that holds `None` among instances that hold `Some`: the check cannot settle it, elaboration says `E0452` for that instance
        for placements in ["let i = Lag { pm: Some(1u) }(a, o); let j = Lag(a, o);", "let i = Lag { pm: Some(1u) }(a, o); let j = Lag { pm: None }(a, o);"] {
            CheckedSource::assert_standard_top_clean(&top(placements), "Top");
            assert_eq!(CallerSource::delay_sites(&top(placements)), Err(vec!["E0452".to_string()]), "{placements}");
        }
    }

    #[test]
    fn a_max_through_a_function_a_method_an_if_or_a_match_is_read_by_its_value() {
        // T650 (v6a-check finding 3, d and e): `Some(..)` however it is reached: through a function that returns its argument and
        // through `or`, which leave the `td` free, and through an `if` or a `match` over a param, which elaborate to the value
        // the param holds (no `P0001` of an expression with no value type); one that is `None` in every reading is refused at the `td`, and one the check cannot settle is decided per instance
        // (`a_max_the_check_cannot_settle_is_decided_per_instance`)
        let free = |max: &str| format!("fn id(m: Option<f64>) -> Option<f64> {{ m }}\nmodule Top(a: Electrical, o: Electrical) {{ k: bool = true; n: usize = 1; }}\nanalog for Top {{ v(o) +> delay(a, v(a) * 1n, {max}); }}");
        for max in ["id(Some(1u))", "Some(1u).or(None)", "None::<f64>.or(Some(1u))", "Some(1u).or(None).or(None)", "match Some(1u) { Some(v) => Some(v), None => None }", "if let Some(v) = Some(1u) { Some(v) } else { None }"] {
            CheckedSource::assert_standard_top_clean(&free(max), "Top");
        }
        for max in ["id(None)", "None::<f64>.or(None)"] {
            let found = CheckedSource::standard_expected_diagnostics(&free(max));
            assert_eq!(CheckedSource::codes(&found), ["E0452"], "{max}: {:?}", CheckedSource::messages(&found));
        }
        let constant = |max: &str| format!("module Top(a: Electrical, o: Electrical) {{ k: bool = true; n: usize = 1; }}\nanalog for Top {{ v(o) +> delay(a, 1n, {max}); }}");
        for (max, expected) in [("if k { Some(1u) } else { None }", "delay0(probe(a, gnd), 1e-9, 1e-6)"), ("match n { 1 => Some(1u), _ => Some(2u) }", "delay0(probe(a, gnd), 1e-9, 1e-6)"), ("if !k { Some(1u) } else { None }", "delay0(probe(a, gnd), 1e-9)")] {
            assert_eq!(CallerSource::delay_sites(&constant(max)), Ok(vec![expected.to_string()]), "{max}");
        }
    }

    #[test]
    fn a_max_the_check_cannot_settle_is_decided_per_instance() {
        // T650 (v6a-check round 2, R2-1 and R2-2; §14.6.2 "with `max`, `td` MAY be any expression of stage at most `continuous`"):
        // whether a `max` is there is a value of the instance. The check refuses a `td` later than `analysis` only where the `max` is
        // `None` in every reading; elaboration folds the rest per instance, and says `E0452` at the `td` where an instance holds `None`
        // (never the `P0004` of an ill-formed IR)
        let top = |max: &str| format!("fn pick(b: bool) -> Option<f64> {{ if b {{ Some(1u) }} else {{ None }} }}\nmodule Top(a: Electrical, o: Electrical) {{ k: bool = true; n: usize = 1; pm: Option<f64> = Some(1u); }}\nanalog for Top {{ v(o) +> delay(a, v(a) * 1n, {max}); }}");
        let with = "delay0(probe(a, gnd), (probe(a, gnd) * 1e-9), 1e-6)".to_string();
        for max in ["if k { Some(1u) } else { None }", "match n { 1 => Some(1u), _ => None }", "pick(true)", "pick(k)", "pm"] {
            CheckedSource::assert_standard_top_clean(&top(max), "Top");
            assert_eq!(CallerSource::delay_sites(&top(max)), Ok(vec![with.clone()]), "{max}");
        }
        // the host binds the param to `None` or `false` for the instance: `E0452`
        assert_eq!(CallerSource::delay_sites_with(&top("pm"), &[("Top.pm", "None")]), Err(vec!["E0452".to_string()]));
        assert_eq!(CallerSource::delay_sites_with(&top("if k { Some(1u) } else { None }"), &[("Top.k", "false")]), Err(vec!["E0452".to_string()]));
        assert_eq!(CallerSource::delay_sites_with(&top("match n { 1 => Some(1u), _ => None }"), &[("Top.n", "2")]), Err(vec!["E0452".to_string()]));
        assert_eq!(CallerSource::delay_sites_with(&top("pick(k)"), &[("Top.k", "false")]), Err(vec!["E0452".to_string()]));
        // one instance with `k = false` among instances with `k = true` is refused for that instance only
        let cell = |first: &str, second: &str| format!("module Cell(a: Electrical, o: Electrical) {{ k: bool = true; }}\nanalog for Cell {{ v(o) +> delay(a, v(a) * 1n, if k {{ Some(1u) }} else {{ None }}); }}\nmodule Top(a: Electrical, o: Electrical) {{ let x = Cell {{ k: {first} }}(a, o); let y = Cell {{ k: {second} }}(a, o); }}");
        CheckedSource::assert_standard_top_clean(&cell("true", "false"), "Top");
        assert!(CallerSource::delay_sites(&cell("true", "true")).is_ok());
        assert_eq!(CallerSource::delay_sites(&cell("true", "false")), Err(vec!["E0452".to_string()]));
        // through a value input: the hoisted callee's `td` is the caller's argument
        let lag = |binding: &str| format!("module Lag(x: Electrical, t: f64) -> f64 {{ pm: Option<f64> = Some(1u); delay(x, t, pm) }}\nmodule Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ v(o) +> (Lag {binding})(a, v(a) * 1n); }}");
        assert_eq!(CallerSource::delay_sites(&lag("{ pm: Some(2u) }")), Ok(vec!["delay0(probe(a, gnd), (probe(a, gnd) * 1e-9), 2e-6)".to_string()]));
    }

    #[test]
    fn a_max_a_caller_gives_a_value_input_is_decided_by_the_callers_params() {
        // T650 (v6a-check round 3, R3-1; §8.1.2): whether the `max` is given is decided at elaboration, so a param the caller reads
        // to decide the argument it gives the value input `m` is structural in the caller, and elaboration folds it per instance:
        // `k = true` lowers the `max`, `k = false` (written, or bound by the host) is `E0452` at the `td`, never `P0001`
        let lag = "module Lag(x: Electrical, t: f64, m: Option<f64>) -> f64 { delay(x, t, m) }";
        let top = |k: &str| format!("{lag}\nmodule Top(a: Electrical, o: Electrical) {{ k: bool = {k}; }}\nanalog for Top {{ v(o) +> Lag(a, v(a) * 1n, if k {{ Some(1u) }} else {{ None }}); }}");
        CheckedSource::assert_standard_top_clean(&top("true"), "Top");
        assert_eq!(CallerSource::delay_sites(&top("true")), Ok(vec!["delay0(probe(a, gnd), (probe(a, gnd) * 1e-9), 1e-6)".to_string()]));
        assert_eq!(CallerSource::delay_sites(&top("false")), Err(vec!["E0452".to_string()]));
        assert_eq!(CallerSource::delay_sites_with(&top("true"), &[("Top.k", "false")]), Err(vec!["E0452".to_string()]));
        // passed on through a value input of a module between, and through a `let` of the caller
        let mid = format!("{lag}\nmodule Mid(x: Electrical, t: f64, n: Option<f64>) -> f64 {{ Lag(x, t, n) }}");
        let through = |k: &str| format!("{mid}\nmodule Top(a: Electrical, o: Electrical) {{ k: bool = {k}; let pick = if k {{ Some(1u) }} else {{ None }}; }}\nanalog for Top {{ v(o) +> Mid(a, v(a) * 1n, pick); }}");
        assert_eq!(CallerSource::delay_sites(&through("true")), Ok(vec!["delay0(probe(a, gnd), (probe(a, gnd) * 1e-9), 1e-6)".to_string()]));
        assert_eq!(CallerSource::delay_sites(&through("false")), Err(vec!["E0452".to_string()]));
    }

    #[test]
    fn a_max_held_in_a_let_of_the_analog_block_is_decided_by_its_value() {
        // v6a-check round 4, R4-1 (§8.1.2): the evaluator reads a `let` of an `analog` block through its value and the values
        // assigned to it, as it reads one of the module body: `k = true` lowers the `max`, `k = false` (written, or bound by the
        // host) is `E0452` at the `td`
        let top = |k: &str, body: &str| format!("module Top(a: Electrical, o: Electrical) {{ k: bool = {k}; }}\nanalog for Top {{ {body} v(o) +> delay(a, v(a) * 1n, lm); }}");
        let held = "let lm = if k { Some(1u) } else { None };";
        CheckedSource::assert_standard_top_clean(&top("true", held), "Top");
        assert_eq!(CallerSource::delay_sites(&top("true", held)).map(|sites| sites.len()), Ok(1));
        assert_eq!(CallerSource::delay_sites(&top("false", held)), Err(vec!["E0452".to_string()]));
        assert_eq!(CallerSource::delay_sites_with(&top("true", held), &[("Top.k", "false")]), Err(vec!["E0452".to_string()]));
    }

    #[test]
    fn a_param_that_decides_a_max_on_some_path_is_structural() {
        // v6a-check round 6, R6-1 (§8.1.2, row 15 †): a param is structural when the tag of the `max` reads it as a value on
        // some path, every arm past an unknown explored, not only the arm the defaults pick: `j` decides where `k` is `false`,
        // so the host binding `Top.k = false` leaves the `max` to `j` (given `2u` when `j = true`, `E0452` when `false`, the
        // `td` reading the run); the same one module down, `j2` of `Lag` deciding where its caller gives `None`
        let top = |k: &str, j: &str, max: &str| format!("module Top(a: Electrical, o: Electrical) {{ k: bool = {k}; j: bool = {j}; w: f64 = 1.0; }}\nanalog for Top {{ v(o) +> delay(a, v(a) * 1n, {max}); }}");
        // the given `max` is the value the instance's params give, the arm `j` takes: `2e-6`, never the `1e-6` of the arm of `k`
        let gives_two = Ok(vec!["delay0(probe(a, gnd), (probe(a, gnd) * 1e-9), 2e-6)".to_string()]);
        for max in ["if k { Some(1u) } else if j { Some(2u) } else { None }", "if k || j { Some(2u) } else { None }"] {
            assert_eq!(CallerSource::structural(&top("true", "true", max), &["k", "j", "w"]), [true, true, false], "{max}");
            assert_eq!(CallerSource::delay_sites_with(&top("true", "true", max), &[("Top.k", "false")]), gives_two, "{max}");
            assert_eq!(CallerSource::delay_sites_with(&top("true", "false", max), &[("Top.k", "false")]), Err(vec!["E0452".to_string()]), "{max}");
        }
        // `b || w > 0.0`: `w` decides on the path where `b` is `false`
        let either = format!("fn either(b: bool, w: f64) -> Option<f64> {{ if b || w > 0.0 {{ Some(1u) }} else {{ None }} }}\n{}", top("true", "true", "either(k, w)"));
        assert_eq!(CallerSource::structural(&either, &["k", "j", "w"]), [true, false, true]);
        let lag = "module Lag(x: Electrical, t: f64, m: Option<f64>) -> f64 { j2: bool = true; delay(x, t, if m.is_some() { m } else if j2 { Some(2u) } else { None }) }";
        let down = |template: &str| format!("{lag}\nmodule Top(a: Electrical, o: Electrical) {{ k: bool = true; }}\nanalog for Top {{ v(o) +> {template}(a, v(a) * 1n, if k {{ Some(1u) }} else {{ None }}); }}");
        assert_eq!(CallerSource::structural(&down("Lag"), &["k", "j2"]), [true, true]);
        assert_eq!(CallerSource::delay_sites_with(&down("Lag"), &[("Top.k", "false")]), gives_two);
        assert_eq!(CallerSource::delay_sites_with(&down("(Lag { j2: false })"), &[("Top.k", "false")]), Err(vec!["E0452".to_string()]));
    }

    #[test]
    fn a_match_that_decides_a_max_reads_every_arm_test_and_guard() {
        // v6a-check round 7, R7-1 (§8.1.2): in a `match` the probe cannot settle, each arm's pattern test and guard are reads
        // that decide, so a param only a later arm's test (`(_, true)` over `j`) or a guard (`x > w`, `2 if j`) reads is
        // structural, and each instance folds its arm: `(k, j)` with `k = false` takes the arm of `j`, `pm = Some(3.0)` passes
        // the guard and `Some(1u)` does not (`E0452`, the `td` reading the run), and `Top.n = 2` takes the guarded arm
        let top = |params: &str, max: &str| format!("module Top(a: Electrical, o: Electrical) {{ {params} }}\nanalog for Top {{ v(o) +> delay(a, v(a) * 1n, {max}); }}");
        let site = |max: &str| Ok(vec![format!("delay0(probe(a, gnd), (probe(a, gnd) * 1e-9), {max})")]);
        let pair = top("k: bool = true; j: bool = true;", "match (k, j) { (true, _) => Some(1u), (_, true) => Some(2u), _ => None }");
        assert_eq!(CallerSource::structural(&pair, &["k", "j"]), [true, true]);
        assert_eq!(CallerSource::delay_sites(&pair), site("1e-6"));
        assert_eq!(CallerSource::delay_sites_with(&pair, &[("Top.k", "false")]), site("2e-6"));
        let guarded = |pm: &str| top(&format!("pm: Option<f64> = {pm}; w: f64 = 2.0;"), "match pm { Some(x) if x > w => Some(1u), _ => None }");
        assert_eq!(CallerSource::structural(&guarded("Some(3.0)"), &["pm", "w"]), [true, true]);
        assert_eq!(CallerSource::delay_sites(&guarded("Some(3.0)")), site("1e-6"));
        assert_eq!(CallerSource::delay_sites(&guarded("Some(1u)")), Err(vec!["E0452".to_string()]));
        let counted = top("n: u32 = 1; j: bool = true;", "match n { 1 => Some(1u), 2 if j => Some(2u), _ => None }");
        assert_eq!(CallerSource::structural(&counted, &["n", "j"]), [true, true]);
        assert_eq!(CallerSource::delay_sites_with(&counted, &[("Top.n", "2")]), site("2e-6"));
    }

    #[test]
    fn a_max_held_in_a_destructuring_let_or_in_an_assigned_local_is_read() {
        // v6a-check round 6, R6-2 (§8.1.2): `E0452` is said only of a tag that reads the run; a `let` destructured by
        // a tuple pattern is read through the part it binds, so `if a1 { .. }` with `k = true` is clean and given, and with
        // `k = false` left out over a constant `td`; a local the body assigns holds what the flow left in it at the `delay`
        let held = |k: &str| format!("module Top(a: Electrical, o: Electrical) {{ k: bool = {k}; }}\nanalog for Top {{ let (a1, b1) = (k, 1); v(o) +> delay(a, 1n, if a1 {{ Some(1u) }} else {{ None }}); }}");
        CheckedSource::assert_standard_top_clean(&held("true"), "Top");
        assert_eq!(CallerSource::delay_sites(&held("true")), Ok(vec!["delay0(probe(a, gnd), 1e-9, 1e-6)".to_string()]));
        assert_eq!(CallerSource::delay_sites(&held("false")).map(|sites| sites.len()), Ok(1));
        let flow = "module Top(a: Electrical, o: Electrical) { k: bool = true; }\nanalog for Top { let lm = Some(1u); if k { lm = None; } v(o) +> delay(a, 1n, lm); }";
        assert_eq!(CallerSource::structural(flow, &["k"]), [true]);
        assert_eq!(CallerSource::delay_sites(flow).map(|sites| sites.len()), Ok(1));
        assert_eq!(CallerSource::delay_sites_with(flow, &[("Top.k", "false")]), Ok(vec!["delay0(probe(a, gnd), 1e-9, 1e-6)".to_string()]));
    }

    #[test]
    fn a_max_whose_presence_the_run_decides_is_e0452_at_the_td() {
        // v6a-check round 3, R3-2 (§8.1.2, §14.6.2): whether a `max` is given MUST be decidable at elaboration; one an `if` over
        // `temperature()` decides is not, so it is refused by name, `E0452` at the `td`, never the `P0001` of a form not lowered,
        // written at the `delay` or given through a value input. A `max` whose value alone reads the run is legal (row 15)
        use piperine_language_fixtures::elaboration::SourceElaboration;
        let unsettled = "if temperature().is_some() { Some(1u) } else { None }";
        let direct = format!("module Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ v(o) +> delay(a, 1n, {unsettled}); }}");
        let forwarded = format!("module Lag(x: Electrical, t: f64, m: Option<f64>) -> f64 {{ delay(x, t, m) }}\nmodule Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ v(o) +> Lag(a, 1n, {unsettled}); }}");
        for src in [direct, forwarded] {
            CheckedSource::assert_standard_top_clean(&src, "Top");
            let found = SourceElaboration::run(&src, "Top").err().unwrap_or_default();
            let said: Vec<(String, String)> = found.iter().map(|d| (d.diagnostic.code.to_string(), CheckedSource::snippet(&src, d).to_string())).collect();
            assert_eq!(said, [("E0452".to_string(), "1n".to_string())], "{src}");
            assert!(found[0].diagnostic.message.contains("whether the `max` of this `delay` is given is not settled before the run"), "{}", found[0].diagnostic.message);
        }
        let valued = "module Top(a: Electrical, o: Electrical) { }\nanalog for Top { v(o) +> delay(a, v(a) * 1n, Some(temperature().unwrap_or(300.0) * 1n)); }";
        CheckedSource::assert_standard_top_clean(valued, "Top");
        assert_eq!(CallerSource::delay_sites(valued).map(|sites| sites.len()), Ok(1));
    }

    #[test]
    fn a_convolve_input_through_a_value_input_is_e0458_at_the_argument() {
        // row 5 (§14.14): a tolerance of `convolve` and a kernel closure that read a value input: a probe given there is `E0458`
        // at the argument; the temperature and a param stand there
        for kernel in [
            "module Kernel(x: Electrical, t: f64) -> f64 { convolve(x, |lag| lag, 1.0, |f| (1.0, 0.0), t, None) }",
            "module Kernel(x: Electrical, t: f64) -> f64 { convolve(x, |lag| t * lag, 1.0, |f| (1.0, 0.0)) }",
        ] {
            CallerSource::assert_refused(&CallerSource::analog(kernel, "Kernel(a, v(a) * 1e-3)"), "E0458", "v(a) * 1e-3", "t", 5, &["v"]);
            CheckedSource::assert_standard_top_clean(&CallerSource::analog(kernel, "Kernel(a, tau * temperature().unwrap_or(300.0))"), "Top");
        }
    }
}

#[test]
fn a_max_whose_presence_the_run_decides_is_e0452_at_the_td() {
    // §8.1.2: whether the `max` of a `delay` is given is settled before the run, else `E0452` at the `td`; a `max` that is given
    // and later than `analysis` stays `E0452` at the `max` (row 15, §14.6.2)
    let top = |max: &str| format!("module Top(a: Electrical, b: Electrical) {{ k: bool = true; }}\nfn pick(x: f64) -> Option<f64> {{ if x > 0.0 {{ Some(2n) }} else {{ None }} }}\nanalog for Top {{ v(b) +> delay(a, 1n, max: {max}); }}");
    for decided_late in [
        "if v(a) > 0.0 { Some(2n) } else { None }",
        "match v(a) > 0.0 { true => Some(2n), false => None }",
        "if k { if v(a) > 0.0 { Some(2n) } else { None } } else { None }",
        "pick(v(a))",
    ] {
        PositionSource::assert_refused(&top(decided_late), "E0452", "1n", &["v", "max"]);
    }
    PositionSource::assert_refused(&top("if k { Some(v(a)) } else { None }"), "E0452", "if k { Some(v(a)) } else { None }", &["v"]);
    PositionSource::assert_refused(&top("if v(a) > 0.0 { Some(1n) } else { Some(2n) }"), "E0452", "if v(a) > 0.0 { Some(1n) } else { Some(2n) }", &["v"]);
}

/// The "Places" column, asked of every position by the table alone: a row whose cell is no refuses an instance written in its
/// position, with the code of the cell, else the code of the row.
mod placements {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;

    /// The item the positions below place: a module with a result.
    const ITEMS: &str = "module Twice(x: f64) -> f64 { x * 2.0 }\n";

    #[test]
    fn a_row_that_places_none_refuses_an_instance_with_its_code() {
        // Appendix B.2.1, "Places": rows 6, 17 and 19 say no and name no code of their own, so the code is the row's
        // (`E0611`, `E0444`, `E0458`); each position was accepted
        let analog = |statement: &str| format!("{ITEMS}module Top(a: Electrical, o: Electrical) {{ }}\nanalog for Top {{ {statement} }}");
        let head = |tolerance: &str| format!("{ITEMS}module Top(a: Electrical, out q: Bit = false) {{ }}\ndigital for Top {{ on cross(a, {tolerance}: Twice(1n)) {{ q <- true; }} }}");
        for (src, code, at) in [
            (format!("{ITEMS}module Top() {{ let t = include_str(if Twice(1.0) > 0.5 {{ \"one.txt\" }} else {{ \"two.txt\" }}); }}"), "E0611", "Twice(1.0)"),
            (head("ttol"), "E0444", "Twice(1n)"),
            (head("etol"), "E0444", "Twice(1n)"),
            (analog("v(o) +> convolve(a, |lag: f64| lag, Twice(1.0), |f: f64| (1.0, 0.0));"), "E0458", "Twice(1.0)"),
            (analog("v(o) +> convolve(a, if Twice(1.0) > 0.5 { |lag: f64| lag } else { |lag: f64| lag * 2.0 }, 1.0, |f: f64| (1.0, 0.0));"), "E0458", "Twice(1.0)"),
            (analog("v(o) +> convolve(a, |lag: f64| lag, 1.0, |f: f64| (1.0, 0.0), Twice(1.0e-3), None);"), "E0458", "Twice(1.0e-3)"),
        ] {
            let found = CheckedSource::standard_expected_diagnostics(&src);
            assert_eq!(CheckedSource::codes(&found), [code], "{src}: {:?}", CheckedSource::messages(&found));
            assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{src}");
        }
    }

    #[test]
    fn a_guard_is_a_position_of_row_22() {
        // row 22 names the guard: it admits `continuous`, so `ac_stim` and `ddx` are `E0450`, and places none, an event source included, so an
        // instance and an `at` are `E0350`, said once; a probe stands there, and an event read as a `bool` (§13 rule 9)
        let guard = |condition: &str| format!("{ITEMS}module Top(in clk: Bit, in en: Bit, p: Electrical, out q: Bit = false) {{ }}\ndigital for Top {{ on clk.rise() && {condition} {{ q <- true; }} }}");
        PositionSource::assert_refused(&guard("ac_stim(1.0) > 0.5"), "E0450", "ac_stim(1.0) > 0.5", &["ac_stim"]);
        PositionSource::assert_refused(&guard("ddx(v(p) * v(p), v(p)) > 0.5"), "E0450", "ddx(v(p) * v(p), v(p)) > 0.5", &["ddx"]);
        for (condition, at) in [("Twice(1.0) > 0.5", "Twice(1.0)"), ("at(1n)", "at(1n)")] {
            let found = CheckedSource::standard_expected_diagnostics(&guard(condition));
            assert_eq!(CheckedSource::codes(&found), ["E0350"], "{condition}: {:?}", CheckedSource::messages(&found));
            assert_eq!(CheckedSource::snippet(&guard(condition), &found[0]), at);
        }
        for condition in ["v(p) > 0.5", "en.rise()", "(en && v(p) > 0.5)"] {
            CheckedSource::assert_standard_top_clean(&guard(condition), "Top");
        }
    }

    #[test]
    fn a_placement_in_a_reaction_is_said_once() {
        // the statement is a position of row 22 and so is the placement the check found in it: one fault
        let src = format!("{ITEMS}module Top(in clk: Bit) {{ }}\ndigital for Top {{ on clk.rise() {{ let x = 1.0 + Twice(1.0); if x > 1.0 {{ let y = Twice(2.0); }} }} }}");
        let found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(CheckedSource::codes(&found), ["E0350", "E0350"], "{:?}", CheckedSource::messages(&found));
        // the body of a `fn` with an `Event` result holds an `at`, which is placed where the function is called (§13 rule 10)
        CheckedSource::assert_standard_top_clean("fn soon() -> Event { at(1n) }\nmodule Top(out q: Bit = false) { }\ndigital for Top { on soon() { q <- true; } }", "Top");
    }
}

/// Row 10 of T1 at a bundle field (§7 rule 10): the initial value is judged as one of a signal is.
mod bundle_fields {
    use piperine_language_fixtures::checked::CheckedSource;

    use super::PositionSource;

    #[test]
    fn the_initial_value_of_a_bundle_field_is_row_10() {
        // it admits `param`, emits nothing and places none: `E0210`, `E0323` for an `analysis`-stage read, `E0601` for an `emit`;
        // each was an internal error, since the name it reads was never resolved
        let items = "module Twice(x: f64) -> f64 { x * 2.0 }\nfn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\n";
        for (value, code, at) in [
            ("temperature().unwrap_or(300.0)", "E0323", "temperature().unwrap_or(300.0)"),
            ("now()", "E0210", "now()"),
            ("ac_stim(1.0)", "E0210", "ac_stim(1.0)"),
            ("note(1.0)", "E0601", "note(1.0)"),
            ("Twice(1.0)", "E0210", "Twice(1.0)"),
        ] {
            PositionSource::assert_refused(&format!("{items}struct Wires {{ out level: Bit<f64> = {value} }}\nmodule Top() {{ signal wires: Wires; }}"), code, at, &[]);
        }
    }

    #[test]
    fn the_initial_value_of_a_bundle_nothing_uses_is_row_10_too() {
        // a struct is judged where it is declared, used or not: the value was typed and judged only through a signal of the bundle
        for (value, code) in [("now()", "E0210"), ("temperature().unwrap_or(300.0)", "E0323"), ("\"text\"", "E0210")] {
            let (codes, at, _) = PositionSource::model_refused(&format!("struct Wires {{ out level: Bit<f64> = {value} }}\nmodule Top() {{ }}"));
            assert_eq!((codes, at.as_str()), (vec![code.to_string()], value));
        }
        // a value over a parameter of the bundle has its type where the bundle is used, and one of row 10's own stage is accepted
        let clean = CheckedSource::standard_design_of("const LEVEL: f64 = 2.0;\nstruct Wires { out level: Bit<f64> = LEVEL * 0.5, in rows: [Bit; 2] = [false; 2] }\nstruct Carried<T: Repr> { out held: Bit<T> = 0 }\nmodule Top() { }");
        assert!(piperine_language::types::Types::check_model(&clean).is_ok());
    }
}

/// The "Emits" column where the position's reader calls what stands there: the closures of `convolve` (row 5).
mod called_content {
    use piperine_language_fixtures::checked::CheckedSource;

    #[test]
    fn a_kernel_closure_that_emits_is_e0601() {
        // Appendix B.2.1 row 5, §19 rule 10: the analysis calls `second_integral` and `response`, so an `emit` written in one,
        // reached through a function, or in a function named there or held by a `let`, is an `emit` in the position (it was an
        // internal error, `P0004`)
        let items = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nmodule Top(a: Electrical, o: Electrical) { }\n";
        let analog = |kernel: &str| format!("{items}analog for Top {{ {kernel} }}");
        for (kernel, at) in [
            ("v(o) +> convolve(a, |t: f64| { emit(\"trace\", v: t); t }, 1.0, |f: f64| (1.0, 0.0));", "emit(\"trace\", v: t)"),
            ("v(o) +> convolve(a, |t: f64| t * note(1.0), 1.0, |f: f64| (1.0, 0.0));", "note(1.0)"),
            ("v(o) +> convolve(a, |t: f64| t, 1.0, |f: f64| (note(f), 0.0));", "note(f)"),
            ("v(o) +> convolve(a, note, 1.0, |f: f64| (1.0, 0.0));", "note"),
            ("let k = |t: f64| note(t); v(o) +> convolve(a, k, 1.0, |f: f64| (1.0, 0.0));", "k"),
        ] {
            let src = analog(kernel);
            let found = CheckedSource::standard_expected_diagnostics(&src);
            assert_eq!(CheckedSource::codes(&found), ["E0601"], "{kernel}: {:?}", CheckedSource::messages(&found));
            assert_eq!(CheckedSource::snippet(&src, &found[0]), at, "{kernel}");
        }
        // in a module body the call that is given the closure says it, once
        let body = "fn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nmodule Top(a: Electrical) { let y = convolve(a, |t: f64| note(t), 1.0, |f: f64| (1.0, 0.0)); }";
        assert_eq!(CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(body)), ["E0601"]);
        // a record beside the call is a trace of the block (row 23)
        CheckedSource::assert_standard_top_clean(&analog("let x = note(v(a)); v(o) +> convolve(a, |t: f64| t, 1.0, |f: f64| (1.0, 0.0));"), "Top");
    }
}

/// Row 4 of T1: an index that names a node or the element of an array of carriers, and the template at the head of a placement.
mod chosen_structure {
    use super::PositionSource;
    use piperine_language_fixtures::checked::CheckedSource;
    use piperine_language_fixtures::elaboration::SourceElaboration;

    /// The designs whose `Top` names an element or a template.
    struct ChosenSource;

    impl ChosenSource {
        /// The items the positions below name, and a `Top` whose body is `body` beside the blocks `blocks`.
        fn top(body: &str, blocks: &str) -> String {
            format!(
                "fn note(x: usize) -> usize {{ emit(\"trace\", v: 1.0); x }}\nmodule One() -> f64 {{ 1.0 }}\nmodule Leaf(a: Electrical) {{ gain: f64 = 1.0; }}\nmodule Read(in x: Bit) {{ }}\n\
                 module Top() {{ n: usize = 1; signal nodes: [Electrical; 4]; signal lines: [Bit; 4] = [false; 4]; signal at: Bit<u8> = 1; {body} }}\n{blocks}"
            )
        }

        /// The design of `Top` with `index` at each position that names an element.
        fn indexed(index: &str) -> Vec<String> {
            vec![
                Self::top(&format!("let placed = Leaf(nodes[{index}]);"), ""),
                Self::top(&format!("let placed = Read(lines[{index}]);"), ""),
                Self::top(&format!("signal bus: [Bit; 4] = [false; 4]; bus[{index}] = true after 1n;"), ""),
                Self::top("", &format!("analog for Top {{ i(nodes[{index}]) +> 1.0; }}")),
                Self::top("", &format!("analog for Top {{ let x = v(nodes[{index}]); }}")),
                Self::top("", &format!("digital for Top {{ on lines[{index}].changed() {{ }} }}")),
                Self::top("", &format!("digital for Top {{ on lines[{index}].rise() {{ }} }}")),
                Self::top("", &format!("digital for Top {{ on cross(nodes[{index}]) {{ }} }}")),
                Self::top("", &format!("digital for Top {{ on at.changed() && lines[{index}].rise() {{ }} }}")),
            ]
        }
    }

    #[test]
    fn an_index_that_names_structure_reads_a_param_which_is_structural() {
        // row 4 †, §8.1.2: the index admits `const`, and a param read there is structural, so elaboration folds it (it was
        // `E0188`); a carrier read there is still `E0188`
        for src in ChosenSource::indexed("n") {
            let ir = SourceElaboration::ir(&src, "Top");
            let body = ir.bodies().find(|body| body.name().starts_with("Top")).expect("the body of Top");
            assert!(body.params().iter().any(|param| param.name == "n" && param.structural), "{src}");
        }
        for src in ChosenSource::indexed("at as usize") {
            let found = SourceElaboration::run(&src, "Top").err().unwrap_or_default();
            assert_eq!(SourceElaboration::codes(&found), ["E0188"], "{src}");
        }
        // an element a reaction reads or commits to is named in the run, so the param is not structural there
        let read = ChosenSource::top("signal q: Bit = false;", "digital for Top { on at.changed() { q <- lines[n]; lines[n] <- true; } }");
        let ir = SourceElaboration::ir(&read, "Top");
        let body = ir.bodies().find(|body| body.name().starts_with("Top")).expect("the body of Top");
        assert!(body.params().iter().all(|param| param.name != "n" || !param.structural), "{read}");
    }

    #[test]
    fn an_index_that_names_structure_emits_nothing_and_places_none() {
        // row 4, "Emits" and "Places": an `emit` reached in the index is `E0601` and an instance there `E0188`, each said once
        for src in ChosenSource::indexed("note(1)") {
            PositionSource::assert_refused(&src, "E0601", "note(1)", &[]);
        }
        // the guard is a position too, row 22, and the one written outside says it, with the code of its cell
        for src in ChosenSource::indexed("One() as usize") {
            let code = if src.contains("&&") { "E0350" } else { "E0188" };
            assert_eq!(CheckedSource::codes(&CheckedSource::standard_expected_diagnostics(&src)), [code], "{src}");
        }
    }

    #[test]
    fn the_trip_count_of_a_loop_that_builds_emits_nothing() {
        // row 18, "Emits": `E0601`, where elaboration said the count does not fold (`E0416`); a count over a param still folds, and
        // the count of a loop that only computes is a statement of `analog`, which emits (row 23)
        let counted = |count: &str, body: &str| ChosenSource::top("", &format!("analog for Top {{ let t = 0.0; for k in 0..{count} {{ {body} }} }}"));
        PositionSource::assert_refused(&counted("note(1)", "i(nodes[0]) +> 1.0;"), "E0601", "note(1)", &[]);
        SourceElaboration::ir(&counted("n", "i(nodes[k]) +> 1.0;"), "Top");
        CheckedSource::assert_standard_top_clean(&counted("note(1)", "t += 1.0;"), "Top");
        let found = SourceElaboration::run(&counted("(at as usize)", "i(nodes[0]) +> 1.0;"), "Top").err().unwrap_or_default();
        assert_eq!(SourceElaboration::codes(&found), ["E0416"], "the stage of the count is elaboration's");
    }

    #[test]
    fn a_template_head_places_no_instance() {
        // row 4: the code of the head is `E0362`; a placement in it was reported by elaboration as a read of an instance (`E0321`)
        let src = ChosenSource::top("let placed = (if One() > 0.5 { Leaf } else { Leaf { gain: 2.0 } })(nodes[0]);", "");
        PositionSource::assert_refused(&src, "E0362", "One()", &[]);
        let emitting = ChosenSource::top("let placed = (if note(1) > 0 { Leaf } else { Leaf { gain: 2.0 } })(nodes[0]);", "");
        PositionSource::assert_refused(&emitting, "E0601", "note(1)", &[]);
        SourceElaboration::ir(&ChosenSource::top("let placed = (if n > 0 { Leaf } else { Leaf { gain: 2.0 } })(nodes[0]);", ""), "Top");
    }
}

/// A const expression that does not fold because of what it emits or places: the reason is said, and the fold is not (rows 1 and 2).
mod unfolded_reasons {
    use piperine_language_fixtures::checked::CheckedSource;

    /// The sources whose const position holds one expression.
    struct UnfoldedSource;

    impl UnfoldedSource {
        /// Each const position the check folds, holding `value`, with the code a placement there takes.
        fn at_every_position(value: &str) -> Vec<(String, &'static str)> {
            let items = "fn note(x: usize) -> usize { emit(\"trace\", v: 1.0); x }\nfn clock() -> f64 { now() }\nmodule One() -> f64 { 1.0 }\nfn sized<const N: usize>() -> f64 { 1.0 }\n";
            [
                (format!("module Top() {{ let held = [0.0; {value}]; }}"), "E0352"),
                (format!("module Top() {{ a: [f64; {value}] = [0.0; 3]; }}"), "E0352"),
                (format!("module Top() {{ let a = [1, 2, 3]; let b = a[..{value}]; }}"), "E0352"),
                (format!("module Top() {{ let y = sized::<{{ {value} }}>(); }}"), "E0352"),
                (format!("#[repr(u8)] enum E {{ A = {value}, B }}\nmodule Top() {{ e: E = E::A; }}"), "E0352"),
                (format!("module Top() {{ a: UInt<{{ {value} }}> = 1; }}"), "E0103"),
            ]
            .into_iter()
            .map(|(body, code)| (format!("{items}{body}"), code))
            .collect()
        }

        /// The codes of checking `Top` of `src`, with the text the first stands at.
        fn found(src: &str) -> (Vec<String>, String) {
            let found = CheckedSource::standard_expected_diagnostics(src);
            (CheckedSource::codes(&found), CheckedSource::snippet(src, &found[0]).to_string())
        }
    }

    #[test]
    fn an_emission_in_a_const_position_is_said_once() {
        // "Emits" is no at rows 1 and 2: `E0601`, where the fold said `E0188` (or `E0103`, or `E0180` for a repeat) beside it or alone
        for (src, _) in UnfoldedSource::at_every_position("note(1)") {
            let (codes, at) = UnfoldedSource::found(&src);
            assert_eq!((codes, at.as_str()), (vec!["E0601".to_string()], "note(1)"), "{src}");
        }
    }

    #[test]
    fn a_placement_in_a_const_position_is_said_once() {
        // "Places" is no at rows 1 (`E0352`) and 2, whose own code stands for it
        for (src, code) in UnfoldedSource::at_every_position("One() as usize") {
            let (codes, at) = UnfoldedSource::found(&src);
            assert_eq!((codes, at.as_str()), (vec![code.to_string()], "One()"), "{src}");
        }
    }

    #[test]
    fn a_later_value_that_emits_has_both_faults() {
        // reading the run is a fault of its own, which taking the `emit` out does not mend
        for (src, code) in UnfoldedSource::at_every_position("note(1) + clock() as usize") {
            let stage = if code == "E0352" { "E0188" } else { code };
            let (mut codes, _) = UnfoldedSource::found(&src);
            codes.sort();
            assert_eq!(codes, [stage, "E0601"], "{src}");
        }
    }
}

#[test]
fn the_kind_of_analysis_is_any_constant() {
    // the parameter of `analysis` is `#[stage(const)] Analysis`: a `const` and a parenthesized variant are kinds as a written one is
    let source = "const K: Analysis = Analysis::Ac;\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> if analysis(K) { 1.0 } else if analysis((Analysis::Dc)) { 2.0 } else { 0.0 }; }\n";
    CheckedSource::assert_standard_top_clean(source, "Top");
}
