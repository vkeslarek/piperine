//! `x as T` as the function `As<T>::cast` of the one `impl` `std` writes for the type of `x` (§1.4.5, Appendix H.10): the rows of the table
//! type, an enum without fields takes the integer types by its declaration, and a pair no impl gives is `E0182`.

use piperine_language::types::{CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;

#[test]
fn name10_ac1_type_x_t_t_cast_x_one() {
    // every row of §1.4.5 is an `impl As<T>` of `std` and types as the target: an integer to an integer or a float, a float
    // to an integer or a float, a `bool` to an integer, an enum without fields to an integer, and a type to itself
    let body = "let n: u8 = 7; let s: i16 = -3; let x: f64 = 2.5; let h: f16 = 1.5; let flag = true; let color = Pick::Two;\
                let a = n as u32; let b = s as u8; let c = n as f64; let d = x as i32; let e = x as f32; let f = h as f64; let g = flag as u4; let i = color as u8; let j = x as f64;";
    let items = "enum Pick { One, Two }";
    let source = CheckedSource::source(items, body);
    CheckedSource::assert_clean(&source);
    for (name, wanted) in [("a", CheckedType::UnsignedInteger(32)), ("b", CheckedType::UnsignedInteger(8)), ("c", CheckedType::F64), ("d", CheckedType::Integer(32)), ("e", CheckedType::F32), ("f", CheckedType::F64), ("g", CheckedType::UnsignedInteger(4)), ("i", CheckedType::UnsignedInteger(8)), ("j", CheckedType::F64)] {
        assert_eq!(CheckedSource::local_type(&source, name), wanted, "`{name}` has the type of the cast");
    }
}

#[test]
fn name10_ac2_x_t_has_no_impl_report_e0182() {
    // a pair no `impl As<T>` gives is `E0182` naming both types: a float to a `bool`, a `str` to a number, a struct to an
    // integer, an enum with fields to an integer, an integer to an enum
    let items = "struct Plain { a: u8 }\nfn plain() -> Plain { Plain { a: 1 } }\nenum Choice { Empty, Full(u8) }\nenum Pick { One, Two }";
    for (body, from, to) in [("let x: f64 = 1.0; let y = x as bool;", "f64", "bool"), ("let y = \"a\" as f64;", "str", "f64"), ("let y = plain() as u8;", "Plain", "u8"), ("let y = Choice::Empty as u8;", "Choice", "u8"), ("let n: u8 = 1; let y = n as Pick;", "u8", "Pick")] {
        let found = CheckedSource::outcome(&CheckedSource::source(items, body));
        assert!(found.iter().any(|(code, message)| code == "E0182" && message.contains(from) && message.contains(to)), "`{body}`: {found:?}");
    }
}

#[test]
fn a_cast_of_a_type_parameter_is_the_as_impl_its_bound_gives() {
    // `a as f64` through `T: As<f64>` is the bound's `cast` and types as `f64`; a target the bound does not give is `E0182`
    let items = "fn wide<T: As<f64>>(a: T) -> f64 { a as f64 }\nfn narrow<T: As<f64>>(a: T) -> u8 { a as u8 }";
    let found = CheckedSource::outcome(&CheckedSource::source(items, "let w = wide(1.5); let n = narrow(1.5);"));
    assert!(found.iter().filter(|(code, _)| code == "E0182").count() == 1, "{found:?}");
    assert!(found.iter().any(|(code, message)| code == "E0182" && message.contains("u8")), "{found:?}");
}

#[test]
fn an_enum_without_fields_satisfies_an_as_bound_and_one_with_fields_does_not() {
    // §1.3.7: an enum without fields implements `As<uN>` and `As<iN>`, a row the trait table answers as it answers for any type, so
    // the bound check and the cast read the one row; an enum with a field has none: `E0187` at the call, `E0182` at the cast
    let items = "enum Plain { One, Two }\nenum Full { Empty, Held(u8) }\nfn narrow<T: As<u8>>(x: T) -> u8 { x as u8 }";
    assert_eq!(CheckedSource::outcome(&CheckedSource::source(items, "let n = narrow(Plain::Two);")), []);
    let found = CheckedSource::outcome(&CheckedSource::source(items, "let n = narrow(Full::Empty);"));
    assert!(found.iter().any(|(code, message)| code == "E0187" && message.contains("As")), "{found:?}");
    let found = CheckedSource::outcome(&CheckedSource::source(items, "let n = Full::Empty as u8;"));
    assert!(found.iter().any(|(code, _)| code == "E0182"), "{found:?}");
}

/// §1.4.5, §3.8.7: a cast through a bound reads the `impl`s the bound implies, as the bound check does: `T: EnumWithoutFields`
/// has `As<UInt<M>>` and `As<Int<M>>` by the blanket impls of `std`, so `x as u8` and `x as i16` check clean and give the
/// discriminant by value in a param value; `x as f64`, which no impl the bound implies gives, is `E0182`.
#[test]
fn a_cast_through_a_bound_reads_the_impls_it_implies() {
    let items = "enum E { A, B, C }\nfn c<T: EnumWithoutFields>(x: T) -> u8 { x as u8 }\nfn d<T: EnumWithoutFields>(x: T) -> i16 { x as i16 }\n";
    let src = format!("{items}module Top() {{ a: f64 = c(E::C) as f64; b: f64 = d(E::B) as f64; }}\n");
    assert_eq!(CheckedSource::standard_findings(&src), []);
    assert_eq!(piperine_language_fixtures::elaboration_forms::IrReading::param_values(&src), ["2.0".to_string(), "1.0".to_string()]);
    let refused = CheckedSource::standard_findings("enum E { A, B, C }\nfn c<T: EnumWithoutFields>(x: T) -> f64 { x as f64 }\nmodule Top() { a: f64 = c(E::C); }\n");
    assert_eq!(refused, [("E0182".to_string(), "no `as` conversion from `T` to `f64`".to_string())]);
}

#[test]
fn name10_ac3_x_t_written_x_t_give_x() {
    // §1.4.5, the last row: a cast of a value to its own type types as that type and is the warning `W0101` naming it, at the
    // operand; a cast that converts is not warned about
    let src = CheckedSource::source("", "let n: u8 = 7; let same = n as u8; let wide = n as u32;");
    let design = CheckedSource::design_of(&src);
    let types = Types::check(&design, "Top").unwrap_or_else(|d| panic!("{:?}", CheckedSource::messages(&d)));
    assert_eq!(types.local(CheckedSource::binding(&design, "same")), Some(&CheckedType::UnsignedInteger(8)));
    let warnings = types.warnings();
    assert_eq!(CheckedSource::codes(warnings), ["W0101"], "{:?}", CheckedSource::messages(warnings));
    assert!(warnings[0].diagnostic.is_warning());
    assert!(warnings[0].diagnostic.message.contains("`u8`"), "{}", warnings[0].diagnostic.message);
    assert_eq!(CheckedSource::snippet(&src, &warnings[0]), "n");
}
