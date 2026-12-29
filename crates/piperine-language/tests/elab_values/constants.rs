//! Scope: the const positions (Part I §3.9, P3.5): a `const`, a param default, a `where`, an array length, a const
//! generic argument, a discriminant and a width each evaluate any form or Appendix H method legal in a reaction, through the
//! one evaluator. Each test elaborates a small design and reads the value the position gave.

use piperine_language::elaboration::Elaborator;
use piperine_language::evaluation::{ConstPosition, PositionClass};
use piperine_ir::TypeConstant;
use piperine_language::pom::DesignDiagnostic;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};
use piperine_numbers::arithmetic::NativeFloats;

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
    // Each const position stands in a row that asks a known value.
    for position in ConstPosition::ALL {
        assert_eq!(PositionClass::of_row(position.row()), PositionClass::Required, "{}", position.described());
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
    // levels (`N` up to 128) is read the same way and is laid out (T715)
    for (repr, variants, read, wanted) in [
        ("u8", "A = -1, B = 0, C = 200", "Op::A as i32", "-1"),
        ("u8", "A = -1, B = 0, C = 200", "Op::C as i32", "200"),
        ("u64", "A = -5, B = 5", "Op::A as i32", "-5"),
        ("u100", "A = 1 << 90, B = 3", "Op::B as i32", "3"),
    ] {
        let source = format!("#[derive(Repr)]\n#[repr({repr})]\nenum Op {{ {variants} }}\nconst V: i32 = {read};\nmodule Top() {{ p: i32 = V; }}");
        assert_eq!(WrittenPosition::value_of(&source), Ok(wanted.to_string()), "{source}");
    }
}

#[test]
fn a_literal_open_through_two_lets_is_the_value_a_const_gives() {
    // CALL-02 AC 3 (§1.4.4): `{ let a = 2; let b = a * 3; b + 1 }` is `usize` where a `usize` is expected, and the const is 7
    let source = "const K: usize = { let a = 2; let b = a * 3; b + 1 };\nmodule Top() { p: usize = K; }";
    assert_eq!(WrittenPosition::value_of(source), Ok("7".to_string()), "{source}");
}

#[test]
fn an_f64_constant_uses_the_runtime_rounding() {
    // EVAL-09 (P3.10, Appendix C.2.4): an `f64` method at elaboration goes through the path of the other float formats, the
    // platform's routine the run calls, so a `const` holds the bits Rust's own `f64` gives on this machine. `clamp` keeps a NaN
    // value and a `-0.0` inside its bounds (H.1 rule 3, H.2 rule 4), as Rust's `f64::clamp` does; `div_euclid` is the exact
    // quotient `piperine-numbers` gives the run.
    let (x, y) = (2.5f64, 0.7f64);
    let rows: [(&str, f64); 16] = [
        ("x.sin()", x.sin()), ("x.ln()", x.ln()), ("x.exp()", x.exp()), ("x.tan()", x.tan()), ("x.powf(y)", x.powf(y)),
        ("x.powi(7)", x.powi(7)), ("x.atan2(y)", x.atan2(y)), ("x.hypot(y)", x.hypot(y)), ("x.mul_add(y, 0.1)", x.mul_add(y, 0.1)),
        ("x.cbrt()", x.cbrt()), ("x.exp_m1()", x.exp_m1()), ("y.ln_1p()", y.ln_1p()), ("y.rem_euclid(0.3)", y.rem_euclid(0.3)),
        ("y.div_euclid(0.3)", NativeFloats::div_euclid_f64(y, 0.3)), ("(-0.0).clamp(0.0, 1.0)", (-0.0f64).clamp(0.0, 1.0)),
        ("x.sin() + x.ln() * y", x.sin() + x.ln() * y),
    ];
    for (written, wanted) in rows {
        let source = ElaborationForms::with_params("const X: f64 = 2.5; const Y: f64 = 0.7;", &format!("p: f64 = {{ let x = X; let y = Y; {written} }};"));
        let ir = SourceElaboration::ir(&source, "Top");
        let TypeConstant::Real(value) = IrReading::default_of(&ir, "p") else { panic!("{written}: an f64 default") };
        assert_eq!(value.get().to_bits(), wanted.to_bits(), "{written}: {} against {wanted}", value.get());
    }
    let source = ElaborationForms::with_params("const ZERO: f64 = 0.0;", "p: f64 = (ZERO / ZERO).clamp(0.0, 1.0);");
    let TypeConstant::Real(value) = IrReading::default_of(&SourceElaboration::ir(&source, "Top"), "p") else { panic!("an f64 default") };
    assert!(value.get().is_nan(), "a NaN value stays NaN through `clamp`, got {}", value.get());
}

