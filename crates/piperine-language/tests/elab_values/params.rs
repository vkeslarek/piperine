//! Scope: constants and params of `piperine_language::elaboration`: `ConstEval` folds the
//! subset (a `const` item once, IEEE 754 throughout, a param read only through its binding);
//! the bound values, defaults and `where` conditions of placements join later.


use piperine_ir::{TypeConstant, Expression, IrReal, ValueType};
use piperine_language::elaboration::{Bindings, ConstEval, ConstFault};
use piperine_language::pom::{Design, BodyExpressionId, Reflect};
use piperine_language::types::Types;
use piperine_language_fixtures::elaboration::SourceElaboration;

const SOURCE: &str = "
const A: f64 = BOLTZMANN_CONSTANT / ELEMENTARY_CHARGE;
const B: f64 = A * A + A;
fn square(x: f64) -> f64 { let y = x * x; y }
const C: f64 = square(3.0) + 2.0_f64.sqrt();
const NAN_FREE: bool = 1.0 / 0.0 > 1.0e308 && !(2.0 < 1.0);
module Top() {
    p: f64 = B;
    q: f64 = B * 2.0;
    r: f64 = C;
    s: bool = NAN_FREE;
    t: f64 = 1.0 / 0.0;
}
";

/// The design and its checked types: every case below evaluates one expression of `SOURCE`.
struct Case {
    design: Design,
}

impl Case {
    fn new() -> Case {
        let design = SourceElaboration::design(SOURCE);
        assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
        Case { design }
    }

    /// The default of the param `name` of `Top`.
    fn default_of(&self, name: &str) -> BodyExpressionId {
        let param = self.design.module("Top").expect("Top").param(name).expect("a param of that name");
        param.default().expect("a default").id()
    }
}

/// The constants the param tests expect.
struct ExpectedConstants;

impl ExpectedConstants {
    fn real(value: f64) -> TypeConstant {
        TypeConstant::Real(IrReal::new(value))
    }
}

#[test]
fn a_const_read_is_folded_once() {
    let case = Case::new();
    let types = Types::check(&case.design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&case.design, &types);
    assert_eq!(eval.evaluations(), 0);

    // `B` reads `A` twice and `A` reads `BOLTZMANN_CONSTANT` and `ELEMENTARY_CHARGE`: four items, each folded once.
    let (p, q) = (case.default_of("p"), case.default_of("q"));
    let k_b_over_q = 1.380649e-23_f64 / 1.602176634e-19;
    let b = k_b_over_q * k_b_over_q + k_b_over_q;
    assert_eq!(eval.value(p, &Bindings::new()), Ok(ExpectedConstants::real(b)), "bit-exact against Rust's own f64 arithmetic");
    assert_eq!(eval.value(q, &Bindings::new()), Ok(ExpectedConstants::real(b * 2.0)));
    assert_eq!(eval.evaluations(), 4, "BOLTZMANN_CONSTANT, ELEMENTARY_CHARGE, A and B, once each however many reads");
    assert_eq!(eval.value(p, &Bindings::new()), Ok(ExpectedConstants::real(b)));
    assert_eq!(eval.evaluations(), 4, "a third read folds nothing");
}

#[test]
fn functions_methods_and_logic_fold() {
    let case = Case::new();
    let types = Types::check(&case.design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&case.design, &types);
    assert_eq!(eval.value(case.default_of("r"), &Bindings::new()), Ok(ExpectedConstants::real(9.0 + 2.0_f64.sqrt())));
    assert_eq!(eval.value(case.default_of("s"), &Bindings::new()), Ok(TypeConstant::Bool(true)));
}

#[test]
fn division_by_zero_is_infinity_not_an_error() {
    let case = Case::new();
    let types = Types::check(&case.design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&case.design, &types);
    assert_eq!(eval.value(case.default_of("t"), &Bindings::new()), Ok(ExpectedConstants::real(f64::INFINITY)));
}

#[test]
fn a_param_read_with_no_binding_is_not_constant() {
    let design = SourceElaboration::design("module Top() { a: f64 = 1.0; b: f64 = a * 2.0; }");
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let types = Types::check(&design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&design, &types);
    let top = design.module("Top").expect("Top");
    let param = |name: &str| top.param(name).expect("the param").declaration().id();
    let default = |name: &str| top.param(name).expect("the param").default().expect("a default").id();

    // Nothing bound: the read of `a` is reported to the caller, naming the param.
    match eval.value(default("b"), &Bindings::new()) {
        Err(ConstFault::UnboundParam { param: read, .. }) => assert_eq!(read, param("a")),
        other => panic!("expected an unbound param, got {other:?}"),
    }
    // Bound: the same expression folds.
    let mut bindings = Bindings::new();
    bindings.bind(param("a"), ExpectedConstants::real(4.0));
    assert_eq!(eval.value(default("b"), &bindings), Ok(ExpectedConstants::real(8.0)));
}

#[test]
fn an_environment_function_is_dynamic() {
    // A placement's param block is fixed at stage `param` (§8.1.19): `temperature()` there is `E0323`, reported by the type checker
    // before the evaluator, which would report it as needing a run, is reached.
    let design = SourceElaboration::design("module Leaf() { x: f64 = 1.0; }\nmodule Top() { let l = Leaf { x: temperature().unwrap_or(1.0) }(); }");
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let found = Types::check(&design, "Top").expect_err("an environment function is later than `param`");
    assert_eq!(SourceElaboration::codes(&found), ["E0323"]);
}

#[test]
fn a_where_is_recorded_over_the_body_params() {
    let ir = SourceElaboration::ir("module Top() { r: f64 = 1.0 where r > 0.0; k: f64 = 2.0 where k * r >= 0.0; }", "Top");
    let text = ir.print_structural();
    assert!(text.contains("param r: f64 = 1.0 where (r > 0.0)"), "{text}");
    assert!(text.contains("param k: f64 = 2.0 where ((k * r) >= 0.0)"), "{text}");
    // The condition reads the body's own params, not numbers: a host `set` of `r` reaches it.
    let body = ir.bodies().next().expect("one body");
    let check = body.params()[0].check.expect("a recorded condition");
    assert!(matches!(ir.expression(check), piperine_ir::Expression::Binary { left: lhs, .. } if matches!(ir.expression(*lhs), piperine_ir::Expression::Param(0))));
}

const LEAF: &str = "module Leaf(p: Electrical) { a: f64 = 3.0; b: f64 = 4.0; }\n";

#[test]
fn an_unset_param_takes_its_default() {
    let src = format!("{LEAF}module Top() {{ signal n: Electrical; let l = Leaf {{ b: 5.0 }}(n); let m = Leaf {{ }}(n); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let values = |path: &str| ir.instance_at(path).expect("the instance").params().iter().map(|c| c.to_string()).collect::<Vec<_>>();
    assert_eq!(values("Top.l"), ["3.0", "5.0"], "`a` takes its default, `b` the given value");
    assert_eq!(values("Top.m"), ["3.0", "4.0"], "both default");
}

#[test]
fn a_required_param_left_out_is_e0319() {
    let src = "module Leaf() { r: f64; }\nmodule Top() { let l = Leaf { }(); }";
    let err = SourceElaboration::run(src, "Top").expect_err("`r` has no default");
    assert_eq!(SourceElaboration::codes(&err), ["E0319"]);
    assert!(err[0].diagnostic.message.contains("Top.l"), "{}", err[0].diagnostic.message);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "Leaf { }()", "at the placement");

    // The top itself is a placement with no values: a required param of it is just as unbound.
    let src = "module Top() { r: f64; }";
    let err = SourceElaboration::run(src, "Top").expect_err("a top with a required param");
    assert_eq!(SourceElaboration::codes(&err), ["E0319"]);
}

