//! Mutation, loops, exits, patterns and function values in `piperine_language::types` (docs/spec Part I §1.5 to §1.8, §3). Each test states the
//! rule it proves; every source is a design of `Top` over an empty standard library.



use piperine_language::pom::Design;
use piperine_language::types::{Capture, CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::generic_sources::GenericSources;
use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

// ---- T11: places, `let mut` and assignment -------------------------------------------------

#[test]
fn let_mut_and_every_compound_operator_type_check() {
    // §1.5.12: `place = value` is `()`; `place op= value` is `place = place op value` for every
    // operator of level 15, in an `analog` block and in a function.
    let body = "let a = 1.0; a = 2.0; a += 1.0; a -= 1.0; a *= 2.0; a /= 2.0;\n\
                let n = 1u8; n = n + 1; n %= 3; n &= 1; n |= 2; n ^= 3; n <<= 1; n >>= 1;\n\
                let b = true; b &= false; b |= true; b ^= true;\n\
                let s = twice(a);";
    let items = "fn twice(x: f64) -> f64 { let y = x; y += x; y }";
    let src = CheckedSource::source(items, body);
    CheckedSource::assert_clean(&src);
    let types = CheckedSource::assignment_types(&src);
    assert_eq!(types.len(), 16, "every assignment is typed: {types:?}");
    assert!(types.iter().all(|t| *t == Some(CheckedType::Unit)), "an assignment has the type `()` (§1.5.12): {types:?}");
    // a deferred local takes the type of its first assignment and is assigned on both paths
    CheckedSource::assert_clean(&CheckedSource::source("", "let x; let c = true; if c { x = 1.0; } else { x = 2.0; } let y = x + 1.0;"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let x: f64; x = 1.0; let y = x;"));
    // a mismatching value is an ordinary mismatch
    CheckedSource::assert_refused(&CheckedSource::source("", "let a = 1.0; a = true;"), "E0180", "expected `f64`");
}

#[test]
fn assigning_a_non_place_is_e0183_naming_the_target() {
    let items = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\nconst K: f64 = 1.0;";
    let top = |params: &str, body: &str| format!("{items}\nmodule Top({params}) {{ r: f64; let w = 1.0; }}\nanalog for Top {{ {body} }}");
    // §1.5.12: a param, a const, a function parameter, a body `let` and a value that is no place at all.
    CheckedSource::assert_refused(&top("", "r = 2.0;"), "E0183", "cannot assign to `r`: it is a param");
    CheckedSource::assert_refused(&CheckedSource::source(items, "K = 2.0;"), "E0183", "cannot assign to `K`: it is a `const`");
    CheckedSource::assert_refused(&CheckedSource::source("fn f(p: f64) -> f64 { p = 1.0; p }", "let y = f(1.0);"), "E0183", "cannot assign to `p`: it is a function parameter");
    CheckedSource::assert_refused(&top("", "w = 2.0;"), "E0183", "cannot assign to `w`: it is a body `let`");
    CheckedSource::assert_refused(&CheckedSource::source(items, "1.0 = 2.0;"), "E0183", "not a place");
    // a carrier, written in a reaction body (`Bit` is in the standard library)
    let carrier = "module Top(in clk: Bit, out q: Bit<bool> = false) { }\ndigital for Top { on clk.rise() { q = true; } }";
    let design = Design::builder().source("top.msl", carrier).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let found = Types::check(&design, "Top").err().unwrap_or_default();
    assert!(found.iter().any(|d| d.diagnostic.code == "E0183" && d.diagnostic.message.contains("`q`") && d.diagnostic.message.contains("a carrier")), "{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
}

#[test]
fn a_read_before_assignment_is_e0183() {
    // §1.7.5: a variable declared without a value is assigned on every path before it is read.
    CheckedSource::assert_refused(&CheckedSource::source("", "let x: f64; let y = x;"), "E0183", "`x` is read before it is assigned");
    CheckedSource::assert_refused(&CheckedSource::source("", "let x: f64; let c = true; if c { x = 1.0; } let y = x;"), "E0183", "`x` is read before it is assigned");
    CheckedSource::assert_refused(&CheckedSource::source("", "let x: f64; x += 1.0;"), "E0183", "`x` is read before it is assigned");
    CheckedSource::assert_clean(&CheckedSource::source("", "let x: f64; let c = true; if c { x = 1.0; } else { x = 2.0; } let y = x;"));
}

// ---- T12: loops -----------------------------------------------------------------------------

#[test]
fn every_loop_form_type_checks() {
    // §1.8.7 to §1.8.10: `while`, `while let`, `loop` with `break` and `break value`, `for` over
    // a range, `continue`.
    CheckedSource::assert_clean(&CheckedSource::source("", "let i = 0u8; while i < 3 { i += 1; }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let o: Option<u8> = Some(1); let k = 0u8; while let Some(x) = o { k += x; }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let j = 0; loop { j += 1; if j > 2 { break; } }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "for i in 0..3 { continue; } for i in 0u8..=3 { let y = i + 1; }"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let s = 0u8; for i in 0u8..4 { i += 1; s += i; } for _ in 0..2 { s += 1; }"));
    // `loop` takes the type of its `break` values (§1.8.8), from the position or from the break
    CheckedSource::assert_clean(&CheckedSource::source("", "let v: u8 = loop { break 7; }; let w = loop { break 2.0; }; let z = w + 1.0;"));
    CheckedSource::assert_clean(&CheckedSource::source("", "let u = loop { break; }; let t: () = u;"));
    // a `loop` with no `break` never completes, so it fits any type (§1.5.16)
    CheckedSource::assert_clean(&CheckedSource::source("fn spin() -> f64 { loop { } }", "let x = spin();"));
    // `while` and `for` are `()`; a deferred local assigned before a `loop` breaks is assigned after it
    CheckedSource::assert_clean(&CheckedSource::source("", "let x: f64; loop { x = 1.0; break; } let y = x;"));
    // `break` and `continue` leave the innermost loop of a nested pair
    CheckedSource::assert_clean(&CheckedSource::source("", "let n = 0; while n < 3 { n += 1; for i in 0..2 { if i == 1 { break; } continue; } }"));
    // a mismatching `break` value, an integer range over floats, a non-bool condition
    CheckedSource::assert_refused(&CheckedSource::source("", "let v = loop { if true { break 1u8; } break 2u16; };"), "E0180", "expected `u8`");
    CheckedSource::assert_refused(&CheckedSource::source("", "for i in 0.0..1.0 { }"), "E0180", "an integer type");
    CheckedSource::assert_refused(&CheckedSource::source("", "while 1 { }"), "E0180", "expected `bool`");
}

#[test]
fn break_or_continue_outside_a_loop_is_e0185() {
    // §1.8.10, §1.8.12: outside a loop, with a value outside a `loop`, and across a closure.
    CheckedSource::assert_refused(&CheckedSource::source("", "break;"), "E0185", "`break` outside a loop");
    CheckedSource::assert_refused(&CheckedSource::source("", "continue;"), "E0185", "`continue` outside a loop");
    CheckedSource::assert_refused(&CheckedSource::source("", "while true { break 1; }"), "E0185", "`break` with a value outside a `loop`");
    CheckedSource::assert_refused(&CheckedSource::source("", "for i in 0..2 { break 1; }"), "E0185", "`break` with a value outside a `loop`");
    CheckedSource::assert_refused(&CheckedSource::source("fn f() -> f64 { break; 1.0 }", "let x = f();"), "E0185", "`break` outside a loop");
    // a refutable pattern in a `for` is `E0184` (§1.6.11)
    CheckedSource::assert_refused(&CheckedSource::source("", "for 3 in 0..2 { }"), "E0184", "irrefutable");
}

// ---- T13: `return` and `?` ------------------------------------------------------------------

#[test]
fn return_and_question_mark_type_check() {
    // §1.8.11: `return value` has the result type, `return` alone `()`; the value of the body is the
    // result when no `return` runs. §1.5.16: `return` fits any required type.
    let items = "fn early(x: f64) -> f64 { if x > 1.0 { return 1.0; } x }\n\
                 fn unit(x: f64) { if x > 1.0 { return; } }\n\
                 fn both(x: f64) -> f64 { let y = if x > 0.0 { x } else { return 0.0 }; y }\n\
                 fn each(x: f64) -> f64 { match x > 0.0 { true => return 1.0, false => 2.0 } }\n\
                 fn in_loop(x: u8) -> u8 { let i = 0u8; while i < 9 { if i == x { return i; } i += 1; } 0 }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = early(1.0); unit(1.0); let b = both(1.0); let c = each(1.0); let d = in_loop(2);"));
    // §1.5.15: `e?` is the `T` of an `Option<T>`, in a function whose result is an `Option`
    let option = "fn first(a: Option<u8>, b: Option<u8>) -> Option<u8> { let x = a?; let y = b?; Some(x + y) }\n\
                  fn chained(a: Option<u8>) -> Option<u8> { Some(a? + 1) }";
    CheckedSource::assert_clean(&CheckedSource::source(option, "let s = first(Some(1), None); let t = chained(Some(1));"));
    // a `return` of the wrong type, and a missing value, are mismatches
    CheckedSource::assert_refused(&CheckedSource::source("fn f(x: f64) -> f64 { return true; }", "let y = f(1.0);"), "E0180", "expected `f64`");
    CheckedSource::assert_refused(&CheckedSource::source("fn f(x: f64) -> f64 { return; }", "let y = f(1.0);"), "E0180", "expected `f64`");
    // the operand of `?` is an `Option`
    CheckedSource::assert_refused(&CheckedSource::source("fn f(a: u8) -> Option<u8> { let x = a?; Some(x) }", "let y = f(1);"), "E0180", "no `Try`");
}

#[test]
fn every_return_of_a_closure_takes_the_type_the_first_gives() {
    // §1.8.11, §1.4.4: with no result written, the `return`s and the value of the body are of one type, and a literal takes it
    for closure in [
        "|x: f64| { if x > 1.0 { return 7.0; } x }",
        "|x: f64| { if x > 1.0 { return x; } 7.0 }",
        "|x: f64| { if x > 1.0 { return 7.0; } if x > 0.5 { return x; } 1.0 }",
        "|x: f64| { if x > 1.0 { return Some(7.0); } Some(x) }",
        "|x: f64| { if x > 1.0 { return; } let y = x; }",
        "|x: f64| { if x > 1.0 { return; } return; }",
    ] {
        CheckedSource::assert_clean(&CheckedSource::source("", &format!("let g = {closure}; let y = g(2.0);")));
    }
    for (closure, expected) in [
        // a `return` after the first, whatever the body gives, and one with no value
        ("|x: f64| { if x > 1.0 { return x; } if x > 0.5 { return true; } x }", "expected `f64`"),
        ("|x: f64| { if x > 1.0 { return x; } if x > 0.5 { return; } x }", "expected `f64`"),
        ("|x: f64| { if x > 1.0 { return; } x }", "expected `()`"),
        ("|x: f64| { if x > 1.0 { return true; } x }", "expected `bool`"),
        // an integer literal never becomes a float (§1 rule 7)
        ("|x: f64| { if x > 1.0 { return x; } 7 }", "expected `f64`"),
    ] {
        CheckedSource::assert_refused(&CheckedSource::source("", &format!("let g = {closure}; let y = g(2.0);")), "E0180", expected);
    }
}

#[test]
fn an_exit_is_an_operand_of_any_form() {
    // §1.5.16: a `return`, a `break` and a `continue` fit any type their position asks for, so a form one of whose operands is one
    // never gives a value and fits any type itself
    let shapes = "struct Pair { a: f64, b: f64 }\nfn sum(a: f64, b: f64) -> f64 { a + b }\n";
    for written in [
        "1.0 + (return x)",
        "-(return x)",
        "x * (if x > 1.0 { return 2.0 } else { x })",
        "sum(return x, 1.0)",
        "sum(1.0, { return x; })",
        "Pair { a: return x, b: 1.0 }.a",
        "[x, return x][0]",
        "[return x; 2][1]",
        "(x, return x).0",
        "[1.0, 2.0][return x]",
        "(return x) as f64",
        "(return x).abs()",
        "if (return x) { 1.0 } else { 2.0 }",
        "match (return x) { _ => 1.0 }",
        "return (return x)",
        "{ let y = return x; }",
        "{ let y: f64 = return x; y }",
        "{ let w = 0.0; w = return x; w }",
        "{ let w = 0.0; w += return x; w }",
        "{ let o: Option<f64> = Some(return x); 1.0 }",
        "loop { let y = 1.0 + (break x); }",
        "{ let w = x; for i in 0..3 { w = w + (if w > 2.0 { continue } else { 1.0 }); } w }",
        "{ let w = x; for i in 0..3 { while (if w > 2.0 { break } else { true }) { w += 1.0; } } w }",
    ] {
        CheckedSource::assert_clean(&CheckedSource::source(&format!("{shapes}fn f(x: f64) -> f64 {{ {written} }}"), "let y = f(1.0);"));
    }
    // the operands are still checked, the value of the exit among them
    CheckedSource::assert_refused(&CheckedSource::source("fn f(x: f64) -> f64 { 1.0 + (return true) }", "let y = f(1.0);"), "E0180", "expected `f64`");
}

#[test]
fn return_outside_a_function_is_e0185() {
    // §1.8.11, §1.5.15: `return` and `?` belong to a function or a closure.
    CheckedSource::assert_refused(&CheckedSource::source("", "return;"), "E0185", "`return` outside a function or a closure");
    CheckedSource::assert_refused(&CheckedSource::source("", "let o: Option<u8> = Some(1); let x = o?;"), "E0185", "`?` outside a function or a closure");
    // `?` in a function whose result no `impl Try` gives (re-pinned by T186: `E0185` is for `?` outside a function alone; the result
    // `Option<u8>`'s `Try` gives is `U?`, so a `u8` result is `E0180` naming `Try`)
    CheckedSource::assert_refused(&CheckedSource::source("fn f(o: Option<u8>) -> u8 { let x = o?; x }", "let y = f(Some(1));"), "E0180", "`Try`");
}

// ---- T14: guards, range patterns, or-bindings and `@` ------------------------------------------

#[test]
fn guards_ranges_or_bindings_and_at_type_check() {
    // §1.6.4, §1.6.8, §1.6.2, §1.8.3: ranges over integers and floats (closed, half-open, open),
    // or-patterns whose alternatives bind the same names, `name @ p`, and a guard that sees the
    // names of its pattern.
    let items = "const LIMIT: u8 = 100;\n\
                 fn classify(code: u8) -> u8 { match code { 0 => 1, 1..=9 => 2, 10 | 11 => 3, n @ 12..=15 => n, n if n > LIMIT => n, 16..LIMIT => 4, _ => 0 } }\n\
                 fn floats(x: f64) -> u8 { match x { 0.0..=1.0 => 1, 2.0.. => 2, ..=-1.0 => 3, _ => 0 } }\n\
                 fn payload(o: Option<u8>) -> u8 { match o { Some(n @ 1..=3) | Some(n @ 7..=9) => n, Some(0) | None => 0, Some(n) => n } }\n\
                 fn named(n: u8) -> u8 { match n { whole => whole + 1 } }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let a = classify(1); let b = floats(1.0); let c = payload(None); let d = named(2);"));
    // a guard is a `bool`
    CheckedSource::assert_refused(&CheckedSource::source("fn f(n: u8) -> u8 { match n { x if x => 1, _ => 0 } }", "let y = f(1);"), "E0180", "expected `bool`");
    // a range over an enum is a plain mismatch (D6)
    let en = "#[derive(Repr)]\nenum Mode { A, B }\nfn f(m: Mode) -> u8 { match m { Mode::A..=Mode::B => 1, _ => 0 } }";
    CheckedSource::assert_refused(&CheckedSource::source(en, "let y = f(Mode::A);"), "E0180", "range pattern");
}

