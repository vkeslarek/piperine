//! Scope: the const positions (Part I §3.9, P3.5): a `const`, a param default, a `where`, an array length, a const
//! generic argument, a discriminant and a width each evaluate any form or Appendix H method legal in a reaction, through the
//! one evaluator. Each test elaborates a small design and reads the value the position gave.

use piperine_language::elaboration::{Elaborator, FamilyLowering, FamilyTable, PositionFamily};
use piperine_language::evaluation::{ConstPosition, PositionClass};
use piperine_language::pom::DesignDiagnostic;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A const position, written as the source of a `Top` whose param `p: usize` reads the value the position
/// gave the form.
#[derive(Debug, Clone, Copy)]
enum WrittenPosition {
    /// The initializer of a `const`.
    Constant,
    /// The default of a param.
    ParamDefault,
    /// The `where` of a param, which holds only for the value.
    ParamWhere,
    /// The `where` of a `fn`, which holds only for the value.
    FunctionWhere,
    /// The length of an array type.
    ArrayLength,
    /// The length of an array repeat.
    RepeatLength,
    /// A const generic argument.
    ConstArgument,
    /// The discriminant of an enum variant.
    Discriminant,
    /// The width of an integer type.
    Width,
}

impl WrittenPosition {
    /// Every position, in the order the requirement lists them.
    const ALL: [WrittenPosition; 9] = [
        WrittenPosition::Constant,
        WrittenPosition::ParamDefault,
        WrittenPosition::ParamWhere,
        WrittenPosition::FunctionWhere,
        WrittenPosition::ArrayLength,
        WrittenPosition::RepeatLength,
        WrittenPosition::ConstArgument,
        WrittenPosition::Discriminant,
        WrittenPosition::Width,
    ];

    /// The source of `Top` with `form`, an expression of type `usize` whose value is `value`, written at this position.
    fn source(self, form: &str, value: usize) -> String {
        match self {
            WrittenPosition::Constant => format!("const K: usize = {form};\nmodule Top() {{ p: usize = K; }}"),
            WrittenPosition::ParamDefault => format!("module Top() {{ p: usize = {form}; }}"),
            WrittenPosition::ParamWhere => format!("module Top() {{ p: usize = {value} where p == {form}; }}"),
            WrittenPosition::FunctionWhere => format!("fn w<const N: usize>() -> usize where N == {form} {{ N }}\nmodule Top() {{ p: usize = w::<{value}>(); }}"),
            WrittenPosition::ArrayLength => format!("fn length(a: [u8; {form}]) -> usize {{ a.len() }}\nmodule Top() {{ p: usize = length([0; {value}]); }}"),
            WrittenPosition::RepeatLength => format!("module Top() {{ p: usize = [0u8; {form}].len(); }}"),
            WrittenPosition::ConstArgument => format!("fn w<const N: usize>() -> usize {{ N }}\nmodule Top() {{ p: usize = w::<{{ {form} }}>(); }}"),
            WrittenPosition::Discriminant => format!("#[derive(Repr)]\n#[repr(u8)]\nenum E {{ A = {form}, B = 255 }}\nmodule Top() {{ p: usize = E::A as usize; }}"),
            WrittenPosition::Width => format!("module Top() {{ p: usize = (0 as UInt<{{ {form} }}>).leading_zeros() as usize; }}"),
        }
    }

    /// The value of `p` once `Top` of `source` is elaborated, or the codes and messages that kept it from one.
    fn value_of(source: &str) -> Result<String, Vec<(String, String)>> {
        let said = |found: &[DesignDiagnostic]| found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>();
        let design = SourceElaboration::design(source);
        if !design.diagnostics().is_empty() {
            return Err(said(design.diagnostics()));
        }
        let ir = Elaborator::new(&design).run("Top").map_err(|found| said(&found))?;
        let top = ir.instance_at("Top").expect("the top instance");
        Ok(top.params().first().expect("the param p").to_string())
    }
}