#[test]
fn a_false_where_is_e0317_with_the_path() {
    let src = "module Leaf() { r: f64 where r > 0.0; }\nmodule Top() { let r1 = Leaf { r: -1.0 }(); }";
    let err = SourceElaboration::run(src, "Top").expect_err("-1.0 breaks `r > 0.0`");
    assert_eq!(SourceElaboration::codes(&err), ["E0317"]);
    assert!(err[0].diagnostic.message.contains("Top.r1.r"), "names the param's path: {}", err[0].diagnostic.message);
    let span = err[0].diagnostic.span();
    assert_eq!(&src[span.start..span.end], "-1.0", "at the value that broke it");
    // A value inside the condition is accepted.
    SourceElaboration::ir("module Leaf() { r: f64 where r > 0.0; }\nmodule Top() { let r1 = Leaf { r: 1.0 }(); }", "Top");
}

#[test]
fn a_bound_value_that_is_not_constant_is_refused() {
    // A value that reads a param of the parent is lowered from msl-digital T32 on (DIG-09 AC 11); a method of `f64` is folded at
    // elaboration, bit for bit with the run (SM-17), and one that needs a run is `E0323`, reported by the checker (§8.1.19)
    let src = "module Leaf() { r: f64 = 1.0; }\nmodule Top() { k: f64 = 2.0; let a = Leaf { r: (2.0).sin() }(); }";
    let printed = SourceElaboration::ir(src, "Top").print_structural();
    assert!(printed.contains(&format!("{:?}", 2.0f64.sin())), "the method is folded where the value is bound:\n{printed}");
    let src = "module Leaf() { r: f64 = 1.0; }\nmodule Top() { let b = Leaf { r: temperature().unwrap_or(1.0) }(); }";
    let err = SourceElaboration::run(src, "Top").expect_err("the value needs a run");
    assert_eq!(SourceElaboration::codes(&err), ["E0323"]);
    let span = err[0].diagnostic.span();
    // re-pinned: the judge reports at the whole bound value, the root of the position, and no longer at the call inside it
    assert_eq!(&src[span.start..span.end], "temperature().unwrap_or(1.0)", "anything that needs a run is later than `param`");
}

#[test]
fn a_phase_a_form_in_a_bound_value_is_evaluated() {
    // CV-36 AC 1 (replaces the `match` this test file pinned as a form the evaluator does not fold):
    // a `match` in a bound value is evaluated at elaboration, and the param of the parent it reads
    // is read as the value of the child (DIG-09 AC 11).
    let src = "module Leaf() { r: f64 = 1.0; }\nmodule Top() { k: f64 = 2.0; let a = Leaf { r: match 1 { _ => k } }(); }";
    SourceElaboration::ir(src, "Top");
}

#[test]
fn a_param_read_is_never_folded() {
    // A `const` is its value in the body; a param stays a read, however constant its default.
    let src = "const C: f64 = 2.0;\nmodule Top() { k: f64 = 3.0; }\nanalog for Top { let x = k * 2.0; let y = C * 4.0; }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert!(text.contains("let x = (k * 2.0)"), "a param read prints as a read: {text}");
    assert!(text.contains("let y = (2.0 * 4.0)"), "a const read is its value: {text}");
    let body = ir.bodies().next().expect("one body");
    let first = body.analog().expect("an analog block")[0];
    let piperine_ir::Statement::Let { initial_value: init, .. } = ir.statement(first) else { panic!("a `let`") };
    let piperine_ir::Expression::Binary { left: lhs, .. } = ir.expression(*init) else { panic!("a product") };
    assert_eq!(ir.expression(*lhs), &piperine_ir::Expression::Param(0));
}

/// The designs of the integer, enum and `Option` param tests, and what they place: the owner of the helpers they share.
struct Placed;

impl Placed {
    /// A `Child` with the params `params` read by the `analog` block `uses`, and a `Top` that places it with `binding`.
    fn child_with(params: &str, uses: &str, binding: &str) -> String {
        format!(
            "#[derive(Repr, PartialEq)]\nenum Mode {{ Fast, Slow }}\n\
             module Child(o: Electrical) {{ {params} }}\n\
             analog for Child {{ {uses} }}\n\
             module Top() {{ signal n: Electrical; let k = Child(n) {binding}; }}"
        )
    }

    /// The variant and the parts of the aggregate `constant` of `ir`.
    fn aggregate(ir: &piperine_ir::Ir, constant: &TypeConstant) -> (Option<u32>, Vec<TypeConstant>) {
        match constant {
            TypeConstant::Aggregate(id) => (ir.aggregate(*id).variant, ir.aggregate(*id).parts.clone()),
            other => panic!("expected an aggregate, found {other:?}"),
        }
    }

    /// The IR of `src` and the params of its placed instance `Top.k`.
    fn params(src: &str) -> (piperine_ir::Ir, Vec<TypeConstant>) {
        let ir = SourceElaboration::ir(src, "Top");
        let params = ir.instance_at("Top.k").expect("the placed instance").params().iter().copied().collect();
        (ir, params)
    }
}

#[test]
fn an_integer_param_is_bound_and_read() {
    // PI-01 AC 1, AC 2: `n: u8 = 4 where n >= 1` is 4 when nothing binds it and 7 when a placement does.
    let params = "n: u8 = 4 where n >= 1;";
    let uses = "i(o) +> 1.0;";
    assert_eq!(Placed::params(&Placed::child_with(params, uses, "{ }")).1, [TypeConstant::Integer(4)]);
    assert_eq!(Placed::params(&Placed::child_with(params, uses, "{ n: 7 }")).1, [TypeConstant::Integer(7)]);
    let src = Placed::child_with(params, uses, "{ n: 0 }");
    let err = SourceElaboration::run(&src, "Top").expect_err("0 breaks `n >= 1`");
    assert_eq!(SourceElaboration::codes(&err), ["E0317"], "the `where` holds for an integer");
}

#[test]
fn count_as_f64_reaches_the_contribution() {
    // PI-01 AC 3: `n as f64` in `analog` is a conversion of the param read, in the body of every instance.
    let ir = SourceElaboration::ir(&Placed::child_with("n: u8 = 4;", "i(o) +> n as f64;", "{ n: 7 }"), "Top");
    assert!(ir.expressions().any(|e| matches!(e, Expression::Cast { to: ValueType::F64, .. })), "the conversion is lowered");
    assert_eq!(ir.instance_at("Top.k").expect("instance").params().iter().copied().collect::<Vec<_>>(), [TypeConstant::Integer(7)]);
}

#[test]
fn an_integer_default_converts_with_as() {
    // Part I §1 rule 1: an `as` in a default is the one conversion; `m: u16 = 3.0 as u16` folds to 3.
    let params = "m: u16 = 3.0 as u16; w: i8 = 0 - 2;";
    assert_eq!(Placed::params(&Placed::child_with(params, "i(o) +> 1.0;", "{ }")).1, [TypeConstant::Integer(3), TypeConstant::Integer(-2)]);
}

#[test]
fn an_enum_param_selects_its_arm() {
    // PI-02 AC 1, AC 2: the param holds the bound variant (its index in the enum), and a `match` on it is in the body.
    let params = "md: Mode = Mode::Fast;";
    let uses = "i(o) +> match md { Mode::Fast => 1.0, Mode::Slow => 2.0 };";
    let (ir, defaults) = Placed::params(&Placed::child_with(params, uses, "{ }"));
    let (bound_ir, bound) = Placed::params(&Placed::child_with(params, uses, "{ md: Mode::Slow }"));
    assert_eq!(Placed::aggregate(&ir, &defaults[0]).0, Some(0), "`Fast` is the first variant");
    assert_eq!(Placed::aggregate(&bound_ir, &bound[0]).0, Some(1), "`Slow` is the second");
}

