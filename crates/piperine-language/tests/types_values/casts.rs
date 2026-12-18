//! `x as T` as the function `As<T>::cast` of the one `impl` `std` writes for the type of `x` (§1.4.5, Appendix H.10): the rows of the table
//! type, an enum without fields takes the integer types by its declaration, and a pair no impl gives is `E0182`.

use piperine_language::types::CheckedType;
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
