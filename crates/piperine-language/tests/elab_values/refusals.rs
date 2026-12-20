//! Scope: the codes the front end gives a value form it refuses in each position it is lowered in: a param value, an analog
//! body and a digital reaction give one code for one fault, the same in each.

use piperine_language_fixtures::elaboration::SourceElaboration;

#[test]
fn a_missing_default_is_one_code_in_a_body() {
    // H.8 rule 4: a struct that neither derives nor implements `Default` has no `default`; `Default::default()` at it and
    // `P4::default()` are `E0187`, and nothing else, wherever the function that reads it is called
    let cases = [
        "#[derive(Repr)] struct P4(i32);\nfn make() -> f64 { let p: P4 = Default::default(); 1.0 }",
        "#[derive(Repr)] struct P4(i32);\nfn make() -> f64 { let p = P4::default(); 1.0 }",
    ];
    for items in cases {
        for (position, source) in super::control::ThreePositions::sources(items, "make()") {
            let refused = SourceElaboration::run(&source, "Top").expect_err(position);
            assert_eq!(SourceElaboration::codes(&refused), ["E0187"], "{position}: {items}");
        }
    }
}