/// A form a reaction admits: the expression, of type `usize`, and the value a run gives it.
struct Form {
    /// What the form is.
    name: &'static str,
    /// The expression.
    written: String,
    /// The value, from 1 to 60 so it is a length, a discriminant and a width alike.
    value: usize,
}

impl Form {
    /// The forms the requirement names: an `if`, a block, `checked_add`, `bool::then`, and every `f64` method of Appendix
    /// H.2.
    fn all() -> Vec<Form> {
        vec![
            Form { name: "an `if`", written: "if 2u8 > 1u8 { 5 } else { 6 }".to_string(), value: 5 },
            Form { name: "a block", written: "{ let a = 2usize; let b = a * 3; b + 1 }".to_string(), value: 7 },
            // 200 + 100 overflows `u8` (`None`), 250 + 5 does not (H.1)
            Form { name: "`checked_add`", written: "200u8.checked_add(100).map(|v| v as usize).unwrap_or(9) + 250u8.checked_add(5).map(|v| v as usize - 250).unwrap_or(0)".to_string(), value: 14 },
            Form { name: "`bool::then`", written: "(3u8 > 2u8).then(|| 11usize).unwrap_or(0) + (3u8 < 2u8).then(|| 50usize).unwrap_or(1)".to_string(), value: 12 },
            Form::float_methods(),
        ]
    }

    /// Every method of `f64` in Appendix H.2, each read once, summed and brought into 1 to 60; the value is what the same
    /// methods give in Rust.
    fn float_methods() -> Form {
        let (x, y) = (0.3f64, 1.7f64);
        let terms: [(&str, f64); 40] = [
            ("x.abs()", x.abs()), ("x.sqrt()", x.sqrt()), ("x.powf(y)", x.powf(y)), ("x.powi(3)", x.powi(3)), ("x.exp()", x.exp()),
            ("x.ln()", x.ln()), ("x.log10()", x.log10()), ("x.log2()", x.log2()), ("x.sin()", x.sin()), ("x.cos()", x.cos()),
            ("x.tan()", x.tan()), ("x.asin()", x.asin()), ("x.acos()", x.acos()), ("x.atan()", x.atan()), ("x.atan2(y)", x.atan2(y)),
            ("x.sinh()", x.sinh()), ("x.cosh()", x.cosh()), ("x.tanh()", x.tanh()), ("y.floor()", y.floor()), ("y.ceil()", y.ceil()),
            ("y.round()", y.round()), ("y.trunc()", y.trunc()), ("y.fract()", y.fract()), ("x.min(y)", x.min(y)), ("x.max(y)", x.max(y)),
            ("y.clamp(0.0, 1.0)", y.clamp(0.0, 1.0)), ("x.signum()", x.signum()), ("y.rem_euclid(x)", y.rem_euclid(x)), ("x.hypot(y)", x.hypot(y)),
            ("y.copysign(-1.0)", y.copysign(-1.0)), ("x.mul_add(y, 2.0)", x.mul_add(y, 2.0)), ("x.to_degrees()", x.to_degrees()),
            ("x.to_radians()", x.to_radians()), ("y.div_euclid(x)", y.div_euclid(x)), ("x.cbrt()", x.cbrt()), ("x.exp_m1()", x.exp_m1()),
            ("x.ln_1p()", x.ln_1p()), ("if x.is_nan() { 1.0 } else { 2.0 }", 2.0), ("if x.is_finite() { 3.0 } else { 4.0 }", 3.0),
            ("if x.is_infinite() { 5.0 } else { 6.0 }", 6.0),
        ];
        let sum: f64 = terms.iter().map(|(_, value)| value).sum();
        let written = terms.iter().map(|(text, _)| *text).collect::<Vec<_>>().join(" + ");
        Form {
            name: "the `f64` methods",
            written: format!("{{ let x = 0.3f64; let y = 1.7f64; ((({written}) * 1000.0) as usize) % 60 + 1 }}"),
            value: ((sum * 1000.0) as usize) % 60 + 1,
        }
    }
}