#[test]
fn a_cast_to_its_own_type_folds_in_a_const() {
    // §1.4.5, the row "a type | the same type | the value" (T505, V23R11): a `bool`, an enum and a composite cast to their own
    // types in a constant expression and in a `const` are the value: `(true as bool) as u8` is 1, `(E::B as E) as u8` is 1,
    // `KB` is `true` and `KF` is 2.0, so `p` is 1 + 1 * 10 + 1 * 100 + 2 * 1000 = 2111 (each was `P0001` "this cast in a constant
    // expression")
    let source = "enum E { A, B }\nconst KB: bool = true as bool;\nconst KF: f64 = ((2.0, 1.0) as (f64, f64)).0;\n\
                  module Top() { p: usize = ((true as bool) as u8) as usize + ((E::B as E) as u8) as usize * 10 + (KB as usize) * 100 + (KF as usize) * 1000; }";
    assert_eq!(WrittenPosition::value_of(source), Ok("2111".to_string()), "{source}");
    let constants = "enum E { A, B }\nconst K: usize = ((true as bool) as u8) as usize + ((E::B as E) as u8) as usize * 10;\nmodule Top() { p: usize = K; }";
    assert_eq!(WrittenPosition::value_of(constants), Ok("11".to_string()), "{constants}");
}

#[test]
fn ref01_ac1_row_constant_family_reached_evaluate_form_type() {
    // REF-01 AC 1 (T264): the `Constant` family of the refusal table is gone; a form it refused is evaluated, a type error is
    // `E0180`, a failure is a panic, `E0104`, and a run past the bound is `E0106`. One form per outcome: a cast of a value to its own type in a `const` folds (`u8` to `u8`, `usize` to
    // `usize`); a `bool` added to an integer is `E0180`; an index past the array is `E0104`; a loop with no end is `E0106`.
    let run = "const K: usize = { let three = (3u8 as u8) as usize; (three as usize) + 1 };\nmodule Top() { p: usize = K; }";
    assert_eq!(WrittenPosition::value_of(run), Ok("4".to_string()), "{run}");
    for (source, code) in [
        ("const K: usize = true + 1;\nmodule Top() { p: usize = K; }", "E0180"),
        ("fn at(k: usize) -> usize { [1usize, 2][k] }\nconst K: usize = at(5);\nmodule Top() { p: usize = K; }", "E0104"),
        ("fn spin() -> usize { let s = 0usize; loop { s += 1; } }\nconst K: usize = spin();\nmodule Top() { p: usize = K; }", "E0106"),
    ] {
        let Err(found) = WrittenPosition::value_of(source) else { panic!("{source} is refused") };
        let codes: Vec<&str> = found.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(codes, [code], "{source}: {found:?}");
    }
    let forms = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/refusal/forms.rs")).expect("the refusal table is readable");
    assert!(!forms.contains("ConstantForm"), "the `Constant` family and its rows are deleted");
}

#[test]
fn an_expect_of_a_none_says_its_message_at_elaboration() {
    // Appendix H.4: `expect` is no method of the library, so a call of it is `E0161` in a const as in a run (CHK-01 AC 6); the name of
    // this test is the one the tasks of the feature cite.
    let source = "fn o() -> u8? { None }\nconst K: u8 = o().expect(\"no tap\");\nmodule Top() { p: u8 = K; }";
    let Err(found) = WrittenPosition::value_of(source) else { panic!("{source} is refused") };
    assert_eq!(found.iter().map(|(code, message)| (code.as_str(), message.as_str())).collect::<Vec<_>>(), [("E0161", "no method `expect` on `Option<u8>`")]);
}

#[test]
fn a_str_literal_pattern_matches_by_text() {
    // §1.6.3: a `str` literal pattern over a `str` matches the text equal to it, inside a tuple as alone
    let source = "const K: i32 = match (\"on\", 2) { (\"off\", _) => 1, (\"on\", 2) => 3, _ => 5 };\nmodule Top() { p: i32 = K; }";
    assert_eq!(WrittenPosition::value_of(source), Ok("3".to_string()));
}

