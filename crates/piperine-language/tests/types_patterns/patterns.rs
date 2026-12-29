//! Scope: the patterns of Appendix B.3: every one stands where a pattern does, a second `..` in an
//! array pattern is `E0184`, and a pattern over a type it cannot match is `E0180`.

use piperine_language::types::CheckedType;
use piperine_language_fixtures::checked::CheckedSource;

#[test]
fn eval05_ac2_pattern_b_3_literal_string_literal_unit() {
    let items = "struct U; struct P { a: u8, b: u8 } struct W(u8, u8);";
    let body = "let n = 3u8; let p = P { a: 1, b: 5 }; let w = W(6, 2); let a = [1u8, 2, 3, 4];\n\
        let x = match n { 3 => 1u8, 4..=5 => 2, 6 | 7 => 3, y @ 8..=9 => y, z => z };\n\
        let s = match \"on\" { \"on\" => 1u8, _ => 0 };\n\
        let u = match U { U => 1u8 };\n\
        let q = match p { P { a: 1, b } => b, P { .. } => 0 };\n\
        let t = match w { W(first, _) => first };\n\
        let e = match a { [first, .., last] => first + last };";
    CheckedSource::assert_clean(&CheckedSource::source(items, body));
    let (_, two) = CheckedSource::body_diagnostics(items, "let a = [1u8, 2, 3]; let e = match a { [.., b, ..] => b };");
    assert_eq!(CheckedSource::codes(&two), ["E0184"]);
}

#[test]
fn ref02_ac1_row_pattern_family_reached_match_pattern_pattern() {
    for body in ["let e = match 3u8 { \"on\" => 1u8, _ => 0 };", "let e = match 3u8 { (a, b) => a, _ => 0 };", "let e = match true { 0..=2 => 1u8, _ => 0 };"] {
        let (_, found) = CheckedSource::body_diagnostics("", body);
        assert_eq!(CheckedSource::codes(&found), ["E0180"], "{body}");
    }
    // only a name is declared without a value (§1.7.5)
    let (_, found) = CheckedSource::body_diagnostics("", "let (a, b): (u8, u8);");
    assert_eq!(CheckedSource::codes(&found), ["E0183"]);
}

#[test]
fn an_or_pattern_of_a_module_body_let_binds_the_same_names_and_takes_every_value() {
    // §1.6.8 and §1.6.11 in a `let` of a module body: alternatives that bind different names, or that together leave a value out, are `E0184`
    let source = |pattern: &str| format!("module Top() {{ let {pattern} = (1u8, 2u8); }}");
    assert_eq!(CheckedSource::outcome(&source("((a, _) | (_, a))")), []);
    for pattern in ["((a, _) | (_, b))", "((a, b) | (a, _))", "((1, a) | (a, 2))"] {
        let codes: Vec<String> = CheckedSource::outcome(&source(pattern)).into_iter().map(|(code, _)| code).collect();
        assert_eq!(codes, ["E0184"], "{pattern}");
    }
}

#[test]
fn a_module_body_let_takes_every_irrefutable_pattern() {
    // §1.6.11: the form of the pattern is free, and one that leaves a value out is `E0184`
    let source = |pattern: &str, value: &str| format!("struct P {{ a: u8, b: u8 }} struct W(u8, u8); enum E {{ A(u8), B }} module Top() {{ let {pattern} = {value}; }}");
    let (record, array) = ("P { a: 1, b: 2 }", "[1u8, 2, 3]");
    for (pattern, value) in [("_", "3u8"), ("P { a, b }", record), ("P { a: x, .. }", record), ("W(x, _)", "W(1, 2)"), ("[x, y, z]", array), ("[x, ..]", array), ("whole @ (x, _)", "(1u8, 2u8)"), ("(x, P { a, b: _ })", "(1u8, P { a: 1, b: 2 })")] {
        assert_eq!(CheckedSource::outcome(&source(pattern, value)), [], "{pattern}");
    }
    for (pattern, value) in [("3", "3u8"), ("0..=9", "3u8"), ("P { a: 1, b }", record), ("[1, x, _]", array), ("whole @ (1, _)", "(1u8, 2u8)"), ("E::A(x)", "E::A(1)")] {
        let codes: Vec<String> = CheckedSource::outcome(&source(pattern, value)).into_iter().map(|(code, _)| code).collect();
        assert_eq!(codes, ["E0184"], "{pattern}");
    }
}

#[test]
fn a_path_in_the_pattern_of_a_module_body_let_is_matched() {
    // §1.6.5: a unit struct is matched by every value of it; a constant and one variant of two leave values out
    let source = |body: &str| format!("struct U; enum E {{ A, B }} use E::*; const ZERO: u8 = 0; module Top() {{ {body} }}");
    for (body, expected) in [
        ("let (x, U) = (3u8, U); let U = U; let y = x + 1;", &[][..]),
        ("let (x, ZERO) = (3u8, 0u8);", &["E0184"]),
        ("let A = B;", &["E0184"]),
        ("let U = 3u8;", &["E0180"]),
    ] {
        let codes: Vec<String> = CheckedSource::outcome(&source(body)).into_iter().map(|(code, _)| code).collect();
        assert_eq!(codes, expected, "{body}");
    }
}

