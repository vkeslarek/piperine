//! Scope: the derive functions of a design's generated source (X9):
//! one function per derived param, the export beside `piperine_abi_1`, and a design that derives
//! nothing printing none of it. The design is `Top { t } { m: Mid { rr: t * 3.0 } }` with
//! `Mid { rr } { l: Leaf { r: rr * 2.0 } }`: a chain, so the grandchild derives from a param that
//! is itself derived. A default over an earlier param (§8.1.16) is `Top { a: R, b: R }` with
//! `R { r, g = r * 2.0 }`: one function over the params of `R`, shared by the two instances.
#![cfg(unix)]

use std::sync::Arc;

use piperine_ir::{BinaryOp, BodyId, BodySpec, Child, ChildValue, TypeConstant, Expression, InstanceSpec, Ir, IrBuilder, IrOrigin, BodyParam, IrReal, LiveDefault, ValueType};
use piperine_transpile::Transpiler;
use piperine_parity::compile_cache::CompileCache;

/// The chain of instances whose placements derive their params.
pub struct ChainDesign;

impl ChainDesign {
    fn origin() -> IrOrigin {
        IrOrigin { file: "derive.msl".into(), line: 1, column: 1 }
    }

    fn param(name: &str) -> BodyParam {
        BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1.0))), check: None, check_label: None, structural: false, origin: ChainDesign::origin() }
    }

    fn body(b: &mut IrBuilder, name: &str, params: Vec<BodyParam>, children: Vec<Child>) -> BodyId {
        b.body(BodySpec { name: name.into(), origin: ChainDesign::origin(), params, nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children })
    }

    fn placed(name: &str, body: BodyId) -> Child {
        Child { name: name.into(), body, nodes: vec![], params: vec![], origin: ChainDesign::origin() }
    }

    fn instance(b: &mut IrBuilder, path: &str, name: &str, body: BodyId, parent: Option<piperine_ir::InstanceId>, params: Vec<f64>) -> piperine_ir::InstanceId {
        let params = params.into_iter().map(|v| TypeConstant::Real(IrReal::new(v))).collect();
        b.instance(InstanceSpec { path: path.into(), name: name.into(), body, parent, nodes: vec![], params, origin: ChainDesign::origin() })
    }

    /// `scale * param(0)` as a child value of `owner`'s placement `child`, for its param `index`.
    fn scaled(b: &mut IrBuilder, owner: BodyId, child: u32, index: u32, scale: f64) {
        let k = b.expression(Expression::Real(IrReal::new(scale)), ValueType::F64, ChainDesign::origin());
        let p = b.expression(Expression::Param(0), ValueType::F64, ChainDesign::origin());
        let product = b.expression(Expression::Binary { operator: BinaryOp::Mul, left: p, right: k }, ValueType::F64, ChainDesign::origin());
        b.child_param(owner, child, index, ChildValue::Expression(product)).expect("a body this builder handed out");
    }

    /// The chain design, or the same bodies with no derived placement.
    pub fn chain(derived: bool) -> Ir {
        let mut b = IrBuilder::new();
        let leaf = ChainDesign::body(&mut b, "Leaf", vec![ChainDesign::param("r")], vec![]);
        let mid = ChainDesign::body(&mut b, "Mid", vec![ChainDesign::param("rr")], vec![ChainDesign::placed("l", leaf)]);
        let top = ChainDesign::body(&mut b, "Top", vec![ChainDesign::param("t")], vec![ChainDesign::placed("m", mid)]);
        if derived {
            ChainDesign::scaled(&mut b, mid, 0, 0, 2.0);
            ChainDesign::scaled(&mut b, top, 0, 0, 3.0);
        }
        let t = ChainDesign::instance(&mut b, "Top", "Top", top, None, vec![1.0]);
        let m = ChainDesign::instance(&mut b, "Top.m", "m", mid, Some(t), vec![3.0]);
        ChainDesign::instance(&mut b, "Top.m.l", "l", leaf, Some(m), vec![6.0]);
        let ir = b.finish(t);
        assert_eq!(ir.check(), vec![], "the fixture passes check()");
        ir
    }
}

