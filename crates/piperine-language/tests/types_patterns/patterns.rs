//! Scope: the patterns of Appendix B.3: every one stands where a pattern does, a second `..` in an
//! array pattern is `E0184`, and a pattern over a type it cannot match is `E0180`.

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
