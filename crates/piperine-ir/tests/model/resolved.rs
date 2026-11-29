//! Resolved nets in the IR (resolved-nets RN-03): a carrier of role `Resolved { driven }` reads the resolved value of
//! type `V` and is written with the driven type `X`, `Expression::Others` reads what the other drives resolve to,
//! `Expression::Resolve` combines the present drives of a resolver body through one instance of `resolve` per count, a net's
//! `Resolution` names its resolver, drives and holders, and `Ir::check` refuses each form that does not fit.

use piperine_ir::{
    BodyId, BodySpec, Broken, Carrier, Child, CarrierRole, Drive, Expression, ExpressionId, FunctionId, BuildFunctionSpec, Holder, InstanceId, InstanceSpec, Ir, IrBuilder, Local, BuildNetSpec, IrOrigin, IrResolution, ValueType,
};

/// The designs of the resolved-nets tests: a source, a resolver, and the instances of the `Resolve` that join them.
struct ResolvedNets;

impl ResolvedNets {
    const FILE: &'static str = "count.msl";

    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: ResolvedNets::FILE.into(), line, column: 5 }
    }

    fn spec(name: &str) -> BodySpec {
        BodySpec {
            name: name.into(),
            origin: ResolvedNets::origin(1),
            params: vec![],
            nodes: vec![],
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![],
        }
    }

    fn expression(b: &mut IrBuilder, kind: Expression, value_type: ValueType, line: u32) -> ExpressionId {
        b.expression(kind, value_type, ResolvedNets::origin(line))
    }

    /// `resolve::<k>` of the nature, for each `k` in `0..=2`: it takes `[bool; k]` and returns `u8`; `returns` is the
    /// type the one of count `wrong` gives instead, when a test needs a function of another type.
    fn instances(b: &mut IrBuilder, wrong: Option<(usize, ValueType)>) -> Vec<FunctionId> {
        (0..=2usize)
            .map(|count| {
                let return_type = wrong.as_ref().filter(|(at, _)| *at == count).map_or(ValueType::UnsignedInteger(8), |(_, value_type)| value_type.clone());
                let body = ResolvedNets::expression(b, Expression::Integer(0), return_type.clone(), 2);
                b.function(BuildFunctionSpec {
                    name: format!("resolve~{count}"),
                    origin: ResolvedNets::origin(2),
                    params: vec![Local { name: "drives".into(), value_type: ValueType::Array(Box::new(ValueType::Bool), count as u64), mutable: false }],
                    return_type,
                    locals: vec![],
                    body,
                })
            })
            .collect()
    }

    /// The resolver body `Count$resolve~2`: two `in` drives of the driven type and the `out` value, defined as the
    /// `Resolve` of both drives through `by_count`.
    fn resolver(b: &mut IrBuilder, by_count: Vec<FunctionId>, drives: Vec<u32>) -> BodyId {
        let body = b.body(ResolvedNets::spec("Count$resolve~2"));
        for name in ["d0", "d1"] {
            b.carrier(body, Carrier { name: name.into(), value_type: ValueType::Bool, role: CarrierRole::In, initial_value: None, origin: ResolvedNets::origin(3), count: None }).expect("a body this builder handed out");
        }
        b.carrier(body, Carrier { name: "v".into(), value_type: ValueType::UnsignedInteger(8), role: CarrierRole::Out, initial_value: None, origin: ResolvedNets::origin(3), count: None }).expect("a body this builder handed out");
        let value = ResolvedNets::expression(b, Expression::Resolve { by_count, drives, except: None }, ValueType::UnsignedInteger(8), 3);
        b.drive(body, Drive { carrier: 2, value, after: None, origin: ResolvedNets::origin(3), element: None, path: vec![] }).expect("a body this builder handed out");
        body
    }

    /// The holder body `Source`: `w` is resolved (value `u8`, driven `bool`), driven with `true`, and `seen` follows
    /// `w.others()`.
    fn source(b: &mut IrBuilder, driven: ValueType, drive_value: Expression, drive_ty: ValueType) -> BodyId {
        let body = b.body(ResolvedNets::spec("Source"));
        b.carrier(body, Carrier { name: "w".into(), value_type: ValueType::UnsignedInteger(8), role: CarrierRole::Resolved { driven, port: true }, initial_value: None, origin: ResolvedNets::origin(4), count: None }).expect("a body this builder handed out");
        b.carrier(body, Carrier { name: "seen".into(), value_type: ValueType::UnsignedInteger(8), role: CarrierRole::Signal, initial_value: Some(piperine_ir::TypeConstant::Integer(0)), origin: ResolvedNets::origin(5), count: None }).expect("a body this builder handed out");
        let drive = ResolvedNets::expression(b, drive_value, drive_ty, 4);
        b.drive(body, Drive { carrier: 0, value: drive, after: None, origin: ResolvedNets::origin(4), element: None, path: vec![] }).expect("a body this builder handed out");
        let others = ResolvedNets::expression(b, Expression::Others(0), ValueType::UnsignedInteger(8), 5);
        b.drive(body, Drive { carrier: 1, value: others, after: None, origin: ResolvedNets::origin(5), element: None, path: vec![] }).expect("a body this builder handed out");
        body
    }

    /// The design: `Source` is the top, its resolver the child `Source.w$resolve` over two drive nets, the first held
    /// by the top's carrier `w` and the second by the host.
    fn design(b: IrBuilder, source: BodyId, resolver: BodyId) -> Ir {
        ResolvedNets::design_held(b, source, resolver, &|root| vec![Some(Holder { instance: root, carrier: 0 }), None])
    }

    /// [`ResolvedNets::design`] with the net's holders given by `holders` from the top's instance: what a test of a wrong holder
    /// writes.
    fn design_held(mut b: IrBuilder, source: BodyId, resolver: BodyId, holders: &dyn Fn(InstanceId) -> Vec<Option<Holder>>) -> Ir {
        let top = b.next_instance_id();
        let value = b.net(BuildNetSpec { path: "Source.w".into(), value_type: ValueType::UnsignedInteger(8), declared_by: top, initial_value: None, origin: ResolvedNets::origin(4) });
        let seen = b.net(BuildNetSpec { path: "Source.seen".into(), value_type: ValueType::UnsignedInteger(8), declared_by: top, initial_value: Some(piperine_ir::TypeConstant::Integer(0)), origin: ResolvedNets::origin(5) });
        let drive = |b: &mut IrBuilder, k: u32| b.net(BuildNetSpec { path: format!("Source.w$drive{k}"), value_type: ValueType::Bool, declared_by: top, initial_value: None, origin: ResolvedNets::origin(4) });
        let (first, second) = (drive(&mut b, 0), drive(&mut b, 1));
        let others = b.net(BuildNetSpec { path: "Source.w$others0".into(), value_type: ValueType::UnsignedInteger(8), declared_by: top, initial_value: None, origin: ResolvedNets::origin(4) });
        let root = b.instance(InstanceSpec { path: "Source".into(), name: "Source".into(), body: source, parent: None, nodes: vec![], params: vec![], origin: ResolvedNets::origin(1) });
        b.bind_nets(root, vec![value, seen]).unwrap();
        let child = b.instance(InstanceSpec { path: "Source.w$resolve".into(), name: "w$resolve".into(), body: resolver, parent: Some(root), nodes: vec![], params: vec![], origin: ResolvedNets::origin(4) });
        b.bind_nets(child, vec![first, second, value]).unwrap();
        b.resolve_net(value, IrResolution { resolver: child, driven: ValueType::Bool, drives: vec![first, second], holders: holders(root), others: vec![(0, others)] }).unwrap();
        b.finish(root)
    }

    /// The whole design with the drive written as `drive_value` of type `drive_ty` for a carrier driven with `driven`,
    /// and the `Resolve` of the resolver given by `by_count` over `drives`.
    fn checked(driven: ValueType, drive_value: Expression, drive_ty: ValueType, wrong: Option<(usize, ValueType)>, drives: Vec<u32>) -> (Ir, Vec<Broken>) {
        let mut b = IrBuilder::new();
        let by_count = ResolvedNets::instances(&mut b, wrong);
        let resolver = ResolvedNets::resolver(&mut b, by_count, drives);
        let source = ResolvedNets::source(&mut b, driven, drive_value, drive_ty);
        let ir = ResolvedNets::design(b, source, resolver);
        let broken = ir.check();
        (ir, broken)
    }
}

