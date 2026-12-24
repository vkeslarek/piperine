//! Scope: serialization of the whole IR: every storage type implements serde, a JSON round
//! trip gives an equal `Ir` (reals bit for bit, `inf` and `-0.0` included), and text that is no
//! `Ir` fails to deserialize.

use piperine_ir_fixtures::devices;
use piperine_ir_fixtures::live_defaults::LiveDefaults;
use piperine_ir_fixtures::live_starts::LiveStarts;

use devices::{Devices, ExpressionBuilder};
use piperine_ir::{
    Addend, BinaryOp, BodyData, BodyId, BodyNode, Branch, BranchKind, QuantityRole, Child, TypeConstant, ValueEnvironment, Expression, ExpressionData,
    ExpressionId, FunctionData, FunctionId, InstanceData, InstanceId, Ir, IrBuilder, LiveDefault, LiveStart, Local, StartItem, MathFn,
    IrNatureData, NatureId, NodeData, NodeId, NodeRef, NodeRole, Operator, IrOrigin, BodyParam, IrQuantity,
    IrReal, AnalogSite, Statement, StatementId, Terminal, UnaryOp, ValueType,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A static fact: the type implements both directions of serde.
struct SerdeBound<T: Serialize + DeserializeOwned>(std::marker::PhantomData<T>);

/// Every storage type, one bound each.
struct Bounds;

impl Bounds {
    fn hold() {
        let _ = (
            SerdeBound::<Ir>(std::marker::PhantomData),
            SerdeBound::<IrNatureData>(std::marker::PhantomData),
            SerdeBound::<IrQuantity>(std::marker::PhantomData),
            SerdeBound::<BodyData>(std::marker::PhantomData),
            SerdeBound::<BodyParam>(std::marker::PhantomData),
            SerdeBound::<BodyNode>(std::marker::PhantomData),
            SerdeBound::<NodeRole>(std::marker::PhantomData),
            SerdeBound::<Terminal>(std::marker::PhantomData),
            SerdeBound::<Branch>(std::marker::PhantomData),
            SerdeBound::<BranchKind>(std::marker::PhantomData),
            SerdeBound::<QuantityRole>(std::marker::PhantomData),
            SerdeBound::<AnalogSite>(std::marker::PhantomData),
            SerdeBound::<Local>(std::marker::PhantomData),
            SerdeBound::<LiveDefault>(std::marker::PhantomData),
            SerdeBound::<LiveStart>(std::marker::PhantomData),
            SerdeBound::<StartItem>(std::marker::PhantomData),
            SerdeBound::<Child>(std::marker::PhantomData),
            SerdeBound::<FunctionData>(std::marker::PhantomData),
            SerdeBound::<ExpressionData>(std::marker::PhantomData),
            SerdeBound::<Expression>(std::marker::PhantomData),
            SerdeBound::<Statement>(std::marker::PhantomData),
            SerdeBound::<Addend>(std::marker::PhantomData),
            SerdeBound::<Operator>(std::marker::PhantomData),
            SerdeBound::<UnaryOp>(std::marker::PhantomData),
            SerdeBound::<BinaryOp>(std::marker::PhantomData),
            SerdeBound::<MathFn>(std::marker::PhantomData),
            SerdeBound::<ValueEnvironment>(std::marker::PhantomData),
            SerdeBound::<ValueType>(std::marker::PhantomData),
            SerdeBound::<TypeConstant>(std::marker::PhantomData),
            SerdeBound::<InstanceData>(std::marker::PhantomData),
            SerdeBound::<NodeRef>(std::marker::PhantomData),
            SerdeBound::<NodeData>(std::marker::PhantomData),
            SerdeBound::<IrOrigin>(std::marker::PhantomData),
            SerdeBound::<IrReal>(std::marker::PhantomData),
        );
        let _ = (
            SerdeBound::<NatureId>(std::marker::PhantomData),
            SerdeBound::<BodyId>(std::marker::PhantomData),
            SerdeBound::<FunctionId>(std::marker::PhantomData),
            SerdeBound::<ExpressionId>(std::marker::PhantomData),
            SerdeBound::<StatementId>(std::marker::PhantomData),
            SerdeBound::<InstanceId>(std::marker::PhantomData),
            SerdeBound::<NodeId>(std::marker::PhantomData),
        );
    }
}

#[test]
fn storage_types_implement_serde() {
    Bounds::hold();
}

/// An IR holding the devices, the divider, and a body whose reals are the awkward ones.
struct Corpus;

impl Corpus {
    fn ir() -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        Devices::diode(&mut b);
        Devices::current_source(&mut b);
        let origin = IrOrigin { file: "reals.msl".into(), line: 1, column: 1 };
        let mut e = ExpressionBuilder::new(&mut b, "reals.msl", 1, 1);
        let reals = [f64::INFINITY, f64::NEG_INFINITY, -0.0, 0.0, 1e-14, f64::NAN, f64::MIN_POSITIVE];
        let ids: Vec<ExpressionId> = reals.iter().map(|&v| e.real(v)).collect();
        let sum = ids.iter().copied().reduce(|a, c| e.binary(BinaryOp::Add, a, c)).expect("reals");
        let statement = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value: sum }],
        });
        b.body(piperine_ir::BodySpec {
            name: "Reals".into(),
            origin: origin.clone(),
            params: vec![BodyParam {
                name: "x".into(),
                value_type: ValueType::F64,
                default: Some(TypeConstant::Real(IrReal::new(f64::NEG_INFINITY))),
                check: None,
                check_label: None,
                structural: false,
                origin: origin.clone(),
            }],
            nodes: vec![BodyNode {
                name: "a".into(),
                nature: el,
                role: NodeRole::Signal,
                initial_value: Some(IrReal::new(-0.0)),
                origin: origin.clone(),
            }],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![statement]),
            children: vec![],
        });
        let top = Devices::divider(&mut b);
        b.finish(top)
    }
}