#[test]
fn a_return_of_a_function_value_stays_in_its_fn() {
    // §1.5 (T752): a `return f` inside a loop ends the `fn` that wrote it and no other: the caller goes on to its index past
    // the array, `E0104`
    let source = "fn double(x: f64) -> f64 { x * 2.0 }\nfn pick(n: i32) -> fn(f64) -> f64 { for i in 0..n { if i == 2 { return double; } } double }\nfn past() -> usize { 7 }\nfn check() { let f = pick(5); let a = [1, 2]; let b = a[past()]; }\nfn run() -> i32 { check(); 1 }\nconst K: i32 = run();\nmodule Top() { p: i32 = K; }";
    let Err(found) = WrittenPosition::value_of(source) else { panic!("{source} is refused") };
    assert!(found.iter().any(|(code, _)| code == "E0104"), "{found:?}");
}

#[test]
fn a_method_in_a_generic_fn_reads_the_caller_under_the_callers_arguments() {
    // §2, §3.8.5 (T264): a method of a generic `impl` called inside a generic `fn` leaves the arguments of that `fn` bound, so
    // the receiver `[bool; N]` under a generic enum or an `Option` has the levels of its instance (each was `P0004` "an
    // `encode` of a type with no layout")
    let items = "#[derive(Repr)] enum E<const N: usize> { A, B([bool; N]) }\n\
                 fn local<const N: usize>() -> bool { let e: E<N> = E::B([true; N]); e.encode()[N] }\n\
                 fn given<const N: usize>(e: E<N>) -> bool { e.encode()[N] }\n\
                 fn held<const N: usize>() -> bool { let e: Option<[bool; N]> = Some([true; N]); e.encode()[N] }\n";
    let source = format!("{items}const K: usize = (local::<2>() as usize) + (given(E::B([true; 2])) as usize) * 10 + (held::<2>() as usize) * 100;\nmodule Top() {{ p: usize = K; }}");
    assert_eq!(WrittenPosition::value_of(&source), Ok("111".to_string()), "{source}");
}

#[test]
fn a_call_in_a_const_argument_over_a_generic_parameter_is_typed() {
    // §3.8.5 (T264): a const argument kept for the elaborator is typed where it is written, so its literals have the types
    // the evaluator reads them at (`{two() * N + 1}` was `P0004` "an integer literal the check gave no type")
    let source = "fn two() -> usize { 2 }\nmodule R<const N: usize>(a: Electrical) { n: usize = N; }\n\
                  module T<const N: usize>(a: Electrical) { let x = R::<{two() * N + 1}>(a); }\n\
                  module Top() { signal a: Electrical; let t = T::<2>(a); }";
    let ir = SourceElaboration::ir(source, "Top");
    let held = ir.instance_at("Top.t.x").expect("the instance of R");
    assert_eq!(held.params().first().expect("the param n").to_string(), "5", "{source}");
}

#[test]
fn an_encode_of_a_str_or_a_function_is_a_type_error() {
    // §2 (T264): a `str` or a function has no levels, the program's fault, not a defect of the compiler. Re-pinned from `E0180`: a derive
    // holds where the parts have the trait (H.8 rule 6), so the type has no `encode`, and a method by the dot with no candidate is
    // `E0161` (§3.2.18), as `lt` of a type with no `PartialOrd` is
    for source in [
        "const K: bool = Some(\"a\").encode()[0];\nmodule Top() { p: bool = K; }",
        "#[derive(Repr)] struct P<F> { f: F }\nfn g() -> bool { P { f: |x: u8| x }.encode()[0] }\nconst K: bool = g();\nmodule Top() { p: bool = K; }",
    ] {
        let Err(found) = WrittenPosition::value_of(source) else { panic!("{source} is refused") };
        assert!(found.iter().any(|(code, _)| code == "E0161"), "{source}: {found:?}");
        assert!(found.iter().all(|(code, _)| code != "P0004"), "{source}: {found:?}");
    }
}