#[test]
fn an_option_param_left_out_is_none() {
    // PI-03 AC 1, explicit-unknowns EU-06 AC 1 (check C20): an `Option<T>` param no instance binds is `None`.
    let (ir, params) = Placed::params(&Placed::child_with("rs: Option<f64>;", "i(o) +> 1.0;", "{ }"));
    // re-pinned by T250 (C148): the param is the `Option<f64>` enum, so its constant names its variant, `None` (0), with no part
    assert_eq!(Placed::aggregate(&ir, &params[0]), (Some(0), vec![]), "no part: `None`");
}

#[test]
fn an_unbound_option_param_is_none() {
    // explicit-unknowns C20 (EU-06 AC 1), owed to params-and-io B5 (GAPS L28): the top itself is a placement
    // with no values, so its `Option` param is `None` too.
    let src = "module Top() { rs: Option<f64>; k: Option<u8> = None; }";
    let ir = SourceElaboration::ir(src, "Top");
    let params: Vec<TypeConstant> = ir.instance_at("Top").expect("the top instance").params().iter().copied().collect();
    // re-pinned by T250 (C148): each is the variant `None` (0) of its `Option` enum
    assert_eq!(params.iter().map(|p| Placed::aggregate(&ir, p)).collect::<Vec<_>>(), [(Some(0), vec![]), (Some(0), vec![])]);
}

#[test]
fn an_option_param_bound_to_a_value_is_some() {
    // PI-03 AC 2 (§3.2.3, §3.2.10): `{ rs: 10.0 }`, a plain value bound to an `Option<f64>` param, is `Some(10.0)`, so is `Some(10.0)` written out, and `{ rs: None }` is `None`.
    let params = "rs: Option<f64>;";
    for binding in ["{ rs: 10.0 }", "{ rs: Some(10.0) }"] {
        let (ir, some) = Placed::params(&Placed::child_with(params, "i(o) +> 1.0;", binding));
        // re-pinned by T250 (C148): the variant `Some` (1) of the `Option<f64>` enum, holding the value
        assert_eq!(Placed::aggregate(&ir, &some[0]), (Some(1), vec![TypeConstant::Real(IrReal::new(10.0))]), "{binding}");
    }
    let (ir, none) = Placed::params(&Placed::child_with(params, "i(o) +> 1.0;", "{ rs: None }"));
    assert_eq!(Placed::aggregate(&ir, &none[0]), (Some(0), vec![]));
}

#[test]
fn option_param_methods_read_the_bound_case() {
    // PI-03 AC 3, the shape: `unwrap_or`, `is_some` and `match` over the param read the one `Option<f64>` enum value through the
    // param pin and test its variant (re-pinned by T250, C148: the param was read as two halves, the presence and the payload).
    // The value of the bound case in each form (`match`, `is_some`, `if let`) is run in `piperine-parity`'s
    // `source_params::every_read_of_an_option_param_gives_the_bound_case`.
    let params = "rs: Option<f64>;";
    let uses = "i(o) +> rs.unwrap_or(1.0) + match rs { Some(x) => x, None => 0.0 } + if rs.is_some() { 1.0 } else { 0.0 };";
    let ir = SourceElaboration::ir(&Placed::child_with(params, uses, "{ rs: Some(2.0) }"), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    let is_option = |ty: &ValueType| matches!(ty, ValueType::Enum(id) if ir.type_data(*id).path == "std::option::Option<f64>");
    assert!(ir.expressions().zip(ir.expression_types()).any(|(e, ty)| matches!(e, Expression::Param(0)) && is_option(ty)), "the param pin is read as the one `Option<f64>` value");
    let tests = ir.expressions().filter(|e| matches!(e, Expression::IsVariant { .. })).count();
    assert!(tests >= 3, "each of `unwrap_or`, `match` and `is_some` tests the variant: {tests}");
}

#[test]
fn an_option_param_bound_over_the_parents_param_reads_some_of_it() {
    // PI-03 AC 2 (§3.2.3), F21: a placement binds an `Option<f64>` param to an expression over the parent's params, plain (`Some` of it
    // by §3.2.3) or written as `Some(expr)`: each instance reads `Some` of the parent's value.
    for binding in ["{ rs: rt }", "{ rs: Some(rt) }", "{ rs: rt * 2.0 }"] {
        let src = format!(
            "module Load(p: Electrical) {{ rs: Option<f64>; }}\nanalog for Load {{ i(p, gnd) +> v(p) / rs.unwrap_or(1.0); }}\n\
             module Mid(p: Electrical) {{ rt: f64 = 3.0; let l = Load(p) {binding}; }}\nmodule Top() {{ signal n: Electrical; let m = Mid(n); }}"
        );
        let ir = SourceElaboration::ir(&src, "Top");
        let params: Vec<TypeConstant> = ir.instance_at("Top.m.l").expect("the child").params().iter().copied().collect();
        let wanted = if binding.contains("2.0") { 6.0 } else { 3.0 };
        // re-pinned by T250 (C148): the variant `Some` (1) of the `Option<f64>` enum
        assert_eq!(Placed::aggregate(&ir, &params[0]), (Some(1), vec![TypeConstant::Real(IrReal::new(wanted))]), "{binding}");
    }
}

/// The designs of the defaults that follow the params they read (§8.1.16), and what their IR says of each param.
struct LiveDefaultDesign {
    /// The design elaborated.
    ir: piperine_ir::Ir,
}

impl LiveDefaultDesign {
    /// Example 1 of the feature's specification: a chain of defaults, a param the placement gives and one it leaves to its default.
    const CHAIN: &'static str = "module R(a: Electrical) {\n    r: f64 = 2.0 where r > 0.0;\n    g: f64 = 1.0 / r where g < 10.0;\n    g2: f64 = 2.0 * g;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g2; }\n\nmodule Top() {\n    k: f64 = 4.0;\n    signal x: Electrical;\n    let fed = R(x) { r: k };\n    let own = R(x) { g: 0.25 };\n    let both = R(x);\n}\nanalog for Top { i(x, gnd) +> -1.0; }\n";

    /// Example 2: a default that is an array length.
    const LENGTH: &'static str = "module Bank(a: Electrical) {\n    k: i32 = 2;\n    n: i32 = 2 * k;\n    signal taps: [Electrical; n];\n}\nanalog for Bank { i(a, gnd) +> v(a, gnd); }\n\nmodule Top() {\n    signal x: Electrical;\n    let b = Bank(x);\n}\nanalog for Top { i(x, gnd) +> -1.0; }\n";

    /// Example 3: a default the parent took when it was elaborated.
    const READ: &'static str = "module R(a: Electrical) {\n    pub r: f64 = 2.0;\n    pub g: f64 = 1.0 / r;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g; }\n\nmodule Top() {\n    signal x: Electrical;\n    let u = R(x);\n}\nanalog for Top { i(x, gnd) +> -1.0 * u.g; }\n";

    /// Example 4: a default of an enum type, one over it, and a `str` beside them.
    const STAGE: &'static str = "enum Mode { Fast, Slow }\nmodule Stage(a: Electrical) {\n    r: f64 = 2.0;\n    label: str = \"stage\";\n    mode: Mode = if r > 1.0 { Mode::Fast } else { Mode::Slow };\n    gain: f64 = match mode { Mode::Fast => 2.0 / r, Mode::Slow => 1.0 / r };\n}\nanalog for Stage { i(a, gnd) +> v(a, gnd) * gain; }\nmodule Top() { signal x: Electrical; let s = Stage(x); }\nanalog for Top { i(x, gnd) +> -1.0; }\n";

    /// Example 5: a module with a result, whose default is lowered in the code of its placer.
    const RESULT: &'static str = "module Scale(x: f64) -> f64 {\n    r: f64 = 2.0;\n    g: f64 = 1.0 / r;\n    x * g\n}\nmodule Top() {\n    k: f64 = 4.0;\n    signal a: Electrical;\n    let y = Scale(v(a, gnd)) { r: k };\n}\nanalog for Top { i(a, gnd) +> y - 1.0; }\n";

    /// `Top` of `src`, which elaborates to an IR that passes `check()`.
    fn new(src: &str) -> LiveDefaultDesign {
        LiveDefaultDesign { ir: SourceElaboration::ir(src, "Top") }
    }

    /// The instance at `path`.
    fn at(&self, path: &str) -> piperine_ir::InstanceHandle<'_> {
        self.ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}"))
    }

    /// The names of the params of the instance at `path` that its body marks structural.
    fn structural(&self, path: &str) -> Vec<&str> {
        self.at(path).body().params().iter().filter(|param| param.is_structural()).map(|param| param.name.as_str()).collect()
    }

    /// The params the body of the instance at `path` holds a default of as an expression.
    fn live(&self, path: &str) -> Vec<&str> {
        let body = self.at(path).body();
        body.live_defaults().iter().map(|default| body.params()[default.param as usize].name.as_str()).collect()
    }

    /// The params that the instance at `path` holds at such a default.
    fn held(&self, path: &str) -> Vec<&str> {
        let instance = self.at(path);
        instance.live_defaults().iter().map(|param| instance.body().params()[*param as usize].name.as_str()).collect()
    }

    /// The values of the params of the instance at `path`, each a real.
    fn reals(&self, path: &str) -> Vec<f64> {
        let real = |constant: &TypeConstant| match constant {
            TypeConstant::Real(real) => real.get(),
            other => panic!("{path}: {other} is no real"),
        };
        self.at(path).params().iter().map(real).collect()
    }

    /// The expression of the live default of the param at `param` of the instance at `path`.
    fn default_of(&self, path: &str, param: u32) -> piperine_ir::ExpressionId {
        self.at(path).body().live_default(param).unwrap_or_else(|| panic!("{path}: no live default of param {param}")).expression
    }

    /// The indices of the params the expression `root` reads, ascending.
    fn reads(&self, root: piperine_ir::ExpressionId) -> Vec<u32> {
        let (mut found, mut pending) = (std::collections::BTreeSet::new(), vec![root]);
        while let Some(at) = pending.pop() {
            if let Expression::Param(index) = self.ir.expression(at) {
                found.insert(*index);
            }
            pending.extend(self.ir.expression(at).operands());
        }
        found.into_iter().collect()
    }
}