/// The check of a design whose net's holders are given.
struct NetHolders;

impl NetHolders {
    /// The check of the design whose net's holders `holders` gives, everything else well formed.
    fn held(holders: &dyn Fn(InstanceId) -> Vec<Option<Holder>>) -> Vec<Broken> {
        let mut b = IrBuilder::new();
        let by_count = ResolvedNets::instances(&mut b, None);
        let resolver = ResolvedNets::resolver(&mut b, by_count, vec![0, 1]);
        let source = ResolvedNets::source(&mut b, ValueType::Bool, Expression::Bool(true), ValueType::Bool);
        ResolvedNets::design_held(b, source, resolver, holders).check()
    }
}

#[test]
fn a_resolved_net_is_built_checked_and_printed() {
    // RN-03: a `Resolved` carrier is driven with its driven type, `others()` reads the value type, `Resolve` is typed by
    // its instances' result, and the net records its resolver, drives and holders.
    let (ir, broken) = ResolvedNets::checked(ValueType::Bool, Expression::Bool(true), ValueType::Bool, None, vec![0, 1]);
    assert_eq!(broken, vec![], "a well formed resolved net");

    let printed = ir.to_string();
    assert!(printed.contains("carrier w: u8 resolved bool"), "the role names the driven type:\n{printed}");
    assert!(printed.contains("w.others()"), "`others()` is printed:\n{printed}");
    assert!(printed.contains("resolve [\"resolve~0\", \"resolve~1\", \"resolve~2\"] of (d0, d1)"), "`resolve` names its instances and drives:\n{printed}");

    assert!(
        printed.contains("net Source.w: u8  declared by Source  resolved by Source.w$resolve of bool drives (Source.w$drive0, Source.w$drive1) held by (Source#0, host) others (0: Source.w$others0)"),
        "the net prints its resolution:\n{printed}"
    );

    let net = ir.nets().find(|net| net.path() == "Source.w").expect("the value net");
    let resolution = net.resolution().expect("the value net is resolved");
    assert_eq!(resolution.drives.len(), 2, "one drive net per drive");
    assert_eq!(resolution.holders.iter().filter(|holder| holder.is_none()).count(), 1, "the host holds one drive");
    assert_eq!(resolution.driven, ValueType::Bool, "the net records its driven type");
    assert!(ir.nets().filter(|other| other.path() != "Source.w").all(|other| other.resolution().is_none()), "only the value net is resolved");

    let round_trip: Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serialises")).expect("deserialises");
    assert_eq!(round_trip, ir, "a resolved net survives serde");
}

