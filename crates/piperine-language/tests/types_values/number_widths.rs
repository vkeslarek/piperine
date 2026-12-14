//! The number widths in the checker: `f32`, `f16` and
//! `f128` (`Float<N>`, `fN`), integers of any width from 1 to 2^32 - 1 (`UInt<N>`, `uN`), a float
//! literal typed by its position, the range of a literal in its own format (`E0909`), the widths
//! outside the rules (`E0103`) and an `f32` where an `f64` is required (`E0180`). Expected types
//! and codes are those of `docs/spec/part_i_values.md` §1 and `appendix_a_lexical.md` A.8, cited at
//! each assertion.


use piperine_language::pom::DesignDiagnostic;
use piperine_language::types::{CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::pom::PomSource;

/// The sources of a module with two ports of a nature `E` (potential `v`, flow `i`) and what the check says of them.
struct ElectricalPortSource;

impl ElectricalPortSource {
    /// The diagnostics of `body` in the analog block of a module with two ports of a nature `E` (potential `v`, flow `i`) `p` and `n`, over a nature of its own.
    fn diagnostics(body: &str) -> (String, Vec<DesignDiagnostic>) {
        let src = format!("nature E; impl Potential<Voltage> for E {{ const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; }} impl Flow<Current> for E {{ const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }}\nmodule Top(p: E, n: E) {{ }}\nanalog for Top {{ {body} }}");
        let design = CheckedSource::design_of(&src);
        let found = Types::check(&design, "Top").expect_err("expected diagnostics");
        (src, found)
    }
}

#[test]
fn every_float_and_integer_width_type_checks() {
    // §1 rule 5: `fN` is an alias of `Float<N>`; `uN`/`iN` of `UInt<N>`/`Int<N>`; the width is any `N >= 1`
    let got = CheckedSource::local_types(
        "",
        "let a: f32 = 1.0; let b: f16 = 1.0; let c: f128 = 1.0; let d: Float<32> = 1.0; let e: Float<16> = 1.0; let f: Float<128> = 1.0; let g: Float<64> = 1.0; \
         let h: u128 = 1; let i: UInt<65> = 1; let j: Int<100> = 1; let k: UInt<200> = 1; let l: UInt<4294967295> = 1; let m: Int<129> = 1;",
        &["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m"],
    );
    assert_eq!(got, [CheckedType::F32, CheckedType::F16, CheckedType::F128, CheckedType::F32, CheckedType::F16, CheckedType::F128, CheckedType::F64, CheckedType::UnsignedInteger(128), CheckedType::UnsignedInteger(65), CheckedType::Integer(100), CheckedType::UnsignedInteger(200), CheckedType::UnsignedInteger(4_294_967_295), CheckedType::Integer(129)]);
    // the checker's names of the new types
    let design = CheckedSource::design_of(&CheckedSource::source("", ""));
    assert_eq!([CheckedType::F32.name(&design), CheckedType::F16.name(&design), CheckedType::F128.name(&design), CheckedType::UnsignedInteger(200).name(&design)], ["f32", "f16", "f128", "u200"]);

    // §1.4.2: a suffix gives a float literal its type, a position gives it the position's, `f64` otherwise
    let got = CheckedSource::local_types("fn half(x: f16) -> f16 { x }", "let a = 1.5f32; let b = 2f32; let c = half(1.5); let d = 1.5; let e: f32 = -1.5; let f: f128 = 1.0 + 2.0; let g = 1.5k;", &["a", "b", "c", "d", "e", "f", "g"]);
    assert_eq!(got, [CheckedType::F32, CheckedType::F32, CheckedType::F16, CheckedType::F64, CheckedType::F32, CheckedType::F128, CheckedType::F64], "a literal takes its position's float type; an SI-suffixed literal is always f64 (A.2 rule 1)");

    // the H.2 methods are the rows of every float type, the H.1 methods those of every integer type (§1 rule 5; CV-30, CV-31)
    let got = CheckedSource::local_types(
        "",
        "let a: f32 = 1.0; let b: f16 = 4.0; let c: f128 = 2.0; let d: UInt<200> = 7; let e: Int<100> = 7; \
         let sa = a.floor(); let sb = b.sqrt(); let sc = c.sin(); let sd = d.min(d); let se = e.abs(); let sf = a < a; let sg = c.is_nan();",
        &["sa", "sb", "sc", "sd", "se", "sf", "sg"],
    );
    assert_eq!(got, [CheckedType::F32, CheckedType::F16, CheckedType::F128, CheckedType::UnsignedInteger(200), CheckedType::Integer(100), CheckedType::Bool, CheckedType::Bool]);

    // §1.4.5: `as` converts between any two of the integer and float types, whatever the widths
    let got = CheckedSource::local_types("", "let a: f32 = 1.0; let b = a as f16; let c = b as f128; let d = c as UInt<200>; let e = d as f64; let f = 1.0 as f128; let g = 7u8 as Int<129>;", &["b", "c", "d", "e", "f", "g"]);
    assert_eq!(got, [CheckedType::F16, CheckedType::F128, CheckedType::UnsignedInteger(200), CheckedType::F64, CheckedType::F128, CheckedType::Integer(129)]);

    // the types of the arithmetic follow the operands
    let got = CheckedSource::local_types("", "let a: UInt<200> = 3; let b: f16 = 1.0; let s = a + a; let t = a * 2; let w = b * 2.0; let x = 2.0 + b;", &["s", "t", "w", "x"]);
    assert_eq!(got, [CheckedType::UnsignedInteger(200), CheckedType::UnsignedInteger(200), CheckedType::F16, CheckedType::F16]);
}

#[test]
fn a_width_outside_the_rules_is_e0103() {
    // Part I error table: an integer width below 1, a float width outside {16, 32, 64, 128}, and an
    // integer width past 2^32 - 1 (Appendix C.2, QD1); `E0103` names the type as written
    for (body, written) in [
        ("let y: UInt<0> = 1;", "UInt<0>"),
        ("let y: Int<0> = 1;", "Int<0>"),
        ("let y: Float<8> = 1.0;", "Float<8>"),
        ("let y: Float<256> = 1.0;", "Float<256>"),
        ("let y: UInt<4294967296> = 1;", "UInt<4294967296>"),
        ("let y: Int<99999999999> = 1;", "Int<99999999999>"),
    ] {
        let (src, found) = CheckedSource::body_diagnostics("", body);
        assert_eq!(CheckedSource::codes(&found), ["E0103"], "{src}: {:?}", CheckedSource::messages(&found));
        assert_eq!(CheckedSource::snippet(&src, &found[0]), written, "{src}");
    }
    let (_, found) = CheckedSource::body_diagnostics("", "let y: UInt<4294967296> = 1;");
    assert!(found[0].diagnostic.message.contains("2^32 - 1") && found[0].diagnostic.message.contains("C.2"), "{}", found[0].diagnostic.message);
    // a width that is a const expression folds as an array length folds (VD1)
    let got = CheckedSource::local_types("const A: usize = 64;", "let y: UInt<{ A + 1 }> = 1; let z: Int<{ A * 2 }> = 1;", &["y", "z"]);
    assert_eq!(got, [CheckedType::UnsignedInteger(65), CheckedType::Integer(128)], "§1 rule 5: the width of `UInt<N>` is any const expression `N >= 1`");
}

#[test]
fn a_literal_out_of_its_type_is_e0909() {
    // A.2 rule 8 read per format (QD5): a float literal whose nearest value in its own format is infinite,
    // and an integer literal past its type
    for (body, text) in [
        ("let y: f16 = 70000.0;", "70000.0"),
        ("let y = 1e39f32;", "1e39f32"),
        ("let y: f32 = 1e39;", "1e39"),
        ("let y: u8 = 256;", "256"),
        ("let y: f64 = 1e400;", "1e400"),
        ("let y = 1e400;", "1e400"),
        ("let y: f128 = 1.2e4932;", "1.2e4932"),
        ("let y: f128 = 1.1897314953572317650857593266280071e4932;", "1.1897314953572317650857593266280071e4932"),
    ] {
        let (src, found) = CheckedSource::body_diagnostics("", body);
        assert_eq!(CheckedSource::codes(&found), ["E0909"], "{src}: {:?}", CheckedSource::messages(&found));
        assert_eq!(CheckedSource::snippet(&src, &found[0]), text, "{src}");
    }
    // an integer literal past its own suffix is `E0909` of the parse phase (A.2 rule 8)
    for (body, text) in [("let y = 300u8;", "300u8"), ("let y = 0x1_0000_0000u32;", "0x1_0000_0000u32")] {
        let src = CheckedSource::source("", body);
        let design = PomSource::with_traits(&src);
        assert_eq!(PomSource::codes(&design), ["E0909"], "{src}");
        assert!(design.diagnostics().iter().any(|d| src[d.diagnostic.span().range()] == *text), "{src}");
    }
    // the edges are values: the largest finite f16 and f32, a subnormal, and an integer at its maximum
    let got = CheckedSource::local_types("", "let a: f16 = 65504.0; let b = 3.4028235e38f32; let c: f16 = 1e-7; let d = 255u8; let e: UInt<200> = 1;", &["a", "b", "c", "d", "e"]);
    assert_eq!(got, [CheckedType::F16, CheckedType::F32, CheckedType::F16, CheckedType::UnsignedInteger(8), CheckedType::UnsignedInteger(200)]);
    // an `f128` literal above `f64::MAX` is read in its own format (A.8 rule 8, QD5): `1e400` and the largest finite `f128` are accepted
    let got = CheckedSource::local_types("", "let a: f128 = 1e400; let b: f128 = 1.18973149535723176508575932662800702e4932; let c: f128 = -1e400;", &["a", "b", "c"]);
    assert_eq!(got, [CheckedType::F128, CheckedType::F128, CheckedType::F128]);
}

#[test]
fn an_f32_where_an_f64_is_required_is_a_mismatch() {
    // §1.4.3 and CV-29 AC 3: no implicit conversion; a contribution, a probe comparison and an `f64` parameter take
    // `f64` only, a float literal does not convert and an integer literal is no float
    let (src, found) = CheckedSource::body_diagnostics("fn takes(x: f64) -> f64 { x }", "let a: f32 = 1.0; let y = takes(a);");
    assert_eq!(CheckedSource::codes(&found), ["E0180"], "{src}: {:?}", CheckedSource::messages(&found));
    assert_eq!(CheckedSource::snippet(&src, &found[0]), "a");
    let (src, found) = CheckedSource::body_diagnostics("", "let a: f32 = 1.0; let b: f16 = 1.0; let y = a + b;");
    assert_eq!(CheckedSource::codes(&found), ["E0180"], "{src}: {:?}", CheckedSource::messages(&found));
    let (src, found) = CheckedSource::body_diagnostics("", "let a: f32 = 1;");
    assert_eq!(CheckedSource::codes(&found), ["E0180"], "§1 rule 7: an integer literal never converts: {src}: {:?}", CheckedSource::messages(&found));
    let (src, found) = CheckedSource::body_diagnostics("", "let a: f64 = 1.0; let b: f32 = a;");
    assert_eq!(CheckedSource::codes(&found), ["E0180"], "{src}: {:?}", CheckedSource::messages(&found));
    // CV-29 AC 3 over the real stdlib: an `f32` contributed to a branch is no `f64`, and an `f32` compared with a probe is no `f64`
    for (body, code, text) in [
        ("let a: f32 = 1.0; v(p, n) +> a;", "E0417", "a"),
        ("let a: f32 = 1.0; let c = v(p, n) > a;", "E0180", "a"),
    ] {
        let (src, found) = ElectricalPortSource::diagnostics(body);
        assert_eq!(CheckedSource::codes(&found), [code], "{src}: {:?}", CheckedSource::messages(&found));
        assert_eq!(CheckedSource::snippet(&src, &found[0]), text, "{src}");
    }
}