#[test]
fn a_default_that_reads_earlier_params_is_folded_per_instance() {
    // §8.1.16: `g: f64 = 1.0 / r` folds at each placement over the `r` it takes there. Re-pinned by live-param-defaults: `r` was
    // structural, a body for each value of it, since a host `set` of it would have left `g` stale. The host now recomputes `g`, so
    // `r` is not structural, the one body holds the default as an expression, and its own value is the one of the default `r`
    let src = "module R(a: Electrical) { r: f64 = 2.0; g: f64 = 1.0 / r; }\nanalog for R { i(a, gnd) +> v(a, gnd) * g; }\n\
               module Top() { signal x: Electrical; let bound = R(x) { r: 4.0 }; let defaulted = R(x); let given = R(x) { g: 3.0 }; }";
    let design = LiveDefaultDesign::new(src);
    let values = |path: &str| design.at(path).params().iter().map(|c| c.to_string()).collect::<Vec<_>>();
    assert_eq!(values("Top.bound"), ["4.0".to_string(), (1.0_f64 / 4.0).to_string()], "`g` reads the bound `r`");
    assert_eq!(values("Top.defaulted"), ["2.0".to_string(), (1.0_f64 / 2.0).to_string()], "`g` reads the default of `r`");
    assert_eq!(values("Top.given"), ["2.0", "3.0"], "a given `g` is the value given");
    let body = design.at("Top.bound").body();
    assert_eq!(body.id(), design.at("Top.defaulted").body().id(), "one body serves every value of `r`");
    assert!(!body.params()[0].is_structural() && !body.params()[1].is_structural(), "neither chooses structure");
    assert_eq!(body.params()[1].default, Some(TypeConstant::Real(IrReal::new(1.0 / 2.0))), "the body's default of `g` is over the default of `r`");
    assert_eq!(design.live("Top.bound"), ["g"]);
    for (path, held) in [("Top.bound", vec!["g"]), ("Top.defaulted", vec!["g"]), ("Top.given", vec![])] {
        assert_eq!(design.held(path), held, "{path}");
    }
    // the top's own params are bound the same way
    let ir = SourceElaboration::ir("module R(a: Electrical) { r: f64 = 2.0; g: f64 = 1.0 / r; }\nanalog for R { i(a, gnd) +> v(a, gnd) * g; }", "R");
    let top = ir.instance_at("R").expect("the top");
    assert_eq!(top.params()[1], TypeConstant::Real(IrReal::new(1.0 / 2.0)));
    assert_eq!(top.live_defaults(), [1], "the top holds its default too");
}

#[test]
fn a_param_read_by_a_live_default_is_not_structural() {
    // LPD-01 AC 1: neither chooses structure, and the default reads `r` alone
    let design = LiveDefaultDesign::new("module Top(a: Electrical) { r: f64 = 2.0; g: f64 = 1.0 / r; }\nanalog for Top { i(a, gnd) +> v(a, gnd) * g; }");
    assert_eq!(design.structural("Top"), Vec::<&str>::new());
    assert_eq!(design.reads(design.default_of("Top", 1)), [0]);
}

#[test]
fn the_first_example_marks_no_param_structural() {
    // LPD-01 AC 2, LPD-07: example 1. `fed` and `both` leave `g` to its default and `own` gives it; `g2` is left everywhere
    let design = LiveDefaultDesign::new(LiveDefaultDesign::CHAIN);
    for path in ["Top", "Top.fed", "Top.own", "Top.both"] {
        assert_eq!(design.structural(path), Vec::<&str>::new(), "{path}");
    }
    assert_eq!(design.live("Top.both"), ["g", "g2"], "in the order of the params");
    assert_eq!((design.held("Top.fed"), design.held("Top.own"), design.held("Top.both")), (vec!["g", "g2"], vec!["g2"], vec!["g", "g2"]));
    assert_eq!(design.held("Top"), Vec::<&str>::new(), "`k` is a constant default, which reads nothing");
    assert_eq!((design.reals("Top.fed"), design.reals("Top.own"), design.reals("Top.both")), (vec![4.0, 0.25, 0.5], vec![2.0, 0.25, 0.5], vec![2.0, 0.5, 1.0]));
    assert_eq!((design.reads(design.default_of("Top.both", 1)), design.reads(design.default_of("Top.both", 2))), (vec![0], vec![1]), "each default reads what it writes");
}

#[test]
fn a_default_of_an_elaboration_value_param_fixes_what_it_reads() {
    // LPD-02 AC 4: a `str` is fixed at elaboration (§8.1.19), so its default folds there and the param it reads is a key
    let design = LiveDefaultDesign::new("module Top() { fast: bool = true; label: str = if fast { \"fast\" } else { \"slow\" }; }");
    assert_eq!(design.structural("Top"), ["fast", "label"]);
    assert_eq!((design.live("Top"), design.held("Top")), (vec![], vec![]));
}

#[test]
fn a_default_over_a_key_and_a_live_param_folds_the_key_only() {
    // LPD-02 AC 5: `n` is an array length, a key; `g` reads it and `r`, which stays live. The body of `n = 4` folds `g` over its `n`
    let design = LiveDefaultDesign::new("module Bank(a: Electrical) { n: usize = 2; r: f64 = 3.0; g: f64 = r * (n as f64); signal taps: [Electrical; n]; }\nanalog for Bank { i(a, gnd) +> v(a, gnd) * g; }\nmodule Top() { signal x: Electrical; let b = Bank(x) { n: 4 }; }");
    assert_eq!(design.structural("Top.b"), ["n"]);
    assert_eq!((design.live("Top.b"), design.held("Top.b")), (vec!["g"], vec!["g"]));
    assert!(design.reads(design.default_of("Top.b", 2)).contains(&1), "the default reads `r`");
    assert_eq!(design.at("Top.b").body().params()[2].default, Some(TypeConstant::Real(IrReal::new(12.0))));
}