#[test]
fn a_module_body_let_of_a_placement_is_a_name() {
    // §8.2.14: the `let` names the instance, so any other pattern of its whole value is `E0180`
    for pattern in ["_", "whole @ _"] {
        let codes: Vec<String> = CheckedSource::outcome(&format!("module Two() -> u8 {{ 2 }} module Top() {{ let {pattern} = Two(); }}")).into_iter().map(|(code, _)| code).collect();
        assert_eq!(codes, ["E0180"], "{pattern}");
    }
}

#[test]
fn the_refusal_of_a_pattern_over_a_placement_writes_the_right_way() {
    // §8.2.14: the instance is named first, and its result, when it has one, is taken apart after; what the message writes is accepted
    let items = "module Pair(in x: Bit<u8>) -> (u8, u8) { (x, 2) } module Bare(in x: Bit<u8>) { } fn pair(x: u8) -> (u8, u8) { (x, 2) }";
    let outcome = |body: &str| CheckedSource::outcome(&format!("{items} module Top() {{ signal x: Bit<u8> = 1; {body} }}"));
    let rule = "a `let` of the placement of a module names the instance, so its pattern is a name (§8.2.14): name the instance first, ";
    for (body, way) in [
        ("let (a, b) = Pair(x);", "`let taken = Pair(x);`, then take its result apart: `let (a, b) = taken;`"),
        ("let (a,\n  b) = Pair(\n  x);", "`let taken = Pair( x);`, then take its result apart: `let (a, b) = taken;`"),
        ("let _ = Bare(x);", "`let taken = Bare(x);`"),
    ] {
        assert_eq!(outcome(body), [("E0180".to_string(), format!("{rule}{way}"))], "{body}");
    }
    for body in ["let taken = Pair(x); let (a, b) = taken;", "let taken = Bare(x);", "let (a, b) = pair(3);"] {
        assert_eq!(outcome(body), [], "{body}");
    }
}

#[test]
fn a_literal_an_alternative_binds_takes_the_type_of_the_others() {
    // §1.6.8 with §1.4.4: the types the alternatives give a name are one, so an open literal has the type of its fellows, whichever comes
    // first, and only two literals alone have their default; types that differ stay `E0184`
    let within = |statement: &str| format!("struct P {{ a: f32, b: f32 }}\nfn f(x: f32, n: u16, p: P) -> f32 {{ {statement} return x; }}\nmodule Top() {{ held: f32 = f(1.0, 2, P {{ a: 3.0, b: 4.0 }}); }}");
    let (single, sixteen) = (CheckedType::F32, CheckedType::UnsignedInteger(16));
    for (statement, ty) in [
        ("let ((one, _) | (_, one)) = (x, 7.0);", &single),
        ("let ((one, _) | (_, one)) = (7.0, x);", &single),
        ("let ((one, _, _) | (_, one, _) | (_, _, one)) = (7.0, 8.0, x);", &single),
        ("let ((P { a: one, .. }, _) | (_, one)) = (p, 7.0);", &single),
        ("let ((one, _) | (_, one)) = (n, 7);", &sixteen),
        ("let ((one, _) | (_, one)) = (7, n);", &sixteen),
        ("let ((one, _) | (_, one)) = (7.0, 8.0);", &CheckedType::F64),
        ("let r = match (x, 7.0) { (one, 1.0) | (_, one) => one };", &single),
        ("if let (one, 1.0) | (_, one) = (7.0, x) { }", &single),
        ("for ((one, _) | (_, one)) in [(n, 7)] { }", &sixteen),
        ("let c = |((one, _) | (_, one)): (f32, f32)| one;", &single),
    ] {
        assert_eq!(&CheckedSource::binding_or_parameter_type(&within(statement), "one"), ty, "{statement}");
    }
    for value in ["(1u8, 2u16)", "(x, 7.0f64)", "(n, 7.0)", "(7, 7.0)", "(x, true)"] {
        for statement in [format!("let ((one, _) | (_, one)) = {value};"), format!("let r = match {value} {{ (one, _) | (_, one) => 1u8 }};")] {
            let codes: Vec<String> = CheckedSource::outcome(&within(&statement)).into_iter().map(|(code, _)| code).collect();
            assert_eq!(codes, ["E0184"], "{statement}");
        }
    }
    // a `let` of a module body alike
    let top = |value: &str| format!("module Top() {{ g: f32 = 2.0; let ((one, _) | (_, one)) = {value}; }}");
    for value in ["(g, 7.0)", "(7.0, g)"] {
        assert_eq!(CheckedSource::binding_or_parameter_type(&top(value), "one"), single, "{value}");
    }
    assert_eq!(CheckedSource::outcome(&top("(1u8, 2u16)")).into_iter().map(|(code, _)| code).collect::<Vec<_>>(), ["E0184"]);
}
