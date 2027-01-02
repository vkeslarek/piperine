//! Scope: the evaluator of `piperine_language::evaluation` (Part I §3.9, P3): the known value of a required position
//! (`Evaluator::known`), the residual of every other one (`Evaluator::residual`) and the order in which evaluations demand
//! one another. Each test evaluates expressions of a checked source and reads the values or the IR they give.

use piperine_ir::TypeConstant;
use piperine_language::elaboration::{Bindings, CompositeKind, ConstFault, ConstTree};
use piperine_language::evaluation::{EvaluationEnvironment, EvaluationLimits, Evaluator, PositionClass, PositionContent};
use piperine_language::pom::{BodyExpressionId, Design, Reflect};
use piperine_language::types::{PositionRow, Stage, Types, POSITIONS};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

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
    // EVAL-03 AC 1, P3.3: a position that admits only `const` is required, and the rows of T1 say which: 1 to 4 and 18, and no
    // other; row 7, the default of a param, is `param` since live-param-defaults (re-pinned). Row 5 admits what each parameter
    // declares, its stream clause asked by `ConstPosition::StreamName`. The class comes from the row, never from what could be computed.
    let required: Vec<u8> = POSITIONS.iter().filter(|row| PositionClass::of_row(row) == PositionClass::Required).map(|row| row.number).collect();
    assert_eq!(required, [1, 2, 3, 4, 18]);
    for row in POSITIONS.iter().filter(|row| !required.contains(&row.number)) {
        assert_eq!(PositionClass::of_row(row), PositionClass::Residual, "row {}", row.number);
    }

    // what stands there changes nothing in a required row: a condition that selects a leaf is required, not conditional
    let condition = PositionContent::Condition { arms_make_structure: true };
    assert_eq!(PositionClass::of(&POSITIONS[3], condition), PositionClass::Required);
    // outside them the shape of the content decides: a condition whose arm makes structure, a call whose signature has an
    // elaboration-value type, anything else
    let reaction = PositionRow::numbered(22);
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

