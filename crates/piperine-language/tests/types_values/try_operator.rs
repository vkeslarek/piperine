//! `x?` as the function of `Try` (Appendix H.10): the payload and the result the one `impl` of the operand's type gives, held against the
//! result of the enclosing function or closure.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_language::types::CheckedType;

#[test]
fn name12_ac2_give_x_meaning_match_try_branch_x() {
    // `x?` has the type of `T` in the `impl Try<T, R>` of the operand's type, `R` read against the result of the
    // function or closure: an `Option<f64>` in a function that returns an `f64?` is an `f64`, in a closure the same
    let items = "fn half(x: f64) -> f64? { Some(x / 2.0) }\nfn twice(x: f64) -> f64? { let h = half(x)?; Some(h * 2.0) }\nfn wide(x: u8?) -> u12? { let h = x?; Some(h as u12) }\n";
    let source = CheckedSource::source(items, "let a = twice(1.0);");
    CheckedSource::assert_clean(&source);
    let inside = CheckedSource::source("fn first(o: u8?) -> u8? { let v = o?; Some(v) }", "let a = 1.0;");
    CheckedSource::assert_clean(&inside);
    let payload = CheckedSource::source("fn first(o: u8?) -> u8? { let v = o?; let w = v; Some(w) }", "let a = 1.0;");
    let applied = "fn first(o: u8?) -> u8? { let v = o?; Some(v) }\nmodule Top() { }\nanalog for Top { let r = first(Some(1_u8)); }";
    let design = CheckedSource::design_of(applied);
    assert_eq!(CheckedSource::local_type(applied, "r"), CheckedSource::optional_in(&design, CheckedType::UnsignedInteger(8)));
    CheckedSource::assert_clean(&payload);
}

#[test]
fn name12_ac3_written_function_closure_whose_result_type_has() {
    // a function whose result type no `impl Try` gives for the operand is `E0180` naming `Try`, an operand with no
    // `impl Try` is `E0180` too, and `?` outside a function and a closure stays `E0185`
    let found = CheckedSource::outcome(&CheckedSource::source("fn f(o: u8?) -> u8 { let x = o?; x }", "let y = f(Some(1_u8));"));
    assert!(found.iter().any(|(code, message)| code == "E0180" && message.contains("`Try`")), "{found:?}");
    let found = CheckedSource::outcome(&CheckedSource::source("fn f(o: u8) -> u8? { let x = o?; Some(x) }", "let y = f(1_u8);"));
    assert!(found.iter().any(|(code, message)| code == "E0180" && message.contains("no `Try`")), "{found:?}");
    let found = CheckedSource::outcome(&CheckedSource::source("", "let o: u8? = Some(1_u8); let x = o?;"));
    assert!(found.iter().any(|(code, _)| code == "E0185"), "{found:?}");
}