#[test]
fn eval04_ac1_form_appendix_h_method_legal_reaction_written() {
    // Each const position asks the one evaluator, so an `if`, a block, `checked_add`, `bool::then` and the
    // methods of `f64` are evaluated wherever only `const` is admitted, with the value a run gives them. Before T253 an
    // untyped literal in the arm of an `if` was refused at a length, a const argument and a discriminant, and `checked_add`
    // and `bool::then` at every one of these positions (`P0001`).
    // Each const position stands in a row that asks a known value, in the family that calls the evaluator (T253 flips it).
    let family = FamilyTable::ROWS.iter().find(|row| row.family == PositionFamily::ConstContexts).expect("the const row");
    assert_eq!(family.lowering, FamilyLowering::Evaluator);
    for position in ConstPosition::ALL {
        assert_eq!(PositionClass::of_row(position.row()), PositionClass::Required, "{}", position.described());
        assert!(family.position_rows.contains(&position.row().number), "{} stands in the const family", position.described());
    }
    for form in Form::all() {
        for position in WrittenPosition::ALL {
            let source = position.source(&form.written, form.value);
            match WrittenPosition::value_of(&source) {
                Ok(value) => assert_eq!(value, form.value.to_string(), "{} at {position:?}:\n{source}", form.name),
                Err(found) => panic!("{} at {position:?} is evaluated, got {found:?}:\n{source}", form.name),
            }
        }
    }
}


#[test]
fn an_ordinary_fn_is_called_in_a_const() {
    // EVAL-04 (§3.9.3, §3.9.4): a function written with no modifier is called in a `const`, a length and a const argument; the
    // same function called outside a const context gives the same value.
    let items = "fn square(x: usize) -> usize { x * x }\nconst K: usize = square(3);\nfn width(a: [u8; square(2)]) -> usize { a.len() }\n\
                 fn w<const N: usize>() -> usize { N }\nmodule Top() { p: usize = square(3) + width([0; 4]) + w::<{ square(2) }>() + K; }";
    assert_eq!(WrittenPosition::value_of(items), Ok("26".to_string()));
}

#[test]
fn a_discriminant_under_repr_is_the_value_a_cast_reads() {
    // EVAL-04 AC 4 (§1.3.7): a sparse or a negative discriminant under `#[repr(uN)]` is the value `as` reads. A tag of more than 64
    // levels checks (`N` up to 128), but no device lays it out, so a design that holds one is refused by name.
    for (repr, variants, read, wanted) in [
        ("u8", "A = -1, B = 0, C = 200", "Op::A as i32", "-1"),
        ("u8", "A = -1, B = 0, C = 200", "Op::C as i32", "200"),
        ("u64", "A = -5, B = 5", "Op::A as i32", "-5"),
    ] {
        let source = format!("#[derive(Repr)]\n#[repr({repr})]\nenum Op {{ {variants} }}\nconst V: i32 = {read};\nmodule Top() {{ p: i32 = V; }}");
        assert_eq!(WrittenPosition::value_of(&source), Ok(wanted.to_string()), "{source}");
    }
    let wide = "#[derive(Repr)]\n#[repr(u100)]\nenum Op { A = 1 << 90, B = 3 }\nconst V: i32 = Op::B as i32;\nmodule Top() { p: i32 = V; }";
    let Err(found) = WrittenPosition::value_of(wide) else { panic!("a tag of 100 levels is laid out by no device") };
    assert_eq!(found, [("P0001".to_string(), "an enum whose tag has more than 64 levels, which no device lays out is not supported yet".to_string())]);
}

#[test]
fn a_literal_open_through_two_lets_is_the_value_a_const_gives() {
    // CALL-02 AC 3 (§1.4.4): `{ let a = 2; let b = a * 3; b + 1 }` is `usize` where a `usize` is expected, and the const is 7
    let source = "const K: usize = { let a = 2; let b = a * 3; b + 1 };\nmodule Top() { p: usize = K; }";
    assert_eq!(WrittenPosition::value_of(source), Ok("7".to_string()), "{source}");
}