#[test]
fn alternatives_binding_differently_are_e0184() {
    let f = |arms: &str| CheckedSource::source(&format!("fn f(o: Option<u8>) -> u8 {{ match o {{ {arms} }} }}"), "let y = f(None);");
    // §1.6.8: one alternative binds `n`, the other nothing; or each binds another name
    CheckedSource::assert_refused(&f("Some(n) | None => 0, _ => 1,"), "E0184", "bind different names");
    CheckedSource::assert_refused(&f("Some(a @ 1..=3) | Some(b @ 4..=9) => 0, _ => 1,"), "E0184", "bind different names");
    // §1.6.10: a name bound twice in one pattern
    CheckedSource::assert_refused(&f("n @ Some(n) => 0, _ => 1,"), "E0184", "bound twice");
    // §1.6.4: an empty range pattern
    CheckedSource::assert_refused(&f("Some(5..=1) => 0, _ => 1,"), "E0184", "empty range");
    CheckedSource::assert_refused(&f("Some(3..3) => 0, _ => 1,"), "E0184", "empty range");
}

#[test]
fn an_integer_match_covered_by_ranges_is_exhaustive() {
    // §1.8.6: for an integer type every value of its range, by literals and ranges, at any width up
    // to 64; a guarded arm covers nothing.
    let items = "fn a(x: u8) -> u8 { match x { 0..=127 => 1, 128..=255 => 2 } }\n\
                 fn b(x: i8) -> u8 { match x { ..=-1 => 1, 0 => 2, 1.. => 3 } }\n\
                 fn c(x: u64) -> u8 { match x { 0..=9 => 1, 10.. => 2 } }\n\
                 fn d(x: i16) -> u8 { match x { -32768..=0 | 1..=32767 => 1 } }\n\
                 fn e(x: i64) -> u8 { match x { ..=0 => 1, 1.. => 2 } }\n\
                 fn g(x: u32) -> u8 { match x { 0..=4294967295 => 1 } }\n\
                 fn h(x: u8) -> u8 { match x { n if n > 3 => 1, _ => 2 } }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let r = a(1) + b(1) + c(1) + d(1) + e(1) + g(1) + h(1);"));
    // one value short of the type's range is not exhaustive
    let short = CheckedSource::source("fn a(x: u8) -> u8 { match x { 0..=254 => 1 } }", "let y = a(1);");
    let found = CheckedSource::outcome(&short);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("255"), "{found:?}");
    let guarded = CheckedSource::source("fn a(x: u8) -> u8 { match x { 0..=255 if true => 1 } }", "let y = a(1);");
    assert_eq!(CheckedSource::outcome(&guarded).len(), 1, "a guarded arm covers nothing");
}

