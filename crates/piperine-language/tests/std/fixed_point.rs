//! Scope: the fixed-point types of `std::values` (FIX-01): `SFix` and `UFix` as structs over `Int<N>` and `UInt<N>`,
//! their conversions, sums, comparisons and products, each value read from a param of an elaborated design.

use piperine_language::elaboration::Elaborator;
use piperine_language::pom::{DesignDiagnostic, Reflect};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The one param of a design that writes a fixed-point expression.
struct FixedParam;

impl FixedParam {
    /// The value of the param `p: ty = expression;` of `Top`, as the IR prints it, or the codes and messages that kept the
    /// design from one.
    fn value_of(ty: &str, expression: &str) -> Result<String, Vec<(String, String)>> {
        let said = |found: &[DesignDiagnostic]| found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>();
        let design = SourceElaboration::design(&format!("module Top() {{ p: {ty} = {expression}; }}"));
        if !design.diagnostics().is_empty() {
            return Err(said(design.diagnostics()));
        }
        let ir = Elaborator::new(&design).run("Top").map_err(|found| said(&found))?;
        let top = ir.instance_at("Top").expect("the top instance");
        Ok(top.params().first().expect("the param p").to_string())
    }

    /// The integer value of `expression` of type `ty`.
    fn integer(ty: &str, expression: &str) -> i64 {
        let printed = FixedParam::value_of(ty, expression).unwrap_or_else(|refused| panic!("{expression}: {refused:?}"));
        printed.parse().unwrap_or_else(|_| panic!("{expression}: `{printed}` is no integer"))
    }