#[test]
fn a_resolve_with_a_missing_count_or_another_type_is_refused() {
    // RN-03: `by_count` has one instance per count `0..=drives`, each taking `[X; k]` and returning `V`.
    let (_, short) = ResolvedNets::checked(ValueType::Bool, Expression::Bool(true), ValueType::Bool, None, vec![0, 1, 1]);
    assert!(short.iter().any(|e| e.what.contains("names 3 instances of the function for 3 drives; it needs one per count 0..=3")), "a missing count: {short:#?}");

    let (_, other) = ResolvedNets::checked(ValueType::Bool, Expression::Bool(true), ValueType::Bool, Some((1, ValueType::F64)), vec![0, 1]);
    assert!(other.iter().any(|e| e.what.contains("instance 1 (`resolve~1`) returns f64")), "an instance of another result type: {other:#?}");

    let (_, mixed) = ResolvedNets::checked(ValueType::Bool, Expression::Bool(true), ValueType::Bool, None, vec![0, 2]);
    assert!(mixed.iter().any(|e| e.what.contains("`resolve` drives hold two types, bool and u8")), "drives of two types: {mixed:#?}");

    // a drive of a resolved carrier writes the driven type, not the value type
    let (_, wrong_drive) = ResolvedNets::checked(ValueType::Bool, Expression::Integer(1), ValueType::UnsignedInteger(8), None, vec![0, 1]);
    assert!(wrong_drive.iter().any(|e| e.what.contains("the value of a drive must be bool, found u8")), "a drive of the value type is refused: {wrong_drive:#?}");

    // `others()` reads a resolved carrier only
    let mut b = IrBuilder::new();
    let by_count = ResolvedNets::instances(&mut b, None);
    let resolver = ResolvedNets::resolver(&mut b, by_count, vec![0, 1]);
    let source = ResolvedNets::source(&mut b, ValueType::Bool, Expression::Bool(true), ValueType::Bool);
    let signal_others = ResolvedNets::expression(&mut b, Expression::Others(1), ValueType::UnsignedInteger(8), 6);
    b.drive(source, Drive { carrier: 1, value: signal_others, after: None, origin: ResolvedNets::origin(6), element: None, path: vec![] }).expect("a body this builder handed out");
    let broken = ResolvedNets::design(b, source, resolver).check();
    assert!(broken.iter().any(|e| e.what.contains("`others()` of carrier 1, which is not a resolved carrier")), "others() of a signal: {broken:#?}");
}

/// A parent that binds the carriers of one child whose body has an `in` port `a` and a resolved carrier `w`, a `signal` (`port` false) or
/// a port (`port` true).
struct Placement;