#[test]
fn json_round_trip_gives_an_equal_ir() {
    let ir = Corpus::ir();
    let text = serde_json::to_string(&ir).expect("serialize");
    let back: Ir = serde_json::from_str(&text).expect("deserialize");
    assert_eq!(back, ir);
    // Serializing the copy gives the same text.
    assert_eq!(serde_json::to_string(&back).expect("serialize"), text);
}

#[test]
fn reals_survive_bit_for_bit() {
    let ir = Corpus::ir();
    let text = serde_json::to_string(&ir).expect("serialize");
    let back: Ir = serde_json::from_str(&text).expect("deserialize");
    let reals = back.bodies().find(|b| b.name() == "Reals").expect("Reals");
    let statement = reals.analog().expect("analog")[0];
    let Statement::Contribute { addends, .. } = back.statement(statement) else { panic!("a contribution") };
    let mut seen = Vec::new();
    Leaves::collect(&back, addends[0].value, &mut seen);
    let want: Vec<u64> = [f64::INFINITY, f64::NEG_INFINITY, -0.0, 0.0, 1e-14, f64::NAN, f64::MIN_POSITIVE]
        .iter()
        .map(|v| v.to_bits())
        .collect();
    assert_eq!(seen, want);
    assert_eq!(reals.nodes()[0].initial_value.map(IrReal::bits), Some((-0.0f64).to_bits()));
    assert_ne!(IrReal::new(-0.0), IrReal::new(0.0), "equality is by bit pattern");
    assert_eq!(IrReal::new(f64::NAN), IrReal::new(f64::NAN), "NaN equals itself bitwise");
}

#[test]
fn text_that_is_no_ir_fails_to_deserialize() {
    let valid = serde_json::to_string(&Corpus::ir()).expect("serialize");
    let truncated = &valid[..valid.len() / 2];
    for text in ["", "not json", "{}", "[1, 2, 3]", "null", "{\"natures\": []}", truncated] {
        assert!(serde_json::from_str::<Ir>(text).is_err(), "accepted: {text:.40}");
    }
}

/// The bit patterns of the real leaves of a sum, left to right.
struct Leaves;

impl Leaves {
    fn collect(ir: &Ir, id: ExpressionId, out: &mut Vec<u64>) {
        match ir.expression(id) {
            Expression::Real(r) => out.push(r.bits()),
            Expression::Binary { left: lhs, right: rhs, .. } => {
                Leaves::collect(ir, *lhs, out);
                Leaves::collect(ir, *rhs, out);
            }
            other => panic!("unexpected node {other:?}"),
        }
    }
}

#[test]
fn a_check_label_round_trips_and_names_the_check() {
    // a `where` of a placed module joined into a param is judged under the placed param's name: the label survives the JSON round
    // trip, the check goes by it, and a param with no label is checked under its own name; an IR written before the field reads as none
    let origin = IrOrigin { file: "label.msl".into(), line: 1, column: 1 };
    let own = BodyParam { name: "r".into(), value_type: ValueType::F64, default: None, check: None, check_label: None, structural: false, origin };
    let labelled = BodyParam { check_label: Some("laplace_nd#[0].den".into()), ..own.clone() };
    let back: BodyParam = serde_json::from_str(&serde_json::to_string(&labelled).expect("serialize")).expect("deserialize");
    assert_eq!(back, labelled);
    assert_eq!((back.check_name(), own.check_name()), ("check:laplace_nd#[0].den".to_string(), "check:r".to_string()));
    let mut json: serde_json::Value = serde_json::to_value(&own).expect("value");
    json.as_object_mut().expect("an object").remove("check_label");
    let old: BodyParam = serde_json::from_value(json).expect("an IR without the field");
    assert_eq!(old.check_label, None);
}

#[test]
fn a_live_default_round_trips_and_a_design_without_one_writes_no_key() {
    // §8.1.16: the body keeps each default as an expression, the instance which params hold theirs
    let ir = LiveDefaults::ir();
    let back: Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serialize")).expect("deserialize");
    assert_eq!(back, ir);
    let body = back.bodies().find(|body| body.name() == "R").expect("R");
    assert_eq!(body.live_defaults().iter().map(|default| default.param).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(body.live_default(2), body.live_defaults().get(1));
    assert_eq!(body.live_default(0), None, "`r` reads no param");
    assert_eq!(back.top().live_defaults(), [1, 2]);
    assert!(!serde_json::to_string(&Corpus::ir()).expect("serialize").contains("live_defaults"), "a design without one writes no key");
}

#[test]
fn a_live_start_round_trips_and_a_design_without_one_writes_no_key() {
    // §5.1.5: the body keeps the param each carrier starts at, and no constant
    let ir = LiveStarts::ir();
    let back: Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serialize")).expect("deserialize");
    assert_eq!(back, ir);
    let body = back.bodies().find(|body| body.name() == "Holder").expect("Holder");
    assert_eq!([0, 1, 2].map(|carrier| body.start_param(StartItem::Carrier(carrier))), [Some(0), Some(1), None]);
    assert_eq!([0, 1, 2].map(|carrier| body.has_initial_value(StartItem::Carrier(carrier))), [true, true, false]);
    assert!(!serde_json::to_string(&Corpus::ir()).expect("serialize").contains("live_starts"), "a design without one writes no key");
}
