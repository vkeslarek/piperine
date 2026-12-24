//! Scope: the programs of the rows of the compatibility ledger (`tests/support/compat_ledger.tsv`) that hold several forms,
//! so no test of one form holds the row: each test writes every form of its row.

use piperine_language_fixtures::checked::CheckedSource;
use piperine_ir::TypeConstant;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The programs, judged.
struct Program;

impl Program {
    /// The codes of checking `body` in the `analog` block of `Top`, after the items `items`.
    fn codes(items: &str, body: &str) -> Vec<String> {
        CheckedSource::standard_findings(&CheckedSource::source(items, body)).into_iter().map(|(code, _)| code).collect()
    }
}

#[test]
fn a_const_fn_an_expect_and_an_order_of_bools_are_refused() {
    // EVAL-04, CHK-01, NAME-07: the keyword `const fn`, `Option::expect` and the order on `bool` and `Option<bool>` are removed
    assert!(Program::codes("const fn f() {}", "").contains(&"E0900".to_string()));
    assert_eq!(Program::codes("", "let o: Option<u8> = Some(3); let r = o.expect(\"a reading\");"), ["E0161"]);
    assert_eq!(Program::codes("", "let a = true < false;"), ["E0180"]);
    // nothing calls the function, so the check of every item judges it
    let ordered = CheckedSource::standard_model_findings(&CheckedSource::source("fn order(a: bool?, b: bool?) -> bool { a < b }", ""));
    assert!(!ordered.is_empty() && ordered.iter().all(|(code, _)| code == "E0180"), "{ordered:?}");
}

#[test]
fn a_type_fixed_only_later_and_a_sparse_discriminant_without_repr_are_refused() {
    // CALL-02, EVAL-04: `None`, `[]` and a float literal typed from a later use are `E0181`; a sparse or negative discriminant
    // is one of `#[repr(uN)]` only, else `E0111`
    for body in ["let n = None; let m: u8? = n;", "let e = []; let f: [f64; 0] = e;", "let x = 1.5; let y: f32 = x;"] {
        assert_eq!(Program::codes("", body), ["E0181"], "{body}");
    }
    for variants in ["A, B = 2", "A = -1, B"] {
        let items = format!("#[derive(Repr)]\nenum Op {{ {variants} }}\nfn f(o: Op) -> u8 {{ 0 }}");
        assert_eq!(Program::codes(&items, "let h = f;"), ["E0111"], "{variants}");
    }
}

#[test]
fn an_inherent_function_stands_beside_a_trait_function_on_a_nature() {
    // NAME-06: a nature of the crate takes an inherent `impl` and a trait `impl`, and both functions are called on a node
    let source = "nature Rail;\nimpl Potential<Voltage> for Rail {}\nimpl Rail { fn volts(self) -> f64 { v(self) } }\n\
                  trait Halved { fn halved(self) -> f64; }\nimpl Halved for Rail { fn halved(self) -> f64 { v(self) / 2.0 } }\n\
                  module Top() { signal a: Rail; signal o: Electrical; }\nanalog for Top { v(a) +> 1.0; v(o) +> a.volts() + a.halved(); }\n";
    CheckedSource::assert_standard_top_clean(source, "Top");
}

#[test]
fn a_trailing_option_is_left_out_or_passed_either_way_and_t_question_is_option_t() {
    // a trailing `Option<T>` parameter is left out (`None`) or passed a `T` or an `Option<T>`; `Option<T>` and `T?` are one type;
    // an unbound `Option<u8>` param is `None`. Each param of `Top` below is its value computed by hand
    let source = "fn given(b: f64?) -> f64 { b.unwrap_or(7.0) }\nfn long(a: Option<f64>) -> f64? { a }\nfn short(a: f64?) -> Option<f64> { a }\n\
                  module Top() { p: f64 = given(); q: f64 = given(2.0); s: f64 = given(Some(3.0)); n: f64 = given(None); \
                  t: f64 = short(long(Some(2.5))).unwrap_or(0.0); k: u8?; u: u8 = k.unwrap_or(3); }\n";
    let ir = SourceElaboration::ir(source, "Top");
    let params: Vec<TypeConstant> = ir.instance_at("Top").expect("the top instance").params().iter().copied().collect();
    // in the order written: `p`, `q`, `s`, `n`, `t`, then `k` (an `Option`) and `u`
    let reals: Vec<TypeConstant> = [7.0, 2.0, 3.0, 7.0, 2.5].into_iter().map(|value: f64| TypeConstant::Real(value.into())).collect();
    assert_eq!(params[..5], reals[..], "{}", ir.print_structural());
    assert_eq!(params[6], TypeConstant::Integer(3), "{}", ir.print_structural());
}
