//! Scope: a model's `impl` of an operator trait for a type of its crate (docs/spec Part I §1.5, Appendix H.10): the
//! operator is the call of that `impl`'s function in a reaction, in an `analog` block and in a const context. Values from
//! source run in `piperine-api`'s `session` target and `piperine-parity`'s `source_values`.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

/// The items of the tests: `P` with `impl Add for P` (`10 x + rhs.x`) and `impl Mul for P` (`x * rhs.x`).
struct OperatorItems;

impl OperatorItems {
    /// The struct and its two operator impls.
    const ITEMS: &'static str = "#[derive(Repr)] struct P { x: f64 }\n\
                                 impl Add for P { fn add(self, rhs: P) -> P { P { x: self.x * 10.0 + rhs.x } } }\n\
                                 impl Mul for P { fn mul(self, rhs: P) -> P { P { x: self.x * rhs.x } } }";
}

/// A model's `impl` of an operator trait for a type of its crate: `+` and `*` on a `P` are calls of the `impl`'s `add` and `mul`
/// in a reaction and in `analog`. The IR holds the two functions of the impls, each called where its operator is written, and no
/// operator over the struct itself.
#[test]
fn name07_ac2_model_implements_operator_trait_type_crate_operator() {
    let reaction = ElaborationForms::reacting(OperatorItems::ITEMS, "let s = P { x: 1.0 } + P { x: 2.0 }; let m = P { x: 3.0 } * P { x: 4.0 }; q <- (s.x + m.x) as u8;");
    let analog = ElaborationForms::analog_calling(OperatorItems::ITEMS, "(P { x: v(a) } + P { x: 2.0 }).x + (P { x: v(a) } * P { x: 4.0 }).x");
    for source in [reaction, analog] {
        let ir = SourceElaboration::ir(&source, "Top");
        let names: Vec<String> = ir.functions().map(|f| f.name().to_string()).collect();
        assert_eq!(names, ["P.std::traits::Add.add", "P.std::traits::Mul.mul"], "{source}");
        let text = ir.print_structural();
        let body = &text[text.find("body Top").expect("the body Top")..text.find("\nfn ").expect("the functions")];
        assert!(body.contains("\"P.std::traits::Add.add\"(") && body.contains("\"P.std::traits::Mul.mul\"("), "{text}");
        assert!(!body.contains(": t0) + (") && !body.contains(": t0) * ("), "an operator over the struct itself: {text}");
    }
}

/// The constant evaluator calls a model's operator `impl`: a `const` initializer and a param default that add and multiply `P`s
/// fold to the values the `impl`s compute (`10 * 1 + 2`, `3 * 4`, `10 * 2 + 5`), never the field-wise sum or product.
#[test]
fn a_user_operator_impl_folds_in_a_const() {
    let items = format!("{}\nconst C: f64 = (P {{ x: 1.0 }} + P {{ x: 2.0 }}).x;\nconst Q: f64 = (P {{ x: 3.0 }} * P {{ x: 4.0 }}).x;", OperatorItems::ITEMS);
    let values = IrReading::param_values(&ElaborationForms::with_params(&items, "c: f64 = C; q: f64 = Q; t: f64 = (P { x: 2.0 } + P { x: 5.0 }).x;"));
    assert_eq!(values, ["12.0", "12.0", "25.0"]);
}