#[test]
fn eval07_ac1_required_evaluation_passes_step_limit_appendix_c() {
    // EVAL-07 AC 1, Appendix C.2: a step is one call or one loop iteration of a required evaluation, and the step after the limit
    // is `E0106` naming the evaluation. The defaults are the ones C.2.1 writes.
    let limits = EvaluationLimits::default();
    assert_eq!((limits.steps, limits.specialisations, limits.instance_depth), (1 << 24, 1024, 1024));

    // two loops that each stay under their own limit of 2^24 iterations, 10 000 000 each, take 20 000 000 steps together
    let items = "fn spin() -> u32 { let s = 0u32; for i in 0..10000000u32 { s += 1; } for j in 0..10000000u32 { s += 1; } s }";
    let found = Findings::of(&ElaborationForms::with_params(items, "total: u32 = spin();"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0106");
    assert!(found[0].1.contains("`spin`") && found[0].1.contains("16777216"), "{found:?}");

    // the limit is the engine's, held in one `EvaluationLimits`, and the steps count from zero at each required evaluation: a
    // loop of 20 iterations and one call is 21 steps, which fits a limit of 25 asked twice and passes a limit of 10
    let source = EvaluatedSource::new("fn few() -> u32 { let s = 0u32; for i in 0..20u32 { s += 1; } s }", "total: u32 = few();");
    let types = Types::check(&source.design, "Top").expect("the source is in the subset");
    let mut engine = Evaluator::engine(&source.design, &types);
    engine.set_limits(EvaluationLimits { steps: 25, ..limits });
    for _ in 0..2 {
        let total = Evaluator::over(&mut engine).known(source.default_of("total"), &EvaluationEnvironment::new()).expect("within the limit");
        assert_eq!(total.scalar(), Some(TypeConstant::Integer(20)));
    }
    engine.set_limits(EvaluationLimits { steps: 10, ..limits });
    match Evaluator::over(&mut engine).known(source.default_of("total"), &EvaluationEnvironment::new()) {
        Err(ConstFault::Coded { code, message, .. }) => assert!(code == "E0106" && message.contains("`few`") && message.contains("10 steps"), "{code} {message}"),
        other => panic!("the step after the limit is E0106, got {other:?}"),
    }
}

#[test]
fn a_composite_let_of_a_module_is_computed_once_for_each_instance_that_reads_it() {
    // §8.1.19, Appendix C.1.1: a module-body `let` is one value of its instance. The loop of `setup` is 101 steps, its call one
    // of them: a limit of 150 fits one evaluation of the `let` and not two, within one required evaluation and across several,
    // and a limit of 5 fits none, so what passes under it read the value already computed. Another value of the param the `let`
    // reads is another instance, and computes its own.
    let items = "fn setup(n: u32) -> (u32, u32) { let s = 0u32; for i in 0..100u32 { s += n; } (s, s + 1) }";
    let params = "n: u32 = 1; a: u32 = table.0 + table.1; b: u32 = table.1; let table = setup(n);";
    let source = EvaluatedSource::new(items, params);
    let types = Types::check(&source.design, "Top").expect("the source is in the subset");
    let mut engine = Evaluator::engine(&source.design, &types);
    let limits = EvaluationLimits::default();
    let bound = |value: i128| {
        let mut bindings = Bindings::new();
        bindings.bind(source.param("n"), TypeConstant::Integer(value));
        EvaluationEnvironment::with_bindings(bindings)
    };
    let mut read = |name: &str, value: i128, steps: u64| {
        engine.set_limits(EvaluationLimits { steps, ..limits });
        let known = Evaluator::over(&mut engine).known(source.default_of(name), &bound(value));
        known.expect("within the limit").scalar()
    };
    assert_eq!(read("a", 1, 150), Some(TypeConstant::Integer(201)));
    assert_eq!(read("b", 1, 5), Some(TypeConstant::Integer(101)));
    assert_eq!(read("b", 2, 150), Some(TypeConstant::Integer(201)));
    assert_eq!(read("a", 2, 5), Some(TypeConstant::Integer(401)));
}

#[test]
fn edge7_recursion_s_type_const_arguments_grow_level() {
    // Edge case 7: a recursion whose const arguments grow at each level has no end; it stops at the specialisation limit of one
    // function, `E0106` naming the function, never a hang and never a raw panic.
    let items = "fn grow<const N: usize>() -> usize { grow::<{ N + 1 }>() }";
    let found = Findings::of(&ElaborationForms::reaching(items, &["grow::<1>()"]));
    assert!(found.iter().any(|(code, message)| code == "E0106" && message.contains("`grow`")), "{found:?}");
}

#[test]
fn an_evaluated_recursion_whose_type_argument_doubles_is_e0106() {
    // Appendix C.2: 40 levels end, at a type of 2^40 values: the evaluation stops at the limit on the parts of a type
    let items = "fn grow<T>(x: T, n: u32) -> u32 { if n == 0 { 0 } else { grow((x, x), n - 1) } }";
    let found = Findings::of(&ElaborationForms::with_params(items, "total: u32 = grow(1.0, 40);"));
    assert!(found.iter().any(|(code, message)| code == "E0106" && message.contains("`grow`") && message.contains("65536 parts")), "{found:?}");
}

/// One body of value code (statements, a loop with a `break`, an assignment, a `match` with a guard, a call and a method) written in
/// every family of positions.
struct SameForm;

impl SameForm {
    /// The function the form calls.
    const ITEMS: &str = "fn squared(n: u8) -> u8 { n.pow(2) }";

    /// The positions, each with a design that writes the form there (`@` where only a value known at elaboration stands, `#` where a
    /// carrier may be read) and the value of the param `p` of `Top` where the design holds it in one.
    const POSITIONS: [(&str, &str, Option<&str>); 15] = [
        ("a const", "const NINE: u8 = @;\nmodule Top() { p: u8 = NINE; }", Some("36")),
        ("a param default", "module Top() { p: u8 = @; }", Some("36")),
        ("a bound param value", "module Kid(a: Electrical) { g: u8 = 0; }\nmodule Top() { p: u8 = 0; let kid = Kid(gnd) { g: @ }; }", None),
        ("an array length", "module Top() { p: usize = [0u8; @ as usize].len(); }", Some("36")),
        ("a trip count", "module Kid(a: Electrical) {}\nmodule Top() { for j in 0..(@ / 12) { let kid = Kid(gnd); } }", None),
        ("a generation condition", "module Kid(a: Electrical) {}\nmodule Top() { if @ == 36 { let kid = Kid(gnd); } }", None),
        ("an initial value", "module Top() { signal q: Bit<u8> = @; }", None),
        ("a where", "module Top() { p: u8 = 1 where @ == 36; }", None),
        ("a definition", "module Top() { signal c: Bit<u8> = 0; signal q: Bit<u8>; q = #; }", None),
        ("a guard", "module Top() { signal clk: Bit = false; signal c: Bit<u8> = 0; signal q: Bit<u8> = 0; }\ndigital for Top { on clk.rise() && # == 36 { q <- 1; } }", None),
        ("a reaction", "module Top() { signal clk: Bit = false; signal c: Bit<u8> = 0; signal q: Bit<u8> = 0; }\ndigital for Top { on clk.rise() { q <- #; } }", None),
        ("an event argument", "module Top() { signal q: Bit<u8> = 0; }\ndigital for Top { on at(@ as f64 * 1n) { q <- 1; } }", None),
        ("a selector", "module Top() { signal c: Bit<u8> = 0; signal o: Electrical; }\nanalog for Top { if # == 36 { v(o) +> 1.0; } else { i(o) +> 0.0; } }", None),
        ("a contribution", "module Top() { signal c: Bit<u8> = 0; signal o: Electrical; }\nanalog for Top { i(o) +> # as f64; }", None),
        ("a function body", "fn body(c: u8) -> u8 { # }\nmodule Top() { p: u8 = body(0); }", Some("36")),
    ];

    /// The form that starts from `start`: with 0 it is 0 + 0 + 1 + 2 + 3 = 6, whose square is 36.
    fn from(start: &str) -> String {
        format!("{{ let s = {start}; for k in 0..9u8 {{ if k == 4 {{ break; }} s += k; }} match Some(s) {{ Some(n) if n > 5 => squared(n), _ => 0 }} }}")
    }

    /// The design that writes the form at the position of `source`.
    fn design(source: &str) -> String {
        format!("{}\n{}", Self::ITEMS, source.replace('@', &Self::from("0u8")).replace('#', &Self::from("c")))
    }

    /// The files of the sources of the crate, each by its path under `src/`, whose code (comments left out) holds `text`.
    fn sources_with(text: &str) -> Vec<String> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut open = vec![root.clone()];
        let mut found = Vec::new();
        while let Some(at) = open.pop() {
            if at.is_dir() {
                open.extend(std::fs::read_dir(&at).expect("a directory of the crate").map(|entry| entry.expect("an entry").path()));
                continue;
            }
            let source = std::fs::read_to_string(&at).expect("a source of the crate");
            if source.lines().any(|line| !line.trim_start().starts_with("//") && line.contains(text)) {
                found.push(at.strip_prefix(&root).expect("a path under src").to_string_lossy().to_string());
            }
        }
        found.sort();
        found
    }
}

#[test]
fn eval01_ac1_evaluate_value_language_expressions_statements_patterns_calls() {
    // EVAL-01 AC 1: the same form is written in every position and each evaluates it, to the same value where a param holds it
    for (position, source, value) in SameForm::POSITIONS {
        let source = SameForm::design(source);
        let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|found| panic!("{position}: {found:?}\n{source}"));
        if let Some(value) = value {
            let params: Vec<String> = ir.instance_at("Top").expect("the top").params().iter().map(ToString::to_string).collect();
            assert_eq!(params, [value], "{position}\n{source}");
        }
    }
    // one evaluator: the residual mode has one implementor and is entered at one place, and the engine of the known mode is one type
    assert_eq!(SameForm::sources_with("Evaluator::residual("), ["elaboration/value/expressions.rs"]);
    assert_eq!(SameForm::sources_with("ResidualLowering<'d, 't> for "), ["elaboration/value/residual_lowering.rs"]);
    assert_eq!(SameForm::sources_with("pub struct ConstEval<"), ["elaboration/constants/evaluator.rs"]);
    // what the evaluator replaced is gone: the table of the positions it did not reach, and the lowering of a function given handles
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for gone in ["elaboration/families.rs", "elaboration/functions/handles.rs"] {
        assert!(!source.join(gone).exists(), "{gone} is no second evaluator");
    }
    // the bodies of a reaction, of `analog` and of a function ask no known value (rows 22 to 24 of T1)
    for row in POSITIONS.iter().filter(|row| (22..=24).contains(&row.number)) {
        assert_eq!(PositionClass::of_row(row), PositionClass::Residual, "row {}", row.number);
    }
}

