//! Scope: the evaluator of `piperine_language::evaluation` (Part I §3.9, P3): the known value of a required position
//! (`Evaluator::known`), the residual of every other one (`Evaluator::residual`) and the order in which evaluations demand
//! one another. Each test evaluates expressions of a checked source and reads the values or the IR they give.

use piperine_ir::TypeConstant;
use piperine_language::elaboration::{Bindings, CompositeKind, ConstFault, ConstTree};
use piperine_language::evaluation::{EvaluationEnvironment, Evaluator, PositionClass, PositionContent};
use piperine_language::pom::{BodyExpressionId, Design, Reflect};
use piperine_language::types::{Stage, Types, POSITIONS};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::ElaborationForms;

/// A checked source whose `Top` holds the params each test evaluates the defaults of.
struct EvaluatedSource {
    design: Design,
}

impl EvaluatedSource {
    /// The source `items` followed by `module Top() { params }`, with no diagnostic.
    fn new(items: &str, params: &str) -> EvaluatedSource {
        let design = SourceElaboration::design(&format!("{items}\nmodule Top() {{ {params} }}"));
        assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
        EvaluatedSource { design }
    }

    /// The default of the param `name` of `Top`.
    fn default_of(&self, name: &str) -> BodyExpressionId {
        self.design.module("Top").expect("Top").param(name).expect("a param of that name").default().expect("a default").id()
    }

    /// The param `name` of `Top`, as a declaration.
    fn param(&self, name: &str) -> piperine_language::pom::DeclarationId {
        self.design.module("Top").expect("Top").param(name).expect("a param of that name").declaration().id()
    }
}

#[test]
fn eval02_ac1_give_expression_residual_ir_expression_known_value() {
    // EVAL-02 AC 1, the known half: in a required position the evaluator gives the value, over the whole value language
    // (a call, a `match` with its patterns, a `for` with an `if` and an assignment, a block with a struct, a closure called
    // where it is written, an Appendix H method) and builds no IR.
    let items = "struct P { x: u8, y: u8 }\n\
                 enum Shape { Dot, Box(u8, u8) }\n\
                 fn area(s: Shape) -> u8 { match s { Shape::Dot => 0, Shape::Box(w, h) => w * h } }\n\
                 fn evens(n: u8) -> u8 { let s = 0u8; for k in 0..n { if k % 2 == 0 { s += k; } } s }";
    let params = "a: u8 = area(Shape::Box(3, 4)) + evens(5) + 2u8.pow(3) + { let p = P { x: 1, y: 2 }; p.x + p.y } + (|v: u8| v + 1)(1);\n\
                  t: (u8, bool) = (area(Shape::Dot), true);\n\
                  z: u8 = 1 / (a - a);\n\
                  q: u8 = a + 1;";
    let source = EvaluatedSource::new(items, params);
    let types = Types::check(&source.design, "Top").expect("the source is in the subset");
    let mut engine = Evaluator::engine(&source.design, &types);
    let mut evaluator = Evaluator::over(&mut engine);

    // 12 + (0 + 2 + 4) + 8 + 3 + 2
    let a = evaluator.known(source.default_of("a"), &EvaluationEnvironment::new()).expect("a known value");
    assert_eq!(a.scalar(), Some(TypeConstant::Integer(31)));

    // a composite is given taken apart, never as a handle of the evaluator
    let t = evaluator.known(source.default_of("t"), &EvaluationEnvironment::new()).expect("a known value");
    assert_eq!(t.scalar(), None);
    assert_eq!(t.tree(), &ConstTree::Composite { kind: CompositeKind::Tuple, parts: vec![ConstTree::Scalar(TypeConstant::Integer(0)), ConstTree::Scalar(TypeConstant::Bool(true))] });

    // the names the expression reads from outside are the environment's: a param with no value there is no known value
    let mut bindings = Bindings::new();
    bindings.bind(source.param("a"), TypeConstant::Integer(31));
    let q = evaluator.known(source.default_of("q"), &EvaluationEnvironment::with_bindings(bindings)).expect("a known value");
    assert_eq!(q.scalar(), Some(TypeConstant::Integer(32)));
    match evaluator.known(source.default_of("q"), &EvaluationEnvironment::new()) {
        Err(ConstFault::UnboundParam { param, .. }) => assert_eq!(param, source.param("a")),
        other => panic!("a read of an unbound param is said, got {other:?}"),
    }

    // a panic (§1 rule 11) is the fault that says so, at the expression it sits on
    let mut bindings = Bindings::new();
    bindings.bind(source.param("a"), TypeConstant::Integer(31));
    match evaluator.known(source.default_of("z"), &EvaluationEnvironment::with_bindings(bindings)) {
        Err(ConstFault::Panic { expression, .. }) => assert_eq!(expression, source.default_of("z")),
        other => panic!("a division by zero panics, got {other:?}"),
    }

    // The residual half: in a reaction, which asks no known value, the same call is the IR's call, never the 12 it gives.
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- area(Shape::Box(3, 4));"), "Top");
    let text = ir.print_structural();
    assert!(text.contains("q <- area(") && !text.contains("q <- 12"), "{text}");
}