// ---- T15: refutable patterns and `E0184` ----------------------------------------------------------

#[test]
fn refutable_patterns_type_check_in_if_let_while_let_and_let_else() {
    // §1.8.2, §1.7.6: `if let`, `while let` and `let … else` take any refutable pattern: literal,
    // range, `None`, `Some` of a nested pattern, an enum variant.
    let items = "#[derive(Repr, PartialEq)]\nenum Mode { A, B }\n\
                 fn lit(n: u8) -> u8 { if let 3 = n { 1 } else { 0 } }\n\
                 fn range(n: u8) -> u8 { if let 4..=9 = n { 1 } else { 0 } }\n\
                 fn none(o: Option<u8>) -> u8 { if let None = o { 1 } else { 0 } }\n\
                 fn nested(o: Option<u8>) -> u8 { if let Some(1..=3) = o { 1 } else { 0 } }\n\
                 fn variant(m: Mode) -> u8 { if let Mode::B = m { 1 } else { 0 } }\n\
                 fn bound(o: Option<u8>) -> u8 { if let Some(x @ 5..) = o { x } else { 0 } }\n\
                 fn looped(o: Option<u8>) -> u8 { let n = 0u8; while let Some(x) = o { n += x; break; } n }\n\
                 fn guarded(o: Option<u8>) -> u8 { let Some(x) = o else { return 0; }; x }\n\
                 fn ranged(n: u8) -> u8 { let 1..=9 = n else { return 0; }; n }\n\
                 fn looping(o: Option<u8>) -> u8 { let s = 0u8; for i in 0u8..3 { let Some(x) = o else { continue; }; s += x + i; } s }";
    let body = "let a = lit(1) + range(1) + none(None) + nested(None) + variant(Mode::A) + bound(None) + looped(None) + guarded(None) + ranged(1) + looping(None);";
    CheckedSource::assert_clean(&CheckedSource::source(items, body));
    // irrefutable patterns need no `else`: a name, `_`, and a pattern that covers every value
    CheckedSource::assert_clean(&CheckedSource::source("", "let _ = 1.0; let n @ 0..=255 = 3u8; let (lo, hi) = (0.0, 1.0);"));
}

