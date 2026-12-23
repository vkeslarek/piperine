//! Scope: the IR forms of `generics`, built by hand through `IrBuilder`,
//! checked (valid and refused) and printed: a function that is the instance of a generic item.

use piperine_ir::{BodySpec, Derives, ValueEnvironment, Expression, TypeFieldsForm, FunctionId, BuildFunctionSpec, GenericInstance, InstanceSpec, Ir, IrBuilder, Local, IrOrigin, ReprForm, TypeData, ModelTypeKind, IrTypeId, ValueType, TypeVariantData};

/// The small designs every test of this target builds.
struct Designs;

impl Designs {
    /// A position in the file the designs are written in.
    fn origin() -> IrOrigin {
        IrOrigin { file: "generics.msl".into(), line: 1, column: 1 }
    }

    /// `enum <name> { None, Some(payload) }`, the arena entry the front end makes of `Option<payload>` (H.4, C148).
    fn option_of(b: &mut IrBuilder, name: &str, payload: ValueType) -> IrTypeId {
        let variants = vec![
            TypeVariantData { name: "None".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] },
            TypeVariantData { name: "Some".into(), discriminant: 1, form: TypeFieldsForm::Tuple, fields: vec![("0".into(), payload)] },
        ];
        let kind = ModelTypeKind::Enum { tag_levels: 1, variants };
        b.type_data(TypeData { name: name.into(), path: format!("std::option::{name}"), origin: Designs::origin(), kind, derives: Derives::default(), instance: None, repr: ReprForm::Derived })
    }

    /// `fn <name>(x: f64) -> f64 { x }` in a design of one empty module, marked as `instance` when given.
    fn with_function(name: &str, instance: Option<GenericInstance>) -> Ir {
        let mut b = IrBuilder::new();
        let x = Local { name: "x".into(), value_type: ValueType::F64, mutable: false };
        let body = b.expression(Expression::Local(0), ValueType::F64, Self::origin());
        let function: FunctionId = b.function(BuildFunctionSpec { name: name.into(), origin: Self::origin(), params: vec![x.clone()], return_type: ValueType::F64, locals: vec![x], body });
        if let Some(instance) = instance {
            b.mark_instance(function, instance);
        }
        let module = b.body(BodySpec { name: "Top".into(), origin: Self::origin(), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: module, parent: None, nodes: vec![], params: vec![], origin: Self::origin() });
        b.finish(top)
    }

    /// The instance `swap::<f64>`.
    fn swap() -> GenericInstance {
        GenericInstance { item: "swap".into(), arguments: vec!["f64".into()] }
    }
}

#[test]
fn a_function_instance_is_built_checked_and_printed() {
    // GN-02 AC 1: the instance is named from the item and its arguments, with no suffix (an `Option` result is one
    // value); the printer says which item the function instantiates
    let ir = Designs::with_function("swap::<f64>", Some(Designs::swap()));
    assert_eq!(ir.check(), vec![], "{ir}");
    let function = ir.functions().next().expect("the design has its function");
    assert_eq!(function.instance(), Some(&Designs::swap()));
    assert!(ir.to_string().contains("fn \"swap::<f64>\"(x: f64) -> f64"), "{ir}");
    assert!(ir.to_string().contains("// instance of swap"), "{ir}");
    let pair = GenericInstance { item: "widen".into(), arguments: vec!["3".into(), "u8".into()] };
    assert_eq!(pair.name(), "widen::<3, u8>");
    assert_eq!(Designs::with_function("widen::<3, u8>", Some(pair.clone())).check(), vec![]);
    assert_eq!(Designs::with_function("widen::<3, u8>.is", Some(pair)).check().len(), 1, "no half of a result has a function of its own");
    let written = Designs::with_function("plain", None);
    assert!(written.functions().next().is_some_and(|f| f.instance().is_none()));
    assert!(!written.to_string().contains("instance of"), "{written}");
    let round_trip: Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serializes")).expect("deserializes");
    assert_eq!(round_trip, ir, "the instance survives serde");
}

#[test]
fn an_instance_whose_name_disagrees_is_refused() {
    // GN-02 AC 1: a function marked as `swap::<f64>` named anything else is a malformed IR
    let ir = Designs::with_function("swap::<u8>", Some(Designs::swap()));
    let found = ir.check();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].what.contains("`swap::<f64>`") && found[0].what.contains("`swap::<u8>`"), "{:?}", found[0]);
}

impl Designs {
    /// A design of one empty module named `name`, marked as `instance` when given.
    fn with_body(name: &str, instance: Option<GenericInstance>) -> Ir {
        let mut b = IrBuilder::new();
        let module = b.body(BodySpec { name: name.into(), origin: Self::origin(), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        if let Some(instance) = instance {
            b.mark_body_instance(module, instance).expect("a body this builder handed out");
        }
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: module, parent: None, nodes: vec![], params: vec![], origin: Self::origin() });
        b.finish(top)
    }