#[test]
fn eval03_ac4_expression_no_required_position_lower_written_not() {
    // EVAL-03 AC 4: a reaction body admits more than `const` (T1 row 22), so nothing there is a required position: the
    // division by zero is lowered as written in its arm and panics in the run (`E0105`) only if the run reaches it; it is no
    // `E0104` at elaboration.
    let source = ElaborationForms::reacting("", "let r = if clk { 1u8 / 0u8 } else { 2u8 }; q <- r;");
    let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|found| panic!("no diagnostic, got {:?}", SourceElaboration::codes(&found)));
    let text = ir.print_structural();
    assert!(text.contains("(1u8 / 0u8)"), "the division stays as written:\n{text}");

    // An operator over literals that cannot fail is lowered as written too: no value the elaborator could compute takes its
    // place outside a required position.
    let ir = SourceElaboration::ir(&ElaborationForms::reacting("", "q <- 3u8 * 4u8 - 1u8;"), "Top");
    let text = ir.print_structural();
    assert!(text.contains("q <- ((3u8 * 4u8) - 1u8)"), "{text}");

    // The read of a `const` is a copy of the value its required position fixed (§3.9.6): that value, not the initializer.
    let ir = SourceElaboration::ir(&ElaborationForms::reacting("const K: u8 = 3u8 * 4u8;", "q <- K;"), "Top");
    let text = ir.print_structural();
    assert!(text.contains("q <- 12u8"), "{text}");
}

#[test]
fn eval03_ac1_position_admits_only_const_const_row_t1() {
    // EVAL-03 AC 1, P3.3: a position that admits only `const` is required, and the rows of T1 say which: 1 to 7 and 18, and no
    // other. The class comes from the row, never from what could be computed.
    let required: Vec<u8> = POSITIONS.iter().filter(|row| PositionClass::of_row(row) == PositionClass::Required).map(|row| row.number).collect();
    assert_eq!(required, [1, 2, 3, 4, 5, 6, 7, 18]);
    for row in POSITIONS.iter().filter(|row| !required.contains(&row.number)) {
        assert_eq!(PositionClass::of_row(row), PositionClass::Residual, "row {}", row.number);
    }

    // what stands there changes nothing in a required row: a condition that selects a leaf is required, not conditional
    let condition = PositionContent::Condition { arms_make_structure: true };
    assert_eq!(PositionClass::of(&POSITIONS[3], condition), PositionClass::Required);
    // outside them the shape of the content decides: a condition whose arm makes structure, a call whose signature has an
    // elaboration-value type, anything else
    let reaction = &POSITIONS[21];
    assert_eq!(PositionClass::of(reaction, condition), PositionClass::Conditional);
    assert_eq!(PositionClass::of(reaction, PositionContent::Condition { arms_make_structure: false }), PositionClass::Residual);
    assert_eq!(PositionClass::of(reaction, PositionContent::Call { elaboration_value_signature: true }), PositionClass::Specialised);
    assert_eq!(PositionClass::of(reaction, PositionContent::Call { elaboration_value_signature: false }), PositionClass::Residual);
    assert_eq!(PositionClass::of(reaction, PositionContent::Plain), PositionClass::Residual);

    // a conditional class reduces exactly when its stage is `const`; the required one always; the others never
    assert!(PositionClass::Conditional.is_reduced_at(Stage::Const) && !PositionClass::Conditional.is_reduced_at(Stage::Param));
    assert!(PositionClass::Required.is_reduced_at(Stage::Const) && !PositionClass::Specialised.is_reduced_at(Stage::Const) && !PositionClass::Residual.is_reduced_at(Stage::Const));

    // a panic is `E0104` in a required position and none elsewhere (in a run it is `E0105`)
    assert_eq!(PositionClass::Required.panic_code(), Some("E0104"));
    assert_eq!(PositionClass::Residual.panic_code(), None);
    let refused = SourceElaboration::run("module Top() { a: u8 = 1u8 / (2u8 - 2u8); }", "Top").expect_err("a division by zero in a param default");
    assert_eq!(SourceElaboration::codes(&refused), ["E0104"]);
}

/// The diagnostics a source gives, by code and message, from the check or from elaboration.
struct Findings;

impl Findings {
    /// The `(code, message)` of each diagnostic `source` gives with `Top` as its top.
    fn of(source: &str) -> Vec<(String, String)> {
        match SourceElaboration::run(source, "Top") {
            Ok(_) => Vec::new(),
            Err(found) => found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect(),
        }
    }
}

#[test]
fn eval02_ac3_required_evaluation_reaches_itself_const_usize_b() {
    // EVAL-02 AC 3, §1.2.3, §3.9.5: a required evaluation that reaches itself is `E0188`, once, its message naming the chain.
    let constants = "const A: usize = B + 1;\nconst B: usize = A + 1;";

    // read by a param default, which the elaborator evaluates
    let found = Findings::of(&ElaborationForms::with_params(constants, "p: usize = A;"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0188");
    assert!(found[0].1.contains("`A` -> `B` -> `A`"), "{found:?}");

    // as an array length, which the checker evaluates on demand
    let found = Findings::of(&ElaborationForms::reaching(&format!("{constants}\nfn f() -> f64 {{ let a: [f64; A] = [0.0; A]; a[0] }}"), &["f()"]));
    assert!(!found.is_empty() && found.iter().all(|(code, _)| code == "E0188"), "{found:?}");
    assert!(found.iter().any(|(_, message)| message.contains("`A` -> `B` -> `A`")), "{found:?}");

    // a length that depends on the function it is written in: evaluating `f()` needs the type the length is part of
    let found = Findings::of(&ElaborationForms::reaching("fn f() -> usize { let a: [f64; f()] = [0.0; 1]; 1 }", &["f()"]));
    assert!(!found.is_empty() && found.iter().all(|(code, _)| code == "E0188"), "{found:?}");
    assert!(found.iter().any(|(_, message)| message.contains("`f` -> `f`")), "{found:?}");
}