#[test]
fn eval07_ac1_the_step_limit_is_said_in_a_length_a_repeat_and_a_discriminant() {
    // EVAL-07 AC 1, Appendix C.2: a required evaluation the checker asks for (an array length, a repeat length, a discriminant)
    // that passes the step limit is `E0106`, never the checker's `E0188` or `E0180` for a value it did not get.
    let spin = "fn spin() -> usize { let s = 0usize; loop { s += 1; } }";
    let length = ElaborationForms::reaching(&format!("{spin}\nfn f() -> f64 {{ let a: [f64; spin()] = [0.0; 1]; 0.0 }}"), &["f()"]);
    let repeat = ElaborationForms::reaching(&format!("{spin}\nfn f() -> f64 {{ let a = [0.0; spin()]; 0.0 }}"), &["f()"]);
    let discriminant = ElaborationForms::reaching(&format!("{spin}\n#[repr(u8)]\nenum E {{ A = spin(), B }}"), &["E::B as u8"]);
    for (position, source) in [("an array length", length), ("a repeat length", repeat), ("a discriminant", discriminant)] {
        let found = Findings::of(&source);
        assert!(!found.is_empty() && found.iter().all(|(code, _)| code == "E0106"), "{position}: {found:?}");
        assert!(found.iter().any(|(_, message)| message.contains("`spin`") && message.contains("step limit")), "{position}: {found:?}");
    }
}