#[test]
fn a_non_exhaustive_match_or_refutable_let_is_e0184() {
    // §1.8.6: a `match` that leaves a value out is `E0184` naming one missing pattern.
    // each source reaches `f` from `Top`, so the checker visits its `match`
    let reach = |ty: &str, arms: &str, arg: &str| CheckedSource::source(&format!("#[derive(Repr, PartialEq)]\nenum Mode {{ A, B, C }}\nfn f(x: {ty}) -> u8 {{ match x {{ {arms} }} }}"), &format!("let y = f({arg});"));
    CheckedSource::assert_refused(&reach("bool", "true => 1,", "true"), "E0184", "`false` is not covered");
    CheckedSource::assert_refused(&reach("Mode", "Mode::A => 1, Mode::C => 2,", "Mode::A"), "E0184", "`Mode::B` is not covered");
    CheckedSource::assert_refused(&reach("Option<u8>", "Some(_) => 1,", "None"), "E0184", "`Option::None` is not covered");
    CheckedSource::assert_refused(&reach("Option<bool>", "Some(true) => 1, None => 2,", "None"), "E0184", "`Option::Some(false)` is not covered");
    CheckedSource::assert_refused(&reach("u8", "0..=9 => 1,", "1"), "E0184", "`10..=255` is not covered");
    CheckedSource::assert_refused(&reach("f64", "0.0..=1.0 => 1,", "1.0"), "E0184", "`_` is not covered");
    // a guarded arm covers nothing
    CheckedSource::assert_refused(&reach("bool", "true if true => 1, false => 2,", "true"), "E0184", "`true` is not covered");
    // §1.6.11: a refutable pattern in `let` without `else`, in a `for` and in a closure parameter
    CheckedSource::assert_refused(&CheckedSource::source("", "let o: Option<u8> = None; let Some(x) = o;"), "E0184", "`Option::None`");
    CheckedSource::assert_refused(&CheckedSource::source("", "let n = 3u8; let 1..=9 = n;"), "E0184", "irrefutable");
    CheckedSource::assert_refused(&CheckedSource::source("", "let o: Option<u8> = None; let y = o.map(|3| 1u8);"), "E0184", "a closure parameter");
    // §1.7.6: the `else` block of a `let … else` must not complete
    CheckedSource::assert_refused(&CheckedSource::source("", "let o: Option<u8> = None; let Some(x) = o else { let z = 1; };"), "E0185", "can complete");
}

// ---- T16: closures anywhere -----------------------------------------------------------------------

const ELECTRICAL: &str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\n";

#[test]
fn closures_type_check_where_rust_allows_them() {
    // §1.5.14, §3 rule 3: a closure bound by `let` and called, with its parameter types written, found
    // from the first call, or from a `return`; returned in a block; passed to a row of H.4.
    let body = "let k = 2.0;\n\
                let f = |x: f64| x * k;\n\
                let a = f(1.0);\n\
                let g = |x| x + 1.0;\n\
                let b = g(2.0);\n\
                let h = |x: u8, y: u8| -> u8 { x + y };\n\
                let c = h(1, 2);\n\
                let blk = { let m = 3.0; |x: f64| x * m };\n\
                let d = blk(1.0);\n\
                let o: Option<u8> = Some(1);\n\
                let e = o.map(|v| v + 1);\n\
                let early = |x: f64| -> f64 { if x > 1.0 { return 1.0; } x };\n\
                let r = early(2.0);\n\
                let unit = || 4.0;\n\
                let s = unit() + a + b + d + r;";
    CheckedSource::assert_clean(&CheckedSource::source("", body));
    // `limit` takes a closure: `limit(p, |a, b| a)`
    CheckedSource::assert_clean(&format!("{ELECTRICAL}module Top(p: E) {{ }}\nanalog for Top {{ let y = limit(p, |a, b| a); }}"));
    // a closure may be passed to a parameter of function type
    CheckedSource::assert_clean(&CheckedSource::source("fn apply(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }", "let y = apply(|x: f64| x + 1.0, 2.0);"));
    // a call is typed from the closure's own signature
    CheckedSource::assert_refused(&CheckedSource::source("", "let f = |x: f64| x; let y = f(true);"), "E0180", "expected `f64`");
    // a parameter with no written type and no call is `E0181`; so is one with no `let` to find a call
    CheckedSource::assert_refused(&CheckedSource::source("", "let g = |x| x;"), "E0181", "never called");
    let used = CheckedSource::outcome(&CheckedSource::source("", "let g = |x| x; let h = g;"));
    assert!(!used.is_empty() && used.iter().all(|d| d.0 == "E0181"), "{used:?}");
    // the closure's value is the `Fn` type, so a mismatching annotation is a mismatch
    CheckedSource::assert_refused(&CheckedSource::source("", "let f: u8 = |x: f64| x;"), "E0180", "expected `u8`");
}