#[test]
fn a_default_that_reaches_a_length_is_folded_at_the_placement() {
    // LPD-02 AC 3, example 2, and `key_value` (`children.rs`): the default of a key reads keys alone, so it folds over the keys of
    // the placement, and no default is live
    let design = LiveDefaultDesign::new(LiveDefaultDesign::LENGTH);
    assert_eq!(design.structural("Top.b"), ["k", "n"]);
    assert_eq!((design.live("Top.b"), design.held("Top.b")), (vec![], vec![]));
    let given = LiveDefaultDesign::new(&LiveDefaultDesign::LENGTH.replace("Bank(x)", "Bank(x) { k: 3 }"));
    assert_eq!(given.at("Top.b").params(), [TypeConstant::Integer(3), TypeConstant::Integer(6)]);
}

#[test]
fn a_frozen_default_freezes_the_params_it_reads() {
    // LPD-11 AC 4, example 3: `Top` took `u.g` when it was elaborated, and a write of `u.r` recomputes it in the child alone
    let frozen = |src: &str| {
        let design = LiveDefaultDesign::new(src);
        let mut listed: Vec<String> = design.at("Top").body().frozen_params().iter().map(|frozen| format!("{}.{}", frozen.instance, frozen.param)).collect();
        listed.sort();
        listed
    };
    assert_eq!(frozen(LiveDefaultDesign::READ), ["u.g", "u.r"]);
    // a `g` the placement gives was computed from no param of the child
    assert_eq!(frozen(&LiveDefaultDesign::READ.replace("R(x)", "R(x) { g: 0.25 }")), ["u.g"]);
}

#[test]
fn a_default_of_an_enum_and_one_that_matches_it_are_expressions() {
    // example 4: an `if` and a `match` over a param are expressions of the params, with no local; the `str` alone is structural
    let design = LiveDefaultDesign::new(LiveDefaultDesign::STAGE);
    assert_eq!(design.structural("Top.s"), ["label"]);
    assert_eq!((design.live("Top.s"), design.held("Top.s")), (vec!["mode", "gain"], vec!["mode", "gain"]));
    assert_eq!((design.reads(design.default_of("Top.s", 2)), design.reads(design.default_of("Top.s", 3))), (vec![0], vec![0, 2]));
    for param in [2, 3] {
        assert!(matches!(design.ir.expression(design.default_of("Top.s", param)), Expression::If { .. }), "param {param}");
    }
    assert_eq!(design.at("Top.s").params()[3], TypeConstant::Real(IrReal::new(1.0)), "`Fast`: 2 / 2");
}

#[test]
fn a_default_that_binds_a_local_is_computed_by_a_function() {
    // a default stands in no code of the body, so one with a `let` or a `match` over a computed value is a call of a function of the
    // params it reads, as a value a placement gives is
    let design = LiveDefaultDesign::new("module R(a: Electrical) { r: f64 = 2.0; g: f64 = { let s = r * r; s + 1.0 }; h: f64 = match r * 2.0 > 3.0 { true => r, false => 1.0 }; }\nanalog for R { i(a, gnd) +> v(a, gnd) * g * h; }\nmodule Top() { signal x: Electrical; let u = R(x); }");
    assert_eq!((design.live("Top.u"), design.reals("Top.u")), (vec!["g", "h"], vec![2.0, 5.0, 2.0]));
    for param in [1, 2] {
        let default = design.default_of("Top.u", param);
        assert!(matches!(design.ir.expression(default), Expression::Call { .. }), "param {param}");
        assert_eq!(design.reads(default), [0], "param {param}");
    }
}

#[test]
fn a_default_of_a_module_with_a_result_is_read_in_its_placer() {
    // example 5 and `fold_placement_params` (`reach/placement_params.rs`): `Scale` is code of `Top`, which reads its `k` in place, so
    // no body lists the default of `g` and `k` stays live
    let design = LiveDefaultDesign::new(LiveDefaultDesign::RESULT);
    assert_eq!(design.structural("Top"), Vec::<&str>::new());
    assert_eq!((design.live("Top"), design.held("Top")), (vec![], vec![]));
}

#[test]
fn a_deferred_where_is_judged_over_the_defaults() {
    // `default_bindings` (`deferred_where.rs`): the `where` of a placed param that reads a live default of the placer is judged at
    // elaboration over the defaults of every param, `k = 1 / 2` here
    let source = |least: &str| format!("module Scale(x: f64) -> f64 {{ r: f64 = 2.0 where r > {least}; x * r }}\nmodule Top() {{ base: f64 = 2.0; k: f64 = 1.0 / base; signal a: Electrical; let y = Scale(v(a, gnd)) {{ r: k }}; }}\nanalog for Top {{ i(a, gnd) +> y - 1.0; }}");
    let design = LiveDefaultDesign::new(&source("0.4"));
    assert_eq!((design.structural("Top"), design.held("Top")), (vec![], vec!["k"]));
    let refused = SourceElaboration::run(&source("0.6"), "Top").expect_err("0.5 is not more than 0.6");
    assert_eq!(SourceElaboration::codes(&refused), ["E0317"]);
}

#[test]
fn a_node_choice_reads_a_default_over_keys() {
    // `placement_bindings` (`structural.rs`): which node the probe reads is chosen at elaboration by `sel`, whose default is folded
    // over the `base` of the placement
    let source = |block: &str| format!("module Pick(a: Electrical, b: Electrical) -> f64 {{ base: f64 = 2.0; sel: bool = base > 1.0; v(if sel {{ a }} else {{ b }}, gnd) }}\nmodule Top() {{ signal p: Electrical; signal q: Electrical; let y = Pick(p, q){block}; }}\nanalog for Top {{ i(p, gnd) +> y; }}");
    for (block, chosen) in [("", 0), (" { base: 0.5 }", 1)] {
        let design = LiveDefaultDesign::new(&source(block));
        let probed: Vec<piperine_ir::Terminal> = design.ir.expressions().filter_map(|expression| if let Expression::Probe { plus, .. } = expression { Some(*plus) } else { None }).collect();
        assert!(!probed.is_empty() && probed.iter().all(|plus| *plus == piperine_ir::Terminal::Node(chosen)), "{block}: {probed:?}");
    }
}

#[test]
fn a_template_gives_its_module_the_defaults_over_its_block() {
    // `template_bindings` (`evaluator/templates.rs`): a method of a template reads the default `vth0` folded over the `base` of the
    // block. That read takes a constant of the template and fixes nothing of the module (§8.1.2), so in `m` the default stays live over
    // `base` (re-pinned: live-param-defaults)
    let design = LiveDefaultDesign::new("module Bsim(d: Electrical) { base: f64 = 0.2; vth0: f64 = 2.0 * base; }\nimpl Bsim { fn vth(self) -> f64 { self.vth0 } }\nconst N1: Bsim = Bsim { base: 0.3 };\nmodule Top() { signal x: Electrical; vt: f64 = N1.vth(); let m = N1(x); }");
    assert_eq!(design.reals("Top"), [0.6]);
    assert_eq!((design.reals("Top.m"), design.structural("Top.m"), design.held("Top.m")), (vec![0.3, 0.6], vec![], vec!["vth0"]));
    assert_eq!(design.held("Top"), Vec::<&str>::new(), "`vt` reads a template, whose values are constants");
}