#[test]
fn eval07_ac1_a_loop_with_no_call_is_cut_by_the_step_limit_too() {
    // Appendix C.2.1: each iteration is a step, taken before the loop's own count, so under the default limits a bare `loop` in a
    // `const` and in a param default is `E0106` as one inside a call is.
    let constant = Findings::of("const X: u32 = { let s = 0u32; loop { s += 1; } };\nmodule Top() { a: f64 = X as f64; }");
    assert_eq!(constant.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0106"], "{constant:?}");
    let default = Findings::of("module Top() { p: u32 = { let s = 0u32; loop { s += 1; } }; }");
    assert_eq!(default.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0106"], "{default:?}");
}

#[test]
fn eval02_ac3_a_chain_through_a_function_names_the_function() {
    // §3.9.5: a `const` that depends on itself through a function it calls is `E0188`, the message naming the chain with the
    // function in it.
    let found = Findings::of(&ElaborationForms::with_params("const A: usize = f();\nfn f() -> usize { A + 1 }", "p: usize = A;"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0188");
    assert!(found[0].1.contains("`A` -> `f` -> `A`"), "{found:?}");
}

#[test]
fn eval03_ac5_f64_d_1_declared_under_d_0() {
    // EVAL-03 AC 5: a condition over a const generic reduces nothing where no arm makes structure, so every arm is checked at
    // the instantiation: `[f64; D - 1]` under `if D > 0` is `E0104` at `D = 0`, and elaborates at `D = 1`
    let f = "fn f<const D: usize>(x: f64) -> f64 { if D > 0 { let ys: [f64; D - 1] = [0.0; D - 1]; x } else { x } }";
    let top = "module Top() { signal o: Electrical; }\nanalog for Top";
    let at_zero = format!("{f}\n{top} {{ v(o) +> f::<0>(1.0); }}");
    let found = SourceElaboration::codes(&SourceElaboration::run(&at_zero, "Top").expect_err("a length of `D - 1` at `D = 0`"));
    assert!(found.iter().any(|code| code == "E0104"), "{found:?}");
    let at_one = format!("{f}\n{top} {{ v(o) +> f::<1>(1.0); }}");
    SourceElaboration::ir(&at_one, "Top");
}

#[test]
fn arrays_and_tuples_have_the_repr_of_their_parts() {
    // §2 rules 1, 4 and 11: element 0 and field `.0` are the lowest levels, `decode` reads back what `encode` gave, and a bound
    // `T: Repr`, the call by the dot and the call by the trait's path find the same layout, at any depth
    let items = "#[derive(Repr, PartialEq)] struct Pair { a: u2, b: bool }\n\
                 fn levels<T: Repr>(x: T) -> usize { x.encode().len() }\n\
                 fn read_back<T: Repr + PartialEq>(x: T) -> bool { T::decode(x.encode()) == Some(x) }\n\
                 fn array() -> bool { let back: Option<[u2; 2]> = Repr::decode([1u2, 2u2].encode()); back == Some([1u2, 2u2]) }\n\
                 fn tuple() -> bool { let back: Option<(u2, bool)> = Repr::decode(Repr::encode((1u2, true))); back == Some((1u2, true)) }";
    let params = "order: bool = [1u2, 2u2].encode() == [true, false, false, true] && (1u2, true).encode() == [true, false, true];\n\
                  back: bool = array() && tuple();\n\
                  nested: usize = levels([(1u2, [true, false]), (2u2, [false, true])]) + levels([Pair { a: 1, b: true }]) + levels((Some(1u2), 1.0f32));\n\
                  same: bool = read_back([(1u2, true), (3u2, false)]) && read_back((Pair { a: 2, b: true }, [5u7; 3]));";
    // 2 * (2 + 2) + 3 + (3 + 32)
    assert_eq!(IrReading::param_values(&format!("{items}\nmodule Top() {{ {params} }}")), ["true", "true", "46", "true"]);
}

#[test]
fn a_chain_of_lets_longer_than_a_stack_segment_is_read() {
    // each link is read inside the one after it: the walk takes stack as it goes, however long the chain is
    let links: String = (1..=20_000).map(|link| format!("let x{link} = x{} + 1.0;\n", link - 1)).collect();
    SourceElaboration::ir(&format!("module Top() {{\nlet x0 = 1.0;\n{links}signal c: Bit<f64> = x20000;\n}}"), "Top");
}