#[test]
fn a_closure_called_outside_its_class_is_e0122() {
    // §3 table: a solve-reading closure (it reads `now()`) is not callable in a param default, where it is the code of that
    // position, `E0321` (Appendix B.2.1, row 7; re-pinned by spec-closure T213, it was `E0122`), the message naming the closure
    // and `now`; an emitting one (it reaches `emit`) not in a module body, where it is `E0601`, the effect *emits* (re-pinned by
    // spec-closure T211; it was `E0122`).
    let solve = "module Top() { r: f64 = { let f = |x: f64| x + now(); f(1.0) }; }";
    CheckedSource::assert_refused(solve, "E0321", "it reads `now` through `f`");
    let emit = "module Top() { let f = |x: f64| { emit(\"trace\", v: x); x }; let y = f(1.0); }";
    // `emit` is a `std` function, so this one is checked over the standard library
    let found = CheckedSource::standard_expected_diagnostics(emit);
    assert_eq!(CheckedSource::codes(&found), ["E0601"], "{found:?}");
    assert!(found[0].diagnostic.message.contains("`f`") && !found[0].diagnostic.message.contains("emitting"), "{}", found[0].diagnostic.message);
    // the same closures are callable in `analog`
    CheckedSource::assert_clean(&CheckedSource::source("", "let f = |x: f64| x + now(); let y = f(1.0);"));
    // a function the closure calls gives it its class
    let through = "fn tick() -> f64 { now() }\nmodule Top() { r: f64 = { let f = || tick(); f() }; }";
    CheckedSource::assert_refused(through, "E0321", "it reads `now` through `f` then `tick`");
}

#[test]
fn a_closure_with_an_excluded_form_in_a_fn_is_e0121() {
    // §3 rule 6: a closure inside a function follows the function's rule; the parser reports it as
    // `E0121`, never `E0404`.
    let design = PomSource::with_traits("fn f() -> f64 { let g = || { q <- 1.0; }; 1.0 }");
    let codes = PomSource::codes(&design);
    assert!(codes.contains(&"E0121".to_string()), "{codes:?}");
    assert!(!codes.contains(&"E0404".to_string()), "{codes:?}");
}

// ---- T17: function values ---------------------------------------------------------------------------------

const APPLY: &str = "fn h(a: f64, b: f64) -> f64 { a }\nfn apply(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }\nfn twice(g: fn(f64, f64) -> f64, x: f64) -> f64 { g(x, x) }";

#[test]
fn a_function_name_is_a_function_value() {
    // §1.2.10: a function's name is a value of type `fn(T..) -> U`, bound, called, passed and chosen.
    let src = CheckedSource::source(APPLY, "let f = h; let r = f(1.0, 2.0); let t = twice(h, 1.0); let u = twice(if true { h } else { h }, 1.0);");
    assert_eq!(CheckedSource::local_type(&src, "f"), CheckedType::Fn(vec![CheckedType::F64, CheckedType::F64], Box::new(CheckedType::F64), Capture::nothing()));
    assert_eq!(CheckedSource::local_type(&src, "r"), CheckedType::F64);
    // a call through the value is typed from its signature
    // re-pinned by T172: a function value binds by the one binder, whose `E0141` names the callee and its count
    CheckedSource::assert_refused(&CheckedSource::source(APPLY, "let f = h; let r = f(1.0);"), "E0141", "`f` takes 2 argument(s), found 1");
    // a function of another signature is no `fn(f64) -> f64`
    CheckedSource::assert_refused(&CheckedSource::source(APPLY, "let r = apply(h, 1.0);"), "E0180", "expected `fn(f64) -> f64`");
    // a parameter of function type is called
    CheckedSource::assert_clean(&CheckedSource::source("fn run(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }", "let y = run(|a: f64| a, 1.0);"));
}

#[test]
fn a_non_capturing_closure_is_a_function_pointer() {
    // §1.2.10: a closure that captures nothing is accepted where a function pointer is expected.
    CheckedSource::assert_clean(&CheckedSource::source(APPLY, "let y = apply(|x: f64| x + 1.0, 2.0);"));
    CheckedSource::assert_clean(&CheckedSource::source(APPLY, "let c = |x: f64| x + 1.0; let y = apply(c, 2.0);"));
    CheckedSource::assert_clean(&CheckedSource::source(APPLY, "let g: fn(f64) -> f64 = |x: f64| x * 2.0; let y = g(1.0);"));
}

#[test]
fn a_capturing_closure_is_not_a_function_pointer() {
    // §1.2.10: a closure that captures is no function pointer, as in Rust.
    CheckedSource::assert_refused(&CheckedSource::source(APPLY, "let k = 2.0; let y = apply(|x: f64| x * k, 1.0);"), "E0180", "captures");
    CheckedSource::assert_refused(&CheckedSource::source(APPLY, "let k = 2.0; let c = |x: f64| x * k; let y = apply(c, 1.0);"), "E0180", "captures");
    CheckedSource::assert_refused(&CheckedSource::source("", "let k = 2.0; let g: fn(f64) -> f64 = |x: f64| x * k;"), "E0180", "captures");
}