#[test]
fn a_param_an_alias_or_a_template_gives_is_not_held_by_its_default() {
    // LPD-07: the block of an alias and that of a template bind a param as the placement's own does
    let design = LiveDefaultDesign::new("module R(a: Electrical) { r: f64 = 2.0; g: f64 = 1.0 / r; }\nanalog for R { i(a, gnd) +> v(a, gnd) * g; }\nalias Fixed = R { g: 0.5 };\nmodule Top() { signal x: Electrical; let t = R { g: 0.25 }; let by_alias = Fixed(x); let by_template = t(x); let plain = R(x); }");
    assert_eq!((design.held("Top.by_alias"), design.held("Top.by_template"), design.held("Top.plain")), (vec![], vec![], vec!["g"]));
    assert_eq!((design.reals("Top.by_alias"), design.reals("Top.by_template")), (vec![2.0, 0.5], vec![2.0, 0.25]));
}

#[test]
fn a_length_given_to_a_port_reads_a_default_over_keys() {
    // `bind_given_param` (`evaluator/given_lengths.rs`): the length of the port is the default of `n` over the `m` of the placement
    let design = LiveDefaultDesign::new("module Bus(a: [Electrical; n]) { m: usize = 1; n: usize = m + 1; g: f64 = 2.0; }\nanalog for Bus { i(a[0], gnd) +> v(a[0], gnd) * g; }\nmodule Top() { signal two: [Electrical; 2]; signal three: [Electrical; 3]; let a = Bus(two); let b = Bus(three) { m: 2 }; }");
    for (path, length) in [("Top.a", 2), ("Top.b", 3)] {
        assert_eq!((design.structural(path), design.live(path)), (vec!["m", "n"], vec![]), "{path}");
        assert_eq!(design.at(path).params()[1], TypeConstant::Integer(length), "{path}");
    }
}

#[test]
fn a_generic_instance_lowers_its_own_live_default() {
    // LPD-03, edge: each instance of a generic module is a body, whose default is lowered under its own `N`; a const generic is no param,
    // so the default reads `r` alone
    let design = LiveDefaultDesign::new("module G<const N: usize>(a: Electrical) { r: f64 = 2.0; g: f64 = r * (N as f64); }\nanalog<N> for G<N> { i(a, gnd) +> v(a, gnd) * g; }\nmodule Top() { signal x: Electrical; let two = G::<2>(x); let three = G::<3>(x); }");
    for (path, g) in [("Top.two", 4.0), ("Top.three", 6.0)] {
        assert_eq!((design.structural(path), design.held(path)), (vec![], vec!["g"]), "{path}");
        assert_eq!(design.reals(path), [2.0, g], "{path}");
        assert_eq!(design.reads(design.default_of(path, 1)), [0], "{path}");
    }
    assert_ne!(design.default_of("Top.two", 1), design.default_of("Top.three", 1), "each body has its own expression");
}

#[test]
fn a_default_that_reads_itself_or_a_later_param_is_e0321() {
    // §8.1.16: a default reads only the params declared before it
    for (params, read) in [("g: f64 = 1.0 / r; r: f64 = 2.0;", "r"), ("g: f64 = g * 2.0;", "g")] {
        let src = format!("module R(a: Electrical) {{ {params} }}\nanalog for R {{ i(a, gnd) +> v(a, gnd) * g; }}\nmodule Top() {{ signal x: Electrical; let one = R(x); }}");
        let err = SourceElaboration::run(&src, "Top").expect_err("the default reads a param not declared before it");
        assert_eq!(SourceElaboration::codes(&err), ["E0321"], "{params}");
        assert!(err[0].diagnostic.message.contains(&format!("it reads `{read}`, which is not declared before this param")), "{params}: {}", err[0].diagnostic.message);
    }
}

/// The params whose type has a width or a length over another param of the module.
struct WidthOverParam;

impl WidthOverParam {
    /// The type and the default of the param `w` of `Top`, declared as `declared` after `n: usize = 3`.
    fn declared(declared: &str) -> (ValueType, Option<TypeConstant>) {
        let ir = SourceElaboration::ir(&format!("module Top() {{ n: usize = 3; w: {declared}; }}"), "Top");
        let body = ir.bodies().find(|body| body.name().starts_with("Top")).expect("the body of Top");
        assert!(body.params().iter().any(|param| param.name == "n" && param.is_structural()), "a width is row 2 †: {declared}");
        let held = body.params().iter().find(|param| param.name == "w").expect("the param w");
        (held.value_type.clone(), held.default)
    }

    /// The codes `source` is refused with.
    fn refused(source: &str) -> Vec<String> {
        SourceElaboration::codes(&SourceElaboration::run(source, "Top").expect_err("the width is refused"))
    }
}

#[test]
fn a_param_has_a_width_over_an_earlier_param() {
    // §8.1.2, §8.1.15, Appendix B.2.1 row 2 †: a literal takes the width its instance gives, wherever the type stands. Alone the type
    // was `E0180`, in a tuple, an array and an `Option` the literal was an internal error, and a float had no type at all
    let unsigned = |width: u32| ValueType::UnsignedInteger(width);
    assert_eq!(WidthOverParam::declared("UInt<{ n }> = 5"), (unsigned(3), Some(TypeConstant::Integer(5))));
    assert_eq!(WidthOverParam::declared("Int<{ n + 1 }> = -8"), (ValueType::Integer(4), Some(TypeConstant::Integer(-8))));
    assert_eq!(WidthOverParam::declared("UInt<{ n }> = 13u8 as UInt<{ n }>"), (unsigned(3), Some(TypeConstant::Integer(5))));
    assert_eq!(WidthOverParam::declared("(UInt<{ n }>, f64) = (5, 1.0)").0, ValueType::Tuple(vec![unsigned(3), ValueType::F64]));
    assert_eq!(WidthOverParam::declared("[UInt<{ n }>; 2] = [5; 2]").0, ValueType::Array(Box::new(unsigned(3)), 2));
    assert_eq!(WidthOverParam::declared("[UInt<{ n }>; 2] = [5, 6]").0, ValueType::Array(Box::new(unsigned(3)), 2));
    // an `f64` of a width that is a param is `f64` itself, and a literal of another format has the bits of that format
    assert_eq!(WidthOverParam::declared("Float<{ n * 16 + 16 }> = 1.5"), (ValueType::F64, Some(ExpectedConstants::real(1.5))));
    assert_eq!(WidthOverParam::declared("Float<{ n * 8 - 8 }> = 1.5").1, Some(TypeConstant::FloatBits(0x3e00)));
    assert!(matches!(WidthOverParam::declared("(Float<{ n * 16 + 16 }>, f64) = (1.0, 2.0)").0, ValueType::Tuple(parts) if parts == [ValueType::F64, ValueType::F64]));
    // a generic type of the IR is entered for the instance, one of an array over the param too
    for option in ["Option<UInt<{ n }>> = Some(5)", "Option<[f64; n]> = Some([0.0; n])"] {
        assert!(matches!(WidthOverParam::declared(option), (ValueType::Enum(_), Some(TypeConstant::Aggregate(_)))), "{option}");
    }
    // a value given to a param is lifted into the `Option` (§3.2.3), and a default as well, whatever the width
    let lifted = |held: &str, given: &str| format!("module Kid(a: Electrical) {{ n: usize = 3; w: Option<{held}> = None; }}\nmodule Top() {{ signal a: Electrical; let kid = Kid {{ {given} }}(a); }}");
    for (held, given) in [("UInt<{ n }>", ""), ("UInt<{ n }>", "w: 5"), ("UInt<{ n }>", "n: 4, w: Some(9)"), ("(UInt<{ n }>, f64)", "w: (5, 1.0)"), ("[f64; n]", "w: [0.0; 3]")] {
        SourceElaboration::ir(&lifted(held, given), "Top");
    }
    assert_eq!(WidthOverParam::refused(&lifted("UInt<{ n }>", "w: 9")), ["E0909"], "a lifted literal is judged in the width of its instance");
    for option in ["Option<u3>", "Option<UInt<{ n }>>"] {
        let default = |written: &str| SourceElaboration::ir(&format!("module Top() {{ n: usize = 3; w: {option} = {written}; }}"), "Top");
        for written in ["5", "Some(5)"] {
            let text = default(written).to_string();
            assert!(text.contains("= \"Option<u3>\"::Some(5)\nbody"), "{option} = {written}: {text}");
        }
        assert_eq!(WidthOverParam::refused(&format!("module Top() {{ n: usize = 3; w: {option} = 9; }}")), ["E0909"], "{option}");
        assert_eq!(WidthOverParam::refused(&format!("module Top() {{ n: usize = 3; w: {option} = true; }}")), ["E0180"], "{option}");
    }
}