#[test]
fn a_const_argument_is_one_value_in_every_position() {
    // §1.2.3, §3.8.5 (T753): a const argument written as an expression over a generic parameter is read by one rule: as the
    // length of a field and of the array given to it (7, each was a length of its own), at a call from a const where it calls a
    // function (1 + 2 * 3 + 1), and in a function value held by a `let`, given to a call and returned (1 + 3 + 1)
    let items = "struct S<const N: usize> { a: [u8; N] }\nfn two() -> usize { 2 }\nfn f<const N: usize>(x: u8) -> u8 { x + N as u8 }\n\
                 fn field<const N: usize>() -> u8 { let s: S<{N + 1}> = S { a: [7u8; {N + 1}] }; s.a[N] }\n\
                 fn called<const N: usize>() -> u8 { f::<{two() * N + 1}>(1u8) }\n\
                 fn held<const N: usize>() -> u8 { let h = f::<{N + 1}>; h(1u8) }\n\
                 fn apply(h: fn(u8) -> u8) -> u8 { h(1u8) }\n\
                 fn given<const N: usize>() -> u8 { apply(f::<{N + 1}>) }\n\
                 fn chosen<const N: usize>() -> fn(u8) -> u8 { f::<{N + 1}> }\n\
                 fn returned() -> u8 { let h = chosen::<3>(); h(1u8) }\n";
    for (form, value) in [("field::<3>()", "7"), ("called::<3>()", "8"), ("held::<3>()", "5"), ("given::<3>()", "5"), ("returned()", "5")] {
        let source = format!("{items}const K: usize = {form} as usize;\nmodule Top() {{ p: usize = K; }}");
        assert_eq!(WrittenPosition::value_of(&source), Ok(value.to_string()), "{form}: {source}");
    }
}

#[test]
fn a_length_and_a_local_type_over_a_call_are_the_value_of_the_call() {
    // §1.2.3, §3.8.5 (T753): a call in the length of an array or in the width of a declared local type is evaluated per
    // instantiation, as in every other const position: 2 * 3 elements, the last one read, and a 6-bit number holding 63
    let items = "fn two() -> usize { 2 }\nfn twice(n: usize) -> usize { 2 * n }\n\
                 fn filled<const N: usize>() -> u8 { let a: [u8; {two() * N}] = [7u8; {two() * N}]; a[5] }\n\
                 fn doubled<const N: usize>() -> u8 { let a: [u8; {twice(N)}] = [9u8; {twice(N)}]; a[5] }\n\
                 fn narrow<const N: usize>() -> u8 { let y: UInt<{two() * N}> = 63u8 as UInt<{two() * N}>; y as u8 }\n";
    for (form, value) in [("filled::<3>()", "7"), ("doubled::<3>()", "9"), ("narrow::<3>()", "63")] {
        let source = format!("{items}const K: usize = {form} as usize;\nmodule Top() {{ p: usize = K; }}");
        assert_eq!(WrittenPosition::value_of(&source), Ok(value.to_string()), "{form}: {source}");
    }
}

#[test]
fn a_length_has_the_value_its_expression_has_at_its_types() {
    // §1 rule 6, §1.4.5: `254u8 + 4u8` wraps to 2 and `300 as u8` is 300 - 256 = 44, in the value of a repeat as in its type, whether
    // the constant is written out or read over a const generic; plain literals are exact: 3_000_000_001 - 3_000_000_000 + 2 is 3
    let items = "fn count() -> usize { let a: [f64; 2] = [1.0; (254u8 + 4u8) as usize]; a.len() }\n\
                 fn wide<const N: usize>() -> usize { let a = [1.0; (N as u8) as usize]; a.len() }\n\
                 fn exact() -> usize { let a = [1.0; 3_000_000_000 + 1 - 3_000_000_000 + 2]; a.len() }\n";
    for (form, value) in [("count()", "2"), ("wide::<300>()", "44"), ("exact()", "3")] {
        let source = format!("{items}module Top() {{ p: usize = {form}; }}");
        assert_eq!(WrittenPosition::value_of(&source), Ok(value.to_string()), "{form}: {source}");
    }
}

#[test]
fn the_width_of_a_written_repr_is_the_value_of_its_constant() {
    // §2 rule 2: `WIDTH` is a const like any other, so a call gives it; a pair of `Phase` and a `bool` has 2 + 1 levels
    let source = "fn levels() -> u32 { 2 }\n\
                  enum Phase { Off, On }\n\
                  impl Repr for Phase {\n\
                      const WIDTH: u32 = levels();\n\
                      fn encode(self) -> [bool; 2] { match self { Phase::Off => [true, false], Phase::On => [false, true] } }\n\
                      fn decode(levels: [bool; 2]) -> Option<Phase> { if levels[0] { Some(Phase::Off) } else { Some(Phase::On) } }\n\
                  }\n\
                  #[derive(Repr)]\nstruct Pair { phase: Phase, flag: bool }\n\
                  module Top() { p: usize = Pair::WIDTH as usize; }";
    assert_eq!(WrittenPosition::value_of(source), Ok("3".to_string()));
}