/// What the `E0180` of a value whose type may be that of a closure that captures says, where a function pointer is wanted
/// (§1.2.11): the type found, after the type the position requires.
const CAPTURING_POINTER: &str = "a closure that captures, which has no function pointer type";

/// The items of the capture cases: a function pointer parameter, a struct with a function pointer field, a struct generic over
/// its field, a generic function over two values of one type, and a named function.
const CAPTURE_ITEMS: &str = "fn apply(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }\nstruct Holder { f: fn(f64) -> f64 }\nstruct G<T> { f: T }\nfn pick<T>(a: T, b: T) -> T { b }\nfn sq(y: f64) -> f64 { y * y }";

/// The diagnostics of `body` over the capture items, as `(code, message)`.
struct CaptureCases;

impl CaptureCases {
    /// The `(code, message)` of each diagnostic of checking `body` over [`CAPTURE_ITEMS`].
    fn outcome(body: &str) -> Vec<(String, String)> {
        CheckedSource::outcome(&CheckedSource::source(CAPTURE_ITEMS, body))
    }

    /// `found` is one `E0180` saying the value captures; `what` names the case.
    fn assert_capture_mismatch(found: &[(String, String)], what: &str) {
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0180"], "{what}: {found:?}");
        assert!(found[0].1.contains(CAPTURING_POINTER), "{what}: {found:?}");
    }

    /// `body` is refused once, as a capturing closure where a function pointer is wanted.
    fn assert_refused(body: &str) {
        CaptureCases::assert_capture_mismatch(&CaptureCases::outcome(body), body);
    }
}

#[test]
fn a_closure_that_captures_chosen_at_run_time_is_refused_where_a_function_pointer_is_wanted() {
    // §1.2.10, §1.2.11 (re-pinned from `P0001`: T288 gives the refusal its code): a closure that captures, chosen by an `if` or a `match` and passed to a parameter of type
    // `fn(f64) -> f64` or bound by a `let` of that type, is refused; `main` ran these with the value of the closure
    CaptureCases::assert_refused("let k = 0.49; let f = if k > 0.5 { |y: f64| y * k } else { |y: f64| y }; let r = apply(f, 2.0);");
    CaptureCases::assert_refused("let k = 0.49; let p: fn(f64) -> f64 = if k > 0.5 { |y: f64| y * k } else { sq }; let r = p(2.0);");
    CaptureCases::assert_refused("let k = 0.49; let r = apply(match k > 0.5 { true => |y: f64| y * k, false => sq }, 2.0);");
}

#[test]
fn a_value_of_the_type_of_a_closure_that_captures_is_refused_at_every_conversion_to_a_function_pointer() {
    // §1.2.10, §1.2.11 (re-pinned from `P0001`: T288 gives the refusal its code): whether a closure captures is part of its type, carried by an element, a field, a generic
    // argument, a binding and every value assigned to a local; each coercion of that type to `fn(..) -> R` is refused
    let refused = [
        // an element of an array, the field of a tuple, a field of a generic struct
        "let k = 0.49; let cs = [|y: f64| y * k, |y: f64| y]; let r = apply(cs[0], 2.0);",
        "let k = 0.49; let t = (|y: f64| y * k, 1.0); let r = apply(t.0, 2.0);",
        "let k = 0.49; let h = G { f: |y: f64| y * k }; let r = apply(h.f, 2.0);",
        // an annotated `let` of a generic struct, of an array and of a tuple
        "let k = 0.49; let h: G<fn(f64) -> f64> = G { f: |y: f64| y * k };",
        "let k = 0.49; let a: [fn(f64) -> f64; 2] = [sq, |y: f64| y * k];",
        "let k = 0.49; let t: (fn(f64) -> f64, f64) = (|y: f64| y * k, 1.0);",
        // a local assigned a closure that captures, before or after the read, also in a loop
        "let k = 0.49; let c = |y: f64| y * 2.0; c = |y: f64| y * k; let h = Holder { f: c };",
        "let k = 0.49; let c = |y: f64| y * 2.0; let n = 0; while n < 2 { let r = apply(c, 2.0); c = |y: f64| y * k; n += 1; }",
        // a name bound by a pattern, the arms of an `if` whatever their order, a generic argument inferred from two values
        "let k = 0.49; let o = Some(|y: f64| y * k); let r = match o { Some(f) => apply(f, 2.0), None => 0.0 };",
        "let k = 0.49; let f = if k > 0.5 { sq } else { |y: f64| y * k }; let r = apply(f, 2.0);",
        "let k = 0.49; let r = apply(pick(sq, |y: f64| y * k), 2.0);",
        // a field assigned through a local
        "let k = 0.49; let h = Holder { f: sq }; let c = |y: f64| y * k; h.f = c;",
    ];
    for body in refused {
        CaptureCases::assert_refused(body);
    }
}

#[test]
fn an_underscore_in_the_signature_of_an_item_is_e0181() {
    // §1.2.12 and the `E0181` row of §1.4: `_` is nowhere in the signature of an item, the result or a parameter of a `fn`, a type
    // inside one, or a `const`; it was `P0001` "inferred type `_` is not supported yet"
    const UNDERSCORE: &str = "`_` in the signature of an item: an item's types are written (§1.2.12)";
    let cases = [
        ("fn mku(k: f64) -> _ { |y: f64| y * k }", "let r = mku(0.5)(2.0);"),
        ("fn f(x: _) -> f64 { 1.0 }", "let r = f(2.0);"),
        ("fn f(x: f64) -> [_; 2] { [x, x] }", "let r = f(2.0);"),
        ("fn f(x: f64) -> Option<_> { Some(x) }", "let r = f(2.0);"),
        ("const C: _ = 1.0;", "let r = C;"),
    ];
    for (items, body) in cases {
        let outcome = CheckedSource::outcome(&CheckedSource::source(items, body));
        assert_eq!(outcome, [("E0181".to_string(), UNDERSCORE.to_string())], "{items}");
    }
}