/// Two instances of one body whose second param holds a default over its first.
pub struct DefaultDesign;

impl DefaultDesign {
    /// `R { r: 2.0, g: r * 2.0 }` placed twice by `Top`, both instances holding the default: `g` is 4.
    pub fn twice() -> Ir {
        let mut b = IrBuilder::new();
        let leaf = ChainDesign::body(&mut b, "R", vec![ChainDesign::param("r"), ChainDesign::param("g")], vec![]);
        let top = ChainDesign::body(&mut b, "Top", vec![], vec![ChainDesign::placed("a", leaf), ChainDesign::placed("b", leaf)]);
        let r = b.expression(Expression::Param(0), ValueType::F64, ChainDesign::origin());
        let two = b.expression(Expression::Real(IrReal::new(2.0)), ValueType::F64, ChainDesign::origin());
        let doubled = b.expression(Expression::Binary { operator: BinaryOp::Mul, left: r, right: two }, ValueType::F64, ChainDesign::origin());
        b.live_default(leaf, LiveDefault { param: 1, expression: doubled }).expect("a body this builder handed out");
        let t = ChainDesign::instance(&mut b, "Top", "Top", top, None, vec![]);
        for (path, name) in [("Top.a", "a"), ("Top.b", "b")] {
            let child = ChainDesign::instance(&mut b, path, name, leaf, Some(t), vec![2.0, 4.0]);
            b.set_live_defaults(child, vec![1]).expect("an instance this builder handed out");
        }
        let ir = b.finish(t);
        assert_eq!(ir.check(), vec![], "the fixture passes check()");
        ir
    }
}

/// A design transpiled to its source text.
pub struct DerivedSource;

impl DerivedSource {
    fn source(ir: Ir) -> String {
        Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{e}")).source().unwrap_or_else(|e| panic!("{e}"))
    }
}

#[test]
fn the_source_holds_one_derive_function_per_binding() {
    // HII-18 AC 1: `Top.m.rr = t * 3.0` over the params of `Top` and `Top.m.l.r = rr * 2.0` over
    // those of `Top.m`; each is a function of its parent's params in declaration order, and the
    // export routes `k` to them
    let text = DerivedSource::source(ChainDesign::chain(true));
    assert_eq!(text.matches("fn derive_").count(), 2, "{text}");
    assert!(text.contains("fn derive_0_(params_: &[u8]) -> Vec<u8> {\n    let t = <f64 as runtime::Carried>::from_pin(&params_[0..8]);\n    <f64 as runtime::Carried>::pin(t * 3.0)\n}"), "{text}");
    assert!(text.contains("fn derive_1_(params_: &[u8]) -> Vec<u8> {\n    let rr = <f64 as runtime::Carried>::from_pin(&params_[0..8]);\n    <f64 as runtime::Carried>::pin(rr * 2.0)\n}"), "{text}");
    assert!(text.contains("pub extern \"C\" fn piperine_derive_3(k: u32, params: List<'_, u8>, mut out: BytesMut<'_>) -> u32"), "{text}");
    assert!(text.contains("0 if params.len() == 8 => Some(derive_0_(&params)),") && text.contains("1 if params.len() == 8 => Some(derive_1_(&params)),"), "{text}");
    // a design that derives nothing prints none of it (the sources of every other design are unchanged)
    let plain = DerivedSource::source(ChainDesign::chain(false));
    assert!(!plain.contains("fn derive_") && !plain.contains("piperine_derive_3"), "{plain}");
}

#[test]
fn compiled_derive_evaluates_the_placement_expression() {
    // HII-18 AC 1: the loaded function `k` gives the placement's expression over the parent's
    // params: `t * 3.0` for the middle instance, `rr * 2.0` for the leaf; a `k` it has no binding
    // for, or a parent's params of another count, is NaN; a design that derives nothing exports
    // no function, so its answer is NaN too
    let settings = CompileCache::shared().settings();
    let compiled = Transpiler::new(Arc::new(ChainDesign::chain(true))).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    let bytes = |value: f64| value.to_le_bytes().to_vec();
    assert_eq!(compiled.derive(0, &bytes(2.0), 8), Some(bytes(6.0)));
    assert_eq!(compiled.derive(1, &bytes(6.0), 8), Some(bytes(12.0)));
    assert_eq!(compiled.derive(0, &[bytes(1.0), bytes(2.0)].concat(), 8), None, "a parent of another width of params");
    assert_eq!(compiled.derive(2, &bytes(1.0), 8), None, "no binding 2");
    let plain = Transpiler::new(Arc::new(ChainDesign::chain(false))).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(plain.derive(0, &bytes(2.0), 8), None);
}