    /// Refuses the param with `E0180` alone, its message naming both types.
    fn refused_mismatch(ty: &str, expression: &str) {
        let refused = FixedParam::value_of(ty, expression).expect_err(expression);
        assert_eq!(refused.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0180"], "{expression}: {refused:?}");
        let message = &refused[0].1;
        assert!(message.contains("SFix<16, 4>") && message.contains("SFix<16, 6>"), "{expression}: {message}");
    }

    /// The real value of `expression`.
    fn real(expression: &str) -> f64 {
        let printed = FixedParam::value_of("f64", expression).unwrap_or_else(|refused| panic!("{expression}: {refused:?}"));
        printed.parse().unwrap_or_else(|_| panic!("{expression}: `{printed}` is no real"))
    }
}

#[test]
fn fix01_ac1_declare_sfix_const_n_usize_const_f() {
    // FIX-01 AC 1: both types are structs of `std::values`, written in `values.msl`, over `Int<N>` and `UInt<N>`
    let design = SourceElaboration::design("module Top() {}");
    for name in ["values::SFix", "values::UFix"] {
        let item = design.std_crate().find(name).unwrap_or_else(|| panic!("std declares `{name}`"));
        assert!(item.is_pub(), "{name} is pub");
        assert_eq!(item.file().name(), "values.msl", "{name}");
    }
    // the integers behind them hold every bit pattern of the width: `Int<8>` reaches -128, `UInt<8>` 255
    assert_eq!(FixedParam::integer("i8", "SFix::<8, 4> { raw: -128i8 }.raw"), -128);
    assert_eq!(FixedParam::integer("u8", "UFix::<8, 4> { raw: 255u8 }.raw"), 255);
    // `#[derive(Repr)]`: the levels of the value are those of its integer
    assert_eq!(FixedParam::integer("usize", "SFix::<12, 4>::WIDTH as usize"), 12);
}

#[test]
fn fix01_ac2_sfix_16_4_2_5_evaluated_value() {
    // FIX-01 AC 2: 2.5 * 2^4 = 40, and 40 / 2^4 = 2.5
    assert_eq!(FixedParam::integer("i16", "SFix::<16, 4>::from(2.5).raw"), 40);
    assert_eq!(FixedParam::real("SFix::<16, 4>::from(2.5).to_f64()"), 2.5);
    // toward zero: 2.53 * 16 = 40.48 and -2.53 * 16 = -40.48
    assert_eq!(FixedParam::real("SFix::<16, 4>::from(2.53).to_f64()"), 2.5);
    assert_eq!(FixedParam::real("SFix::<16, 4>::from(-2.53).to_f64()"), -2.5);
    // clamped at the bounds of the integer (§1.4.5): `Int<8>` ends at 127 and -128, `UInt<8>` at 0 and 255
    assert_eq!(FixedParam::integer("i8", "SFix::<8, 4>::from(100.0).raw"), 127);
    assert_eq!(FixedParam::integer("i8", "SFix::<8, 4>::from(-100.0).raw"), -128);
    assert_eq!(FixedParam::integer("u8", "UFix::<8, 4>::from(-1.0).raw"), 0);
    assert_eq!(FixedParam::real("UFix::<8, 4>::from(100.0).to_f64()"), 15.9375);
}

#[test]
fn fix01_ac3_two_fixed_values_equal_n_f_added() {
    // FIX-01 AC 3: 40 + -20 = 20, the integers added
    assert_eq!(FixedParam::integer("i16", "(SFix::<16, 4>::from(2.5) + SFix::<16, 4>::from(-1.25)).raw"), 20);
    // wrapping as `Int<8>`: 112 + 16 = 128 is -128; as `UInt<8>`: 16 - 32 = -16 is 240
    assert_eq!(FixedParam::integer("i8", "(SFix::<8, 4>::from(7.0) + SFix::<8, 4>::from(1.0)).raw"), -128);
    assert_eq!(FixedParam::integer("u8", "(UFix::<8, 4>::from(1.0) - UFix::<8, 4>::from(2.0)).raw"), 240);
    // the least value is its own negation
    assert_eq!(FixedParam::integer("i8", "(-SFix::<8, 4>::from(-8.0)).raw"), -128);
    // the comparisons are those of the integers, signed for `SFix`
    assert_eq!(FixedParam::value_of("bool", "SFix::<16, 4>::from(-1.0) < SFix::<16, 4>::from(1.0)"), Ok("true".to_string()));
    assert_eq!(FixedParam::value_of("bool", "SFix::<16, 4>::from(2.5) == SFix::<16, 4>::from(2.53)"), Ok("true".to_string()));
}

#[test]
fn fix01_ac4_two_fixed_values_different_f_added_compared() {
    // FIX-01 AC 4: no `impl` adds, subtracts or compares two values of different `F`
    for operator in ["+", "-"] {
        FixedParam::refused_mismatch("i16", &format!("(SFix::<16, 4>::from(1.0) {operator} SFix::<16, 6>::from(1.0)).raw"));
    }
    for operator in ["<", "=="] {
        FixedParam::refused_mismatch("bool", &format!("SFix::<16, 4>::from(1.0) {operator} SFix::<16, 6>::from(1.0)"));
    }
}

#[test]
fn fix01_ac5_sfix_n_f_multiplied_sfix_m_g() {
    // FIX-01 AC 5: the product of `SFix<16, 4>` and `SFix<8, 2>` is `SFix<24, 6>`, its integer 40 * -7 = -280, its value
    // -280 / 2^6 = -4.375 = 2.5 * -1.75
    let product = "SFix::<16, 4>::from(2.5) * SFix::<8, 2>::from(-1.75)";
    assert_eq!(FixedParam::integer("Int<24>", &format!("({product}).raw")), -280);
    assert_eq!(FixedParam::real(&format!("({product}).to_f64()")), -4.375);
    // exact at the widest operands: (-8)^2 = 64 is 16384 / 2^8 in `SFix<16, 8>`, and 255 * 255 = 65025 fits `UInt<16>`
    assert_eq!(FixedParam::integer("i16", "(SFix::<8, 4>::from(-8.0) * SFix::<8, 4>::from(-8.0)).raw"), 16384);
    assert_eq!(FixedParam::integer("u16", "(UFix::<8, 4> { raw: 255u8 } * UFix::<8, 4> { raw: 255u8 }).raw"), 65025);
    // the product goes on in sums of its own width and scale
    assert_eq!(FixedParam::real(&format!("({product} + SFix::<24, 6>::from(4.375)).to_f64()")), 0.0);
}