#[test]
fn an_underscore_in_a_trait_method_signature_is_e0181() {
    // §1.2.12 and CALL-02: `_` is nowhere in the signature of an item, and a method a trait declares is one, as a `fn`, a method of
    // an `impl`, a `const` and a field are: `E0181` with the message of an item signature, the trait used or not
    const UNDERSCORE: &str = "`_` in the signature of an item: an item's types are written (§1.2.12)";
    let cases = [
        ("trait TU { fn m(self) -> _; }\nimpl TU for f64 { fn m(self) -> f64 { self } }", "let r = 1.0.m();"),
        ("trait TU { fn m(self, k: _) -> f64; }\nimpl TU for f64 { fn m(self, k: f64) -> f64 { self } }", "let r = 1.0.m(2.0);"),
    ];
    for (items, body) in cases {
        let outcome = CheckedSource::outcome(&CheckedSource::source(items, body));
        assert_eq!(outcome, [("E0181".to_string(), UNDERSCORE.to_string())], "{items}");
    }
    // a trait nothing implements or calls is checked all the same (VIS-03), the `_` inside a type of its signature too
    for item in ["trait TU { fn m(self) -> _; }", "trait TU { fn m(self) -> [_; 2]; }", "trait TU { fn m(self, k: Option<_>) -> f64; }"] {
        let found = GenericSources::standard_found(&format!("{item}\nmodule Top() {{ }}"));
        assert_eq!(found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>(), [("E0181".to_string(), UNDERSCORE.to_string())], "{item}");
    }
}

#[test]
fn a_closure_that_captures_cast_to_a_function_pointer_is_refused() {
    // §1.2.10, §1.2.11, §1.4.5 (re-pinned from `P0001`: T288 gives the refusal its code): a cast to `fn(f64) -> f64` is a conversion like any other, so a closure that captures
    // does not become a function pointer through `as`, whether it is called, passed, held by a field or bound by an annotated
    // `let`; a closure that captures nothing cast so runs
    let capturing = "let k = 0.49; let c = |y: f64| y * k;";
    for use_ in [
        "let p = c as fn(f64) -> f64; let r = p(2.0);",
        "let p = c as fn(f64) -> f64; let r = apply(p, 2.0);",
        "let p = c as fn(f64) -> f64; let h = Holder { f: p }; let r = (h.f)(2.0);",
        "let p = c as fn(f64) -> f64; let q: fn(f64) -> f64 = p; let r = q(2.0);",
        "let r = (c as fn(f64) -> f64)(2.0);",
    ] {
        CaptureCases::assert_refused(&format!("{capturing} {use_}"));
    }
    assert_eq!(CaptureCases::outcome("let c = |y: f64| y * 3.0; let p = c as fn(f64) -> f64; let r = apply(p, 2.0);"), []);
}

#[test]
fn a_closure_that_captures_returned_through_a_function_pointer_result_is_refused() {
    // §1.2.10, §1.2.11 (re-pinned from `P0001`: T288 gives the refusal its code): a result of type `fn(f64) -> f64` is a function pointer, so a closure that captures returned
    // through it is refused by name, the value of the body or a `return`; one that captures nothing is returned
    let returned = CheckedSource::outcome(&CheckedSource::source("fn scaled(k: f64) -> fn(f64) -> f64 { |y: f64| y * k }", "let r = scaled(0.49)(2.0);"));
    CaptureCases::assert_capture_mismatch(&returned, "the body's value");
    let early = CheckedSource::outcome(&CheckedSource::source("fn scaled(k: f64) -> fn(f64) -> f64 { if k > 1.0 { return |y: f64| y * k; } |y: f64| y }", "let r = scaled(0.49)(2.0);"));
    CaptureCases::assert_capture_mismatch(&early, "an early return");
    CheckedSource::assert_clean(&CheckedSource::source("fn quadrupler() -> fn(f64) -> f64 { |y: f64| y * 4.0 }", "let r = quadrupler()(2.0);"));
}

#[test]
fn a_function_value_that_captures_nothing_is_never_refused_and_a_capturing_one_runs_where_no_pointer_is_wanted() {
    // §1.2.10: a named `fn` and a closure that captures nothing coerce to `fn(..) -> R` wherever they come from; a closure that
    // captures is a value of its own type everywhere a function pointer is not wanted (a call, a local, a generic field)
    let clean = [
        "let cs = [sq, |y: f64| y + 1.0]; let r = apply(cs[1], 2.0);",
        "let k = 0.49; let t = (|y: f64| y * k, sq); let r = apply(t.1, 2.0);",
        "let f = if true { sq } else { |y: f64| y }; let r = apply(f, 2.0); let h = Holder { f: f };",
        "let k = 0.49; let f = |y: f64| y; f = |y: f64| y * k; let r = f(2.0);",
        "let k = 0.49; let h = G { f: |y: f64| y * k }; let r = (h.f)(2.0);",
        "let k = 0.49; let c = |y: f64| y * k; let d = sq; let r = apply(d, c(1.0));",
        "let h = Holder { f: sq }; let g = h.f; let r = apply(g, 2.0) + (h.f)(1.0);",
    ];
    for body in clean {
        assert_eq!(CaptureCases::outcome(body), Vec::<(String, String)>::new(), "{body}");
    }
}