#[test]
fn a_width_and_a_length_fold_over_a_param_of_any_type() {
    // Appendix B.2.1 rows 1 and 2, §8.1.2: a width folds where a length does, over a float, a `bool`, a negative integer, a tuple and an
    // integer wider than 64 bits. The body handed a width its `usize` params alone, so `p as usize` was `E0104` as a width
    for (param, number, bits) in [("f64 = 5.0", "p as usize", 5), ("bool = true", "if p { 5 } else { 2 }", 5), ("i32 = -5", "(-p) as usize", 5), ("(usize, usize) = (2, 3)", "p.0 + p.1", 5), ("u100 = 5", "p as usize", 5)] {
        let held = |written: &str| {
            let ir = SourceElaboration::ir(&format!("module Top() {{ p: {param}; w: {written}; }}"), "Top");
            let body = ir.bodies().find(|body| body.name().starts_with("Top")).expect("the body of Top");
            let held = body.params().iter().find(|param| param.name == "w").expect("the param w");
            (held.value_type.clone(), held.default)
        };
        assert_eq!(held(&format!("UInt<{{ {number} }}> = 31")), (ValueType::UnsignedInteger(bits), Some(TypeConstant::Integer(31))), "{param}: {number}");
        assert_eq!(held(&format!("[u8; {{ {number} }}] = [7; 5]")).0, ValueType::Array(Box::new(ValueType::UnsignedInteger(8)), u64::from(bits)), "{param}: {number}");
        // 32 needs a sixth bit
        assert_eq!(WidthOverParam::refused(&format!("module Top() {{ p: {param}; w: UInt<{{ {number} }}> = 32; }}")), ["E0909"], "{param}: {number}");
    }
    let float = SourceElaboration::ir("module Top() { p: f64 = 1.0; w: Float<{ p as usize * 16 }> = 1.5; }", "Top");
    let body = float.bodies().find(|body| body.name().starts_with("Top")).expect("the body of Top");
    let held = body.params().iter().find(|param| param.name == "w").expect("the param w");
    assert_eq!((held.value_type.clone(), held.default), (ValueType::F16, Some(TypeConstant::FloatBits(0x3e00))), "1.5 as an `f16`");
    // each placement gives its own, and one that is no width is still refused
    let kid = |given: &str| format!("module Kid(a: Electrical) {{ p: f64 = 1.0; w: UInt<{{ p as usize }}> = 1; }}\nmodule Top() {{ signal a: Electrical; let kid = Kid {{ {given} }}(a); }}");
    SourceElaboration::ir(&kid("p: 3.0, w: 7"), "Top");
    assert_eq!(WidthOverParam::refused(&kid("p: 2.0, w: 7")), ["E0909"], "7 needs a third bit");
}

#[test]
fn each_placement_gives_a_param_its_own_width() {
    let items = "module Kid(a: Electrical) { n: usize = 3; w: UInt<{ n }> = 1; pair: (UInt<{ n }>, f64) = (1, 2.0); }";
    let ir = SourceElaboration::ir(&format!("{items}\nmodule Top() {{ signal a: Electrical; m: usize = 6; let one = Kid {{ n: 2 }}(a); let two = Kid {{ n: m, w: 40, pair: (41, 1.0) }}(a); }}"), "Top");
    let mut widths: Vec<ValueType> = ir.bodies().filter(|body| body.name().starts_with("Kid")).flat_map(|body| body.params().iter().filter(|param| param.name == "w").map(|param| param.value_type.clone())).collect();
    widths.sort_by_key(|width| format!("{width:?}"));
    assert_eq!(widths, [ValueType::UnsignedInteger(2), ValueType::UnsignedInteger(6)]);
    // a value is judged in the width of its instance: the default of one, the value a placement gives another
    for source in [
        "module Top() { n: usize = 3; w: UInt<{ n }> = 8; }".to_string(),
        "module Top() { n: usize = 3; w: (UInt<{ n }>, f64) = (8, 1.0); }".to_string(),
        format!("{items}\nmodule Top() {{ signal a: Electrical; let one = Kid {{ n: 2, w: 4 }}(a); }}"),
    ] {
        assert_eq!(WidthOverParam::refused(&source), ["E0909"], "{source}");
    }
}

#[test]
fn a_value_of_a_written_width_meets_the_width_of_its_placement() {
    // §8.1.2: the width of a param is over the params its placement gives, so a value with a width of its own is compared there, as a
    // length is: one that is equal is accepted however it is written, and one that differs is `E0180` at the value
    let kid = "module Kid(a: Electrical) { n: usize = 3; w: UInt<{ n }> = 1; k: usize = 4; f: Float<{ k * 16 }> = 1.0; pair: (UInt<{ n }>, f64) = (1, 2.0); }";
    let placed = |params: &str, block: &str| format!("{kid}\nmodule Top() {{ signal a: Electrical; {params} let kid = Kid {{ {block} }}(a); }}");
    for (params, block) in [
        ("m: usize = 6; b: UInt<{ m }> = 40;", "n: m, w: b"),
        ("b: u3 = 5;", "w: b"),
        ("b: u3 = 5;", "w: b + 1"),
        ("b: u3 = 5;", "pair: (b, 1.0)"),
        ("b: f64 = 5.0;", "f: b"),
        ("b: f32 = 5.0;", "k: 2, f: b"),
    ] {
        SourceElaboration::ir(&placed(params, block), "Top");
    }
    for (params, block, wanted, found) in [
        ("m: usize = 6; b: UInt<{ m }> = 40;", "n: 5, w: b", 5, 6),
        ("b: u4 = 5;", "w: b", 3, 4),
        ("b: u4 = 5;", "pair: (b, 1.0)", 3, 4),
        ("b: f32 = 5.0;", "f: b", 64, 32),
    ] {
        let refused = SourceElaboration::run(&placed(params, block), "Top").expect_err("the widths differ");
        assert_eq!(SourceElaboration::codes(&refused), ["E0180"], "{block}: {refused:?}");
        assert_eq!(refused[0].diagnostic.message, format!("mismatched types in `Kid`: a number of {wanted} bits is expected, found one of {found}"), "{block}");
    }
    // inside one module and inside an instance of a function the two meet the same way
    assert_eq!(WidthOverParam::refused("module Top() { n: usize = 3; b: u4 = 5; w: UInt<{ n }> = b; }"), ["E0180"]);
    SourceElaboration::ir("module Top() { n: usize = 3; b: u3 = 5; w: UInt<{ n }> = b; }", "Top");
    let wider = |width: usize| format!("fn wider<const N: usize>(x: UInt<{{ N + 1 }}>) -> u8 {{ x }}\nmodule Top() {{ signal o: Electrical; }}\nanalog for Top {{ v(o) +> wider::<{width}>(1) as f64; }}");
    SourceElaboration::ir(&wider(7), "Top");
    assert_eq!(WidthOverParam::refused(&wider(4)), ["E0180"]);
    // a width over a call is evaluated there, in an instance and in a module alike: 2 * 3 is no 8 and no 4
    let twice = |width: usize| format!("fn two() -> usize {{ 2 }}\nfn twice<const N: usize>(x: UInt<{{ two() * N }}>) -> u8 {{ x }}\nmodule Top() {{ signal o: Electrical; }}\nanalog for Top {{ v(o) +> twice::<{width}>(1) as f64; }}");
    SourceElaboration::ir(&twice(4), "Top");
    assert_eq!(WidthOverParam::refused(&twice(3)), ["E0180"]);
    let in_a_module = |bits: usize| format!("fn two() -> usize {{ 2 }}\nmodule Top() {{ n: usize = 3; b: u{bits} = 5; w: UInt<{{ two() * n }}> = b; }}");
    SourceElaboration::ir(&in_a_module(6), "Top");
    assert_eq!(WidthOverParam::refused(&in_a_module(4)), ["E0180"]);
    // a width with no value is the one fault: it is compared with nothing
    let divided = "fn divided<const N: usize>(x: UInt<{ 10 / N }>) -> u8 { x }\nmodule Top() { signal o: Electrical; }\nanalog for Top { v(o) +> divided::<0>(1) as f64; }";
    assert_eq!(WidthOverParam::refused(divided), ["E0104"]);
}