    /// The instance `Ladder::<3>`.
    fn ladder() -> GenericInstance {
        GenericInstance { item: "Ladder".into(), arguments: vec!["3".into()] }
    }
}

#[test]
fn a_body_instance_is_built_checked_and_printed() {
    // GN-15 AC 2: a body that lowers an instance of a generic module is named from the module and its arguments, then the
    // suffix of its key params; the printer says which module it instantiates and serde keeps it
    let ir = Designs::with_body("Ladder::<3>", Some(Designs::ladder()));
    assert_eq!(ir.check(), vec![], "{ir}");
    assert_eq!(ir.bodies().next().and_then(|body| body.instance()), Some(&Designs::ladder()));
    assert!(ir.to_string().contains("body \"Ladder::<3>\"") && ir.to_string().contains("instance of Ladder"), "{ir}");
    assert_eq!(Designs::with_body("Ladder::<3>~r=1k", Some(Designs::ladder())).check(), vec![], "the key params' suffix is allowed");
    let written = Designs::with_body("Top", None);
    assert!(written.bodies().next().is_some_and(|body| body.instance().is_none()));
    assert!(!written.to_string().contains("instance of"), "{written}");
    let round_trip: Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serializes")).expect("deserializes");
    assert_eq!(round_trip, ir, "the body instance survives serde");
}

#[test]
fn a_body_whose_name_disagrees_with_its_instance_is_refused() {
    // GN-15 AC 2: a body marked as `Ladder::<3>` named anything else, or one that only shares its prefix, is malformed
    for name in ["Ladder::<4>", "Ladder::<3>x"] {
        let found = Designs::with_body(name, Some(Designs::ladder())).check();
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert!(found[0].what.contains("`Ladder::<3>`") && found[0].what.contains(name), "{:?}", found[0]);
    }
}

/// A design with a one-hot enum of four variants whose `Repr` is written by hand.
struct OneHot;

impl OneHot {
    /// The design: the enum `OneHot` (named `name`, marked an instance of `Pair` when `instance`),
    /// `encode` returning `[bool; encoded]` levels and `decode` taking `[bool; decoded]` levels and
    /// returning an `Option` of the enum; `width` is the width the type declares.
    fn ir(name: &str, instance: Option<GenericInstance>, width: u32, encoded: u64, decoded: u64) -> Ir {
        let mut b = IrBuilder::new();
        let variants = (0..4).map(|n| TypeVariantData { name: format!("S{n}"), discriminant: n, form: TypeFieldsForm::Unit, fields: vec![] }).collect();
        let one_hot = b.type_data(TypeData {
            name: name.into(),
            path: "OneHot".into(),
            origin: Designs::origin(),
            kind: ModelTypeKind::Enum { tag_levels: 2, variants },
            derives: Derives { repr: true, ..Derives::default() },
            instance,
            repr: ReprForm::Derived,
        });
        let enum_type = ValueType::Enum(one_hot);
        let array = |n: u64| ValueType::Array(Box::new(ValueType::Bool), n);
        let (x, l) = (Local { name: "x".into(), value_type: enum_type.clone(), mutable: false }, Local { name: "l".into(), value_type: array(decoded), mutable: false });
        let falses: Vec<_> = (0..encoded).map(|_| b.expression(Expression::Bool(false), ValueType::Bool, Designs::origin())).collect();
        let written = b.expression(Expression::Array(falses), array(encoded), Designs::origin());
        let variant = b.expression(Expression::VariantOf { value_type: one_hot, variant: 0, fields: vec![] }, enum_type.clone(), Designs::origin());
        // `Option<OneHot>`, the arena enum `std` declares (H.4, C148), whose variant 1 `Some` holds the decoded value
        let option_id = Designs::option_of(&mut b, "Option_OneHot", enum_type);
        let option = ValueType::Enum(option_id);
        let read = b.expression(Expression::VariantOf { value_type: option_id, variant: 1, fields: vec![variant] }, option.clone(), Designs::origin());
        let encode = b.function(BuildFunctionSpec { name: "OneHot::encode".into(), origin: Designs::origin(), params: vec![x.clone()], return_type: array(encoded), locals: vec![x], body: written });
        let decode = b.function(BuildFunctionSpec { name: "OneHot::decode".into(), origin: Designs::origin(), params: vec![l.clone()], return_type: option, locals: vec![l], body: read });
        b.set_repr(one_hot, ReprForm::HandWritten { width, encode, decode, present: 1 });
        let module = b.body(BodySpec { name: "Top".into(), origin: Designs::origin(), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: module, parent: None, nodes: vec![], params: vec![], origin: Designs::origin() });
        b.finish(top)
    }
}