#[test]
fn a_function_value_is_not_carried_e0112() {
    // §1 rule 9: a function value or a closure has no `Repr`: not as the type of a carrier, not as
    // the value committed to one.
    let in_type = "module Top(out q: Bit<fn(f64) -> f64>) { }";
    let design = Design::builder().source("top.msl", in_type).build();
    let found = Types::check(&design, "Top").err().unwrap_or_default();
    assert!(found.iter().any(|d| d.diagnostic.code == "E0112"), "{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
    let committed = "fn id(x: f64) -> f64 { x }\nmodule Top(in clk: Bit, out q: Bit<f64> = 0.0) { }\ndigital for Top { on clk.rise() { q <- id; let f = |x: f64| x; q <- f; } }";
    let design = Design::builder().source("top.msl", committed).build();
    assert!(design.diagnostics().is_empty(), "{:?}", PomSource::codes(&design));
    let found = Types::check(&design, "Top").err().unwrap_or_default();
    assert_eq!(found.iter().filter(|d| d.diagnostic.code == "E0112").count(), 2, "{:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>());
}

// ---- T18: recursion ---------------------------------------------------------------------------------------

#[test]
fn direct_and_mutual_recursion_type_check() {
    // §3 rule 12: a function that calls itself, directly or through others, type-checks; a call is
    // typed from the signature, so the recursion ends.
    let items = "fn fact(n: u8) -> u8 { if n <= 1 { 1 } else { n * fact(n - 1) } }\n\
                 fn even(n: u8) -> bool { if n == 0 { true } else { odd(n - 1) } }\n\
                 fn odd(n: u8) -> bool { if n == 0 { false } else { even(n - 1) } }";
    CheckedSource::assert_clean(&CheckedSource::source(items, "let f = fact(5); let e = even(4); let o = odd(3);"));
    // the mismatch inside a recursive body is still a mismatch
    CheckedSource::assert_refused(&CheckedSource::source("fn bad(n: u8) -> u8 { if n == 0 { 1 } else { bad(n - 1) + true } }", "let y = bad(2);"), "E0180", "expected `u8`");
    // the stage of a recursive function is the fixed point of its body's stages (§3): `a` reads the
    // solve and `b` only calls `a`, so a closure calling `b` reads the solve, and a param default that calls it is the code
    // of its position, `E0321` (Appendix B.2.1, row 7; re-pinned by spec-closure T213, it was `E0122`)
    let cycle = "fn a(n: u8) -> f64 { if n == 0 { now() } else { b(n - 1) } }\nfn b(n: u8) -> f64 { a(n) }\n\
                 module Top() { r: f64 = { let f = || b(3); f() }; }";
    CheckedSource::assert_refused(cycle, "E0321", "through `f` then `b`");
    // a recursion that reads nothing of the solve is pure: callable there
    let pure = "fn p(n: u8) -> f64 { if n == 0 { 1.0 } else { q(n - 1) } }\nfn q(n: u8) -> f64 { p(n) }\n\
                module Top() { r: f64 = { let f = || q(3); f() }; }";
    CheckedSource::assert_clean(pure);
}

#[test]
fn an_underscore_in_a_let_or_closure_annotation_is_inferred() {
    // §1.2.12, §1.4.4: `_` in the annotation of a `let`, of a closure parameter and in the result of a closure asks for the type
    // to be inferred, as if the annotation were left out (it was `P0001` "inferred type `_`")
    let names = ["a", "b", "c", "d", "e"];
    let body = "let x = 1.5; let a: _ = x; let b: [_; 2] = [x, x]; let c: Option<_> = Some(3u8); let f = |y: _| y * 2.0; let d = f(x); \
                let g = |y: f64| -> _ { y }; let e = g(x);";
    let found = CheckedSource::local_types("", body, &names);
    let design = CheckedSource::design_of(&CheckedSource::source("", body));
    assert_eq!(found, [CheckedType::F64, CheckedType::Array(Box::new(CheckedType::F64), piperine_language::types::Length::Fixed(2)), CheckedSource::optional_in(&design, CheckedType::UnsignedInteger(8)), CheckedType::F64, CheckedType::F64]);
    // a `_` the initializer gives no part for is `E0181`; a written shape the value does not have is the mismatch `E0180` against
    // that shape (re-pinned from `E0181`: the `_` of `[_; 2]` is not unfilled, the float is not an array); the written part still
    // has to fit what is found
    const UNFILLED: &str = "`_` stands where nothing gives it a type: an initializer or a position that has the type fills it (§1.2.12, §1.4.4)";
    for (body, code, message) in [
        ("let y: _;", "E0181", UNFILLED),
        ("let z: [_; 2] = 1.5;", "E0180", "mismatched types: expected `[_; N]`, found `f64`"),
        ("let z: [_; 3] = [1.5, 2.5];", "E0180", "mismatched types: expected `[f64; 3]`, found `[f64; 2]`"),
    ] {
        let outcome = CheckedSource::outcome(&CheckedSource::source("", body));
        assert_eq!(outcome, [(code.to_string(), message.to_string())], "{body}");
    }
}

/// A range pattern meets the float width of its scrutinee as a literal pattern does (§1.4.2, §1.6.4): over an `f16`, an
/// `f32`, an `f64` and an `f128` its bounds take that width, by value in a param value, and an analog body over the same
/// functions elaborates.
#[test]
fn a_range_pattern_meets_the_float_width_of_its_scrutinee() {
    let items = "fn h(x: f16) -> f64 { match x { 1.0..=2.0 => 1.0, _ => 0.0 } }\nfn s(x: f32) -> f64 { match x { 1.0..2.0 => 2.0, _ => 0.0 } }\nfn d(x: f64) -> f64 { match x { ..=2.0 => 3.0, _ => 0.0 } }\nfn q(x: f128) -> f64 { match x { 1.0.. => 4.0, _ => 0.0 } }";
    let params = "a: f64 = h(1.5) + s(1.5f32) + d(1.5) + q(1.5); b: f64 = match 1.5f32 { 1.0..=2.0 => 10.0, _ => 0.0 }; c: f64 = s(2.5f32);";
    assert_eq!(IrReading::param_values(&ElaborationForms::with_params(items, params)), ["10.0", "10.0", "0.0"], "each width's range holds 1.5, `1.0..2.0` does not hold 2.5");
    SourceElaboration::ir(&ElaborationForms::analog_calling(items, "h(1.5) + s(1.5f32) + d(1.5) + q(1.5) + (match 1.5f32 { 1.0..=2.0 => 1.0, _ => 0.0 })"), "Top");
}

#[test]
fn eval05_ac4_break_continue_return_written_outside_target_report() {
    // EVAL-05 AC 4: `break` and `continue` outside a loop, `break` with a value outside a `loop`, and `return` outside a function
    // and a closure are each `E0185`
    CheckedSource::assert_refused(&CheckedSource::source("", "break;"), "E0185", "`break` outside a loop");
    CheckedSource::assert_refused(&CheckedSource::source("", "continue;"), "E0185", "`continue` outside a loop");
    CheckedSource::assert_refused(&CheckedSource::source("", "return;"), "E0185", "`return` outside a function or a closure");
    CheckedSource::assert_refused(&CheckedSource::source("", "while false { break 1.0; }"), "E0185", "`break` with a value outside a `loop`");
    CheckedSource::assert_refused(&CheckedSource::source("fn f() -> f64 { break; 1.0 }", "let y = f();"), "E0185", "`break` outside a loop");
}