#[test]
fn one_derive_plan_serves_the_print_the_load_and_the_bind() {
    // FS-P3 AC 5: the transpiler computes the chain's derive plan once; the print reads it (two derive functions), the
    // compile's load check reads it (the library holds the export), and the compiled design keeps it for the bind's
    // param table: the same two bindings, `k` 0 computing `t * 3.0`, and no second plan computed by any of them
    let settings = CompileCache::shared().settings();
    let before = piperine_plan::DerivePlan::computed_on_this_thread();
    let transpiler = Transpiler::new(Arc::new(ChainDesign::chain(true))).unwrap_or_else(|e| panic!("{e}"));
    let text = transpiler.source().unwrap_or_else(|e| panic!("{e}"));
    let compiled = transpiler.compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    let circuit = compiled.circuit();
    assert_eq!(piperine_plan::DerivePlan::computed_on_this_thread() - before, 1, "one derive plan for the print, the load and the bind");
    assert_eq!(text.matches("fn derive_").count(), 2, "{text}");
    assert_eq!(compiled.derive_plan(), transpiler.derive_plan(), "the bind reads the plan the print read");
    assert_eq!(compiled.derive_plan().bindings().len(), 2);
    assert_eq!(compiled.derive(0, &2.0f64.to_le_bytes(), 8), Some(6.0f64.to_le_bytes().to_vec()));
    assert!(circuit.is_ok(), "the circuit binds");
}

#[test]
fn a_default_prints_one_function_over_the_params_of_its_own_instance() {
    // LPD-05 AC 10: `Top.a.g` and `Top.b.g` are `r * 2.0` over the params of `R`, one expression of one body, so one
    // function: it reads `r` at bytes 0..8 of the instance's 16 (`r` then `g`, 8 each) and `g` is not let-bound
    let text = DerivedSource::source(DefaultDesign::twice());
    assert_eq!(text.matches("fn derive_").count(), 1, "{text}");
    assert!(text.contains("fn derive_0_(params_: &[u8]) -> Vec<u8> {\n    let r = <f64 as runtime::Carried>::from_pin(&params_[0..8]);\n    <f64 as runtime::Carried>::pin(r * 2.0)\n}"), "{text}");
    assert!(text.contains("derive 0: Top.a.g from the params of Top.a"), "the comment names the first binding: {text}");
    assert!(text.contains("0 if params.len() == 16 => Some(derive_0_(&params)),") && !text.contains("1 if params.len()"), "{text}");
    // r = 3 gives 6, whatever the second param (the elaborated `g` here) holds
    let compiled = Transpiler::new(Arc::new(DefaultDesign::twice())).unwrap_or_else(|e| panic!("{e}")).compile(&CompileCache::shared().settings()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(compiled.derive(0, &[3.0f64.to_le_bytes(), 4.0f64.to_le_bytes()].concat(), 8), Some(6.0f64.to_le_bytes().to_vec()));
}

#[test]
fn the_export_keeps_its_symbol_and_signature() {
    // LPD-05 AC 11
    for design in [ChainDesign::chain(true), DefaultDesign::twice()] {
        let text = DerivedSource::source(design);
        assert!(text.contains("pub extern \"C\" fn piperine_derive_3(k: u32, params: List<'_, u8>, mut out: BytesMut<'_>) -> u32 {"), "{text}");
    }
}

#[test]
fn a_design_with_no_binding_prints_no_derive_function() {
    // LPD-06 AC 12: no placement expression and no live default: nothing of the derive machinery is printed
    let plain = DerivedSource::source(ChainDesign::chain(false));
    assert!(!plain.contains("fn derive_") && !plain.contains("piperine_derive_3"), "{plain}");
}
