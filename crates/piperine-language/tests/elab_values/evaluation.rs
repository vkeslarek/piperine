//! Scope: the evaluator of `piperine_language::evaluation` (Part I §3.9, P3): the known value of a required position
//! (`Evaluator::known`), the residual of every other one (`Evaluator::residual`) and the order in which evaluations demand
//! one another. Each test evaluates expressions of a checked source and reads the values or the IR they give.

use piperine_ir::TypeConstant;
use piperine_language::elaboration::{Bindings, CompositeKind, ConstFault, ConstTree};
use piperine_language::evaluation::{Environment, Evaluator};
use piperine_language::pom::{BodyExpressionId, Design, Reflect};
use piperine_language::types::Types;
use piperine_language_fixtures::elaboration::SourceElaboration;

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
    let a = evaluator.known(source.default_of("a"), &Environment::new()).expect("a known value");
    assert_eq!(a.scalar(), Some(TypeConstant::Integer(31)));

    // a composite is given taken apart, never as a handle of the evaluator
    let t = evaluator.known(source.default_of("t"), &Environment::new()).expect("a known value");
    assert_eq!(t.scalar(), None);
    assert_eq!(t.tree(), &ConstTree::Composite { kind: CompositeKind::Tuple, parts: vec![ConstTree::Scalar(TypeConstant::Integer(0)), ConstTree::Scalar(TypeConstant::Bool(true))] });

    // the names the expression reads from outside are the environment's: a param with no value there is no known value
    let mut bindings = Bindings::new();
    bindings.bind(source.param("a"), TypeConstant::Integer(31));
    let q = evaluator.known(source.default_of("q"), &Environment::with_bindings(bindings)).expect("a known value");
    assert_eq!(q.scalar(), Some(TypeConstant::Integer(32)));
    match evaluator.known(source.default_of("q"), &Environment::new()) {
        Err(ConstFault::UnboundParam { param, .. }) => assert_eq!(param, source.param("a")),
        other => panic!("a read of an unbound param is said, got {other:?}"),
    }

    // a panic (§1 rule 11) is the fault that says so, at the expression it sits on
    let mut bindings = Bindings::new();
    bindings.bind(source.param("a"), TypeConstant::Integer(31));
    match evaluator.known(source.default_of("z"), &Environment::with_bindings(bindings)) {
        Err(ConstFault::Panic { expression, .. }) => assert_eq!(expression, source.default_of("z")),
        other => panic!("a division by zero panics, got {other:?}"),
    }
}