#[test]
fn a_type_instance_and_a_hand_written_repr_are_built_checked_and_printed() {
    // GN-05 AC 1, GN-06 AC 1: a type is an instance named `item<arguments>`; its hand-written `Repr`
    // is `width` levels through `encode` and `decode`
    let pair = GenericInstance { item: "Pair".into(), arguments: vec!["f64".into()] };
    let ir = OneHot::ir("Pair<f64>", Some(pair.clone()), 4, 4, 4);
    assert_eq!(ir.check(), vec![], "{ir}");
    let data = &ir.types()[0];
    assert_eq!(data.instance, Some(pair));
    assert!(matches!(data.repr, ReprForm::HandWritten { width: 4, .. }), "{:?}", data.repr);
    let text = ir.to_string();
    assert!(text.contains("instance of Pair") && text.contains("repr hand-written 4 levels, encode \"OneHot::encode\", decode \"OneHot::decode\""), "{text}");
    let round_trip: Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serializes")).expect("deserializes");
    assert_eq!(round_trip, ir, "the instance and the repr survive serde");
    let derived = OneHot::ir("OneHot", None, 4, 4, 4);
    assert_eq!(derived.check(), vec![]);
}

#[test]
fn a_hand_written_repr_with_wrong_signatures_is_refused() {
    // GN-05: `encode` must return `[bool; width]` and `decode` take it; the width is one level at least
    let encode = OneHot::ir("OneHot", None, 4, 3, 4).check();
    assert!(encode.iter().any(|b| b.what.contains("the encode of a hand-written Repr")), "{encode:?}");
    let decode = OneHot::ir("OneHot", None, 4, 4, 5).check();
    assert!(decode.iter().any(|b| b.what.contains("the decode of a hand-written Repr")), "{decode:?}");
    let empty = OneHot::ir("OneHot", None, 0, 4, 4).check();
    assert!(empty.iter().any(|b| b.what.contains("at least one level")), "{empty:?}");
    let named = OneHot::ir("Pair<u8>", Some(GenericInstance { item: "Pair".into(), arguments: vec!["f64".into()] }), 4, 4, 4).check();
    assert!(named.iter().any(|b| b.what.contains("a generic instance of `Pair`")), "{named:?}");
}

/// The IR reads of the run's settings: whether the run set its temperature.
struct RunSettings;

impl RunSettings {
    /// `fn read(x: f64) -> Option<f64> { if temperature_given { Some(temperature) } else { None } }` in a design of one empty
    /// module: `temperature()` built of its two reads as the arena enum `Option<f64>` is (C148), the given flag typed as `given`.
    fn with_read(given: ValueType) -> Ir {
        let mut b = IrBuilder::new();
        let x = Local { name: "x".into(), value_type: ValueType::F64, mutable: false };
        let option = Designs::option_of(&mut b, "Option_f64", ValueType::F64);
        let flag = b.expression(Expression::Environment(ValueEnvironment::TemperatureGiven), given, Designs::origin());
        let value = b.expression(Expression::Environment(ValueEnvironment::Temperature), ValueType::F64, Designs::origin());
        let some = b.expression(Expression::VariantOf { value_type: option, variant: 1, fields: vec![value] }, ValueType::Enum(option), Designs::origin());
        let none = b.expression(Expression::VariantOf { value_type: option, variant: 0, fields: vec![] }, ValueType::Enum(option), Designs::origin());
        let read = b.expression(Expression::If { condition: flag, then: some, otherwise: none }, ValueType::Enum(option), Designs::origin());
        b.function(BuildFunctionSpec { name: "read".into(), origin: Designs::origin(), params: vec![x.clone()], return_type: ValueType::Enum(option), locals: vec![x], body: read });
        let module = b.body(BodySpec { name: "Top".into(), origin: Designs::origin(), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: module, parent: None, nodes: vec![], params: vec![], origin: Designs::origin() });
        b.finish(top)
    }
}

#[test]
fn run_setting_reads_are_built_checked_and_printed() {
    // GN-24 AC 1, GN-25 AC 1, GN-29 AC 1: `temperature()` is built of the reads (given, temperature); the given flag is a
    // `bool`, a read typed otherwise is a malformed IR, and the printer names it
    let ir = RunSettings::with_read(ValueType::Bool);
    assert_eq!(ir.check(), vec![], "{ir}");
    assert!(ir.to_string().contains("temperature_given()"), "{ir}");
    let round_trip: Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serializes")).expect("deserializes");
    assert_eq!(round_trip, ir, "the read survives serde");
    let wrong = RunSettings::with_read(ValueType::F64);
    assert!(!wrong.check().is_empty(), "a `temperature_given` typed `f64` is refused");
}