#[test]
fn an_instance_only_a_constant_calls_is_held_to_what_its_definition_deferred() {
    // §1.2.3, §3 rule 8: a call in the value of a param or of a `const` is evaluated and never lowered, and the lengths, the widths and
    // the `where` of the instance hold there as they do in a body
    let functions = "fn long<const N: usize>(x: [f64; N + 1]) -> [f64; 5] { x }\n\
                     fn wide<const N: usize>(x: UInt<{ N + 1 }>) -> u8 { x }\n\
                     fn above<const N: usize>(x: f64) -> f64 where N > 4 { x }\n";
    let in_a_param = |call: &str| format!("{functions}module Top() {{ a: f64 = {call}; }}");
    let in_a_const = |call: &str| format!("{functions}const A: f64 = {call};\nmodule Top() {{ a: f64 = A; }}");
    for call in ["long::<4>([1.0; 5])[0]", "wide::<7>(1) as f64", "above::<5>(1.0)"] {
        SourceElaboration::ir(&in_a_param(call), "Top");
        SourceElaboration::ir(&in_a_const(call), "Top");
    }
    for (call, code) in [("long::<3>([1.0; 4])[0]", "E0180"), ("wide::<4>(1) as f64", "E0180"), ("above::<3>(1.0)", "E0127")] {
        assert_eq!(WidthOverParam::refused(&in_a_param(call)), [code], "{call}");
        assert_eq!(WidthOverParam::refused(&in_a_const(call)), [code], "{call}");
    }
}

#[test]
fn a_param_that_gives_no_width_is_refused() {
    // row 2: `E0103` for a number that is no width of the family, and §8.1.16: a default whose type reads a later param has no value
    for declared in ["n: usize = 0; w: UInt<{ n }> = 0;", "n: usize = 48; w: Float<{ n }> = 1.0;", "n: usize = 48; w: (Float<{ n }>, f64) = (1.0, 1.0);"] {
        assert_eq!(WidthOverParam::refused(&format!("module Top() {{ {declared} }}")), ["E0103"], "{declared}");
    }
    assert_eq!(WidthOverParam::refused("module Top() { w: UInt<{ n }> = 1; n: usize = 3; }"), ["E0321"]);
}

/// `Mid` hands its param `scale` down to the `Cell` it places, whose `k` `Mid` or `Top` reads.
struct PassedOn;

impl PassedOn {
    /// The design with `items` in the body of `Mid`, `mid` in its `analog` block and `top` in the one of `Top`.
    fn elaborated(items: &str, mid: &str, top: &str) -> piperine_ir::Ir {
        SourceElaboration::ir(
            &format!(
                "pub module Cell(a: Electrical) {{ pub k: f64 = 1.0; pub n: usize = 1; pub let twice = 2.0 * k; }}\n\
                 pub module Mid(a: Electrical, b: Electrical) {{ scale: f64 = 0.5; count: usize = 2; {items} }}\nanalog for Mid {{ {mid} }}\n\
                 module Top() {{ signal a: Electrical; signal b: Electrical; let mid = Mid(a, b) {{ scale: 0.25 }}; }}\nanalog for Top {{ {top} }}\n"
            ),
            "Top",
        )
    }

    /// Whether the param `param` of the instance at `path` is structural.
    fn is_structural(ir: &piperine_ir::Ir, path: &str, param: &str) -> bool {
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("no `{path}`: {ir}"));
        instance.body().params().iter().find(|found| found.name == param).unwrap_or_else(|| panic!("no param `{param}` in `{path}`: {ir}")).is_structural()
    }
}

#[test]
fn a_param_passed_on_to_a_child_that_is_read_is_structural_only_where_a_constant_is_needed() {
    // §8.1.2: a read of `passed.k` in a flow, a condition of a value or a `let` over it needs no constant, so neither `k` nor the
    // `scale` its placement gives is structural; the reader has the value over its own `scale` in place
    for (items, read, lowered) in [
        ("pub let passed = Cell(a) { k: scale * 2.0 };", "passed.k", "direct (scale * 2.0)"),
        ("pub let passed = Cell(a) { k: scale * 2.0 };", "passed.twice", "direct (2.0 * (scale * 2.0))"),
        ("for j in 0..2 { pub let passed = Cell(a) { k: scale + (j as f64) }; }", "passed[1].k", "direct (scale + (1i32 as f64))"),
        ("for j in 0..2 { pub let passed = Cell(a) { k: scale + (j as f64) }; }", "if passed[1].k > 1.0 { v(a) } else { 0.0 }", "direct if ((scale + (1i32 as f64)) > 1.0) { probe(a, gnd) } else { 0.0 }"),
    ] {
        let ir = PassedOn::elaborated(items, &format!("i(a, gnd) +> {read};"), "");
        let printed = ir.print_structural();
        assert!(printed.lines().any(|line| line.trim().ends_with(lowered)), "`{read}` lowers `{lowered}`: {printed}");
        assert!(!PassedOn::is_structural(&ir, "Top.mid", "scale"), "{read}: {printed}");
    }
    // read one level above, where the placement fixes the value: the constant is listed for the host, with the param it is made from
    let ir = PassedOn::elaborated("pub let passed = Cell(a) { k: scale };", "", "i(a, gnd) +> mid.passed.k;");
    let frozen: Vec<String> = ir.instance_at("Top").expect("the top").body().frozen_params().iter().map(|found| format!("{}.{}", found.instance, found.param)).collect();
    assert_eq!(frozen, ["mid.passed.k", "mid.scale"], "{ir}");
    assert!(!PassedOn::is_structural(&ir, "Top.mid", "scale") && !PassedOn::is_structural(&ir, "Top.mid.passed", "k"), "{ir}");
    // a position that needs a constant makes both structural, and so does the kind of a branch that they alone select (§11 rule 3)
    for (items, mid, [given, read]) in [
        ("pub let passed = Cell(a) { n: count }; signal held: [Electrical; passed.n];", "", ["count", "n"]),
        ("pub let passed = Cell(a) { k: scale };", "if passed.k > 1.0 { v(a, b) +> 0.0; } else { i(a, b) +> 1.0; }", ["scale", "k"]),
        ("pub let passed = Cell(a) { k: scale };", "if passed.twice > 1.0 { v(a, b) +> 0.0; } else { i(a, b) +> 1.0; }", ["scale", "k"]),
    ] {
        let ir = PassedOn::elaborated(items, mid, "");
        assert!(PassedOn::is_structural(&ir, "Top.mid", given) && PassedOn::is_structural(&ir, "Top.mid.passed", read), "{items} {mid}: {ir}");
    }
}