#[test]
fn a_constant_of_a_written_repr_is_its_levels_wherever_a_pin_starts() {
    // §2 rule 4: the Gray code of `C` is the levels 1 and 1, the word 3 (its discriminant is 2), and of `B` the word 1; so is the default
    // of a param, the value a placement gives, a part of a tuple and an element of an array, and no carrier need hold the type
    let source = "enum Gray { A, B, C }\n\
                  impl Repr for Gray {\n\
                      const WIDTH: u32 = 2;\n\
                      fn encode(self) -> [bool; 2] { match self { Gray::A => [false, false], Gray::B => [true, false], Gray::C => [true, true] } }\n\
                      fn decode(levels: [bool; 2]) -> Option<Gray> { if levels[0] { if levels[1] { Some(Gray::C) } else { Some(Gray::B) } } else if levels[1] { None } else { Some(Gray::A) } }\n\
                  }\n\
                  module Leaf() { g: Gray = Gray::C; t: (u4, [Gray; 2]) = (9, [Gray::B, Gray::C]); }\n\
                  module Top() { let l = Leaf() { g: Gray::B }; }";
    let ir = SourceElaboration::ir(source, "Top");
    let leaf = ir.instance_at("Top.l").expect("the leaf");
    let parts = |value: &TypeConstant| match value {
        TypeConstant::Aggregate(id) => ir.aggregate(*id).parts.clone(),
        other => panic!("a composite, found {other}"),
    };
    let word = |levels: i128| TypeConstant::Integer(levels);
    assert_eq!(leaf.body().params()[0].default, Some(word(3)), "the default of the body");
    assert_eq!(leaf.params()[0], word(1), "the value the placement gives");
    let tuple = parts(&leaf.params()[1]);
    assert_eq!(tuple[0], word(9));
    assert_eq!(parts(&tuple[1]), vec![word(1), word(3)]);
}

#[test]
fn a_written_operator_evaluates_each_operand_once() {
    // §1.5.18: the block that is the right operand runs once, so `n` is 1; in a sum of three it runs once at each level, so 1 + 1 = 2
    let items = "struct V { x: f64 }\nimpl Add for V { fn add(self, rhs: V) -> V { V { x: self.x + rhs.x } } }\n\
                 fn right() -> usize { let n = 0usize; let s = V { x: 0.0 } + { n += 1; V { x: 1.0 } }; n }\n\
                 fn left() -> usize { let n = 0usize; let s = { n += 1; V { x: 1.0 } } + { n += 1; V { x: 1.0 } } + V { x: 0.0 }; n }\n";
    for (form, value) in [("right()", "1"), ("left()", "2")] {
        let source = format!("{items}module Top() {{ p: usize = {form}; }}");
        assert_eq!(WrittenPosition::value_of(&source), Ok(value.to_string()), "{form}: {source}");
    }
}

#[test]
fn a_length_read_again_has_the_value_of_the_instance_that_reads_it() {
    // §3.8.3: one written length is 2 * 2 + 1 = 5 in `both::<2>()` and 2 * 300 + 1 = 601 in `both::<300>()`, and the cast 2 and 44, however
    // often and in whatever order the instances are read; a length over a constant is one value in both, 3 * 4 = 12
    let items = "const SIDE: usize = 3 * side();\nfn side() -> usize { 4 }\n\
                 fn both<const N: usize>() -> usize { let a = [0.0; N * 2 + 1]; let b = [0.0; (N as u8) as usize]; let c = [0.0; SIDE + 0]; (a.len() * 100 + b.len()) * 100 + c.len() }\n";
    for (form, value) in [("both::<2>()", "50212"), ("both::<300>()", "6014412"), ("both::<2>() + both::<300>() + both::<2>()", "6114836")] {
        let source = format!("{items}module Top() {{ p: usize = {form}; }}");
        assert_eq!(WrittenPosition::value_of(&source), Ok(value.to_string()), "{form}: {source}");
    }
}

#[test]
fn a_loop_over_one_hundred_thousand_wide_integers_ends_with_their_sum() {
    // §1.8.9: 0 + 1 + .. + 99 999 is 100 000 * 99 999 / 2, each integer a constant of its own past 2^100; a search of the constants made
    // so far at each one would make this 5 * 10^9 comparisons
    let source = "fn base() -> u128 { 1u128 << 100 }\n\
                  fn total() -> usize { let s = 0usize; for k in base()..(base() + 100_000u128) { s += (k - base()) as usize; } s }\n\
                  module Top() { p: usize = total(); }";
    assert_eq!(WrittenPosition::value_of(source), Ok("4999950000".to_string()));
}