impl Placement {
    /// The check of the design: `Parent` places `Holder` with `bound` carriers.
    fn broken(port: bool, bound: Vec<Option<u32>>) -> Vec<Broken> {
        let mut b = IrBuilder::new();
        let holder = b.body(ResolvedNets::spec("Holder"));
        b.carrier(holder, Carrier { name: "a".into(), value_type: ValueType::Bool, role: CarrierRole::In, initial_value: None, origin: ResolvedNets::origin(2), count: None }).expect("a body this builder handed out");
        b.carrier(holder, Carrier { name: "w".into(), value_type: ValueType::UnsignedInteger(8), role: CarrierRole::Resolved { driven: ValueType::Bool, port }, initial_value: None, origin: ResolvedNets::origin(3), count: None }).expect("a body this builder handed out");
        let parent = b.body(BodySpec { children: vec![Child { name: "h".into(), body: holder, nodes: vec![], params: vec![], origin: ResolvedNets::origin(5) }], ..ResolvedNets::spec("Parent") });
        b.carrier(parent, Carrier { name: "x".into(), value_type: ValueType::Bool, role: CarrierRole::Signal, initial_value: Some(piperine_ir::TypeConstant::Bool(false)), origin: ResolvedNets::origin(4), count: None }).expect("a body this builder handed out");
        b.carrier(parent, Carrier { name: "y".into(), value_type: ValueType::UnsignedInteger(8), role: CarrierRole::Signal, initial_value: Some(piperine_ir::TypeConstant::Integer(0)), origin: ResolvedNets::origin(4), count: None }).expect("a body this builder handed out");
        b.bind_child_carriers(parent, 0, bound).expect("a body this builder handed out");
        let top = b.next_instance_id();
        let net = |b: &mut IrBuilder, path: &str, value_type: ValueType, initial_value: piperine_ir::TypeConstant| b.net(BuildNetSpec { path: path.into(), value_type, declared_by: top, initial_value: Some(initial_value), origin: ResolvedNets::origin(4) });
        let x = net(&mut b, "Parent.x", ValueType::Bool, piperine_ir::TypeConstant::Bool(false));
        let y = net(&mut b, "Parent.y", ValueType::UnsignedInteger(8), piperine_ir::TypeConstant::Integer(0));
        let root = b.instance(InstanceSpec { path: "Parent".into(), name: "Parent".into(), body: parent, parent: None, nodes: vec![], params: vec![], origin: ResolvedNets::origin(1) });
        b.bind_nets(root, vec![x, y]).unwrap();
        let child = b.instance(InstanceSpec { path: "Parent.h".into(), name: "h".into(), body: holder, parent: Some(root), nodes: vec![], params: vec![], origin: ResolvedNets::origin(5) });
        b.bind_nets(child, vec![x, y]).unwrap();
        b.finish(root).check()
    }
}

#[test]
fn a_resolved_signal_is_no_port_of_a_child_binding() {
    // a resolved carrier that is a signal (`port: false`) is no port of its body: a parent that binds the carriers of the child
    // gives one entry for the `in` port only, and two entries are one too many; a resolved port (`port: true`) takes the second
    assert_eq!(Placement::broken(false, vec![Some(0)]), vec![], "one entry for the one port");
    let too_many = Placement::broken(false, vec![Some(0), Some(1)]);
    assert!(too_many.iter().any(|e| e.what.contains("binds 2 carriers, body Holder has 1 carrier ports")), "a resolved signal is counted as no port: {too_many:#?}");
    assert_eq!(Placement::broken(true, vec![Some(0), Some(1)]), vec![], "a resolved port is counted");
    let too_few = Placement::broken(true, vec![Some(0)]);
    assert!(too_few.iter().any(|e| e.what.contains("binds 1 carriers, body Holder has 2 carrier ports")), "a resolved port is counted as a port: {too_few:#?}");
}

#[test]
fn a_resolution_whose_holders_do_not_fit_its_drives_is_refused() {
    // RN-03: a net's `Resolution` has one holder per drive, each an instance of the design and a carrier of that instance's body
    // that is a resolved carrier (the host's drive has none): every other holder is refused by `Ir::check`
    assert_eq!(NetHolders::held(&|root| vec![Some(Holder { instance: root, carrier: 0 }), None]), vec![], "the well formed holders");
    let short = NetHolders::held(&|root| vec![Some(Holder { instance: root, carrier: 0 })]);
    assert!(short.iter().any(|e| e.what.contains("1 holders for 2 drives")), "a holder too few: {short:#?}");
    let long = NetHolders::held(&|root| vec![Some(Holder { instance: root, carrier: 0 }), None, None]);
    assert!(long.iter().any(|e| e.what.contains("3 holders for 2 drives")), "a holder too many: {long:#?}");
    let nobody = NetHolders::held(&|_| vec![Some(Holder { instance: InstanceId(99), carrier: 0 }), None]);
    assert!(nobody.iter().any(|e| e.what.contains("holder instance 99 out of range (2 instances)")), "an instance the design does not have: {nobody:#?}");
    let past = NetHolders::held(&|root| vec![Some(Holder { instance: root, carrier: 2 }), None]);
    assert!(past.iter().any(|e| e.what.contains("holder carrier 2 out of range for instance Source")), "a carrier the body does not have: {past:#?}");
    let signal = NetHolders::held(&|root| vec![Some(Holder { instance: root, carrier: 1 }), None]);
    assert!(signal.iter().any(|e| e.what.contains("holder carrier 1 (`seen`) of instance Source is no resolved carrier")), "a carrier in range that is a plain signal: {signal:#?}");
}
