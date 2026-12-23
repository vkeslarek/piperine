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
