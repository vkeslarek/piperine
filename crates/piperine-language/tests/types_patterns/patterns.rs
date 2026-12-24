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
