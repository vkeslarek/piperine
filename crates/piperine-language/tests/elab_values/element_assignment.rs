//! Scope: an element of a local array is a place (Part I §1.5.12): `out[k] = x;` in a `fn` lowers to an
//! assignment whose place is the local and the projection of the element, with no `E0900` and no `P0001`.

use piperine_ir::{Expression, Ir, Projection, Statement};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::ElaborationForms;

/// The assignments an elaborated design holds.
struct ElementAssignments;

impl ElementAssignments {
    /// The steps of every assignment whose place reaches inside a local, in the order of the arena.
    fn element_paths(ir: &Ir) -> Vec<Vec<Projection>> {
        let mut found = Vec::new();
        for expression in ir.expressions() {
            let (Expression::Block { statements, .. } | Expression::ForRange { body: statements, .. }) = expression else { continue };
            for statement in statements {
                if let Statement::Assign { place, .. } = ir.statement(*statement) {
                    if !place.path.is_empty() {
                        found.push(place.path.clone());
                    }
                }
            }
        }
        found
    }
}

#[test]
fn sm12_ac2_out_k_x_written_fn_out_local() {
    // SM-12 AC 2: `out[k] = x;` in a `fn` with `out` a local array (written `r#out`, since `out` is a keyword) assigns the element: the IR holds an assignment
    // whose place is `out` and the projection of an element, for a literal index, a loop variable and a compound
    // assignment alike.
    let items = "fn fill(x: f64) -> f64 {\n    let r#out = [0.0; 4];\n    r#out[2] = x;\n    for k in 0..4 { r#out[k] = x; }\n    r#out[1] += x;\n    r#out[0] + r#out[3]\n}";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["fill(2.0)"]), "Top");
    let paths = ElementAssignments::element_paths(&ir);
    assert_eq!(paths.len(), 3, "three element assignments: {paths:?}");
    assert!(paths.iter().all(|path| matches!(path.as_slice(), [Projection::Index(_)])), "each is one element: {paths:?}");
}
