//! Arrays of carriers and of nodes in the IR: an array carrier is one
//! `Carrier` with a `count`, an element read, an element's previous value, an element's `changed()` and an element
//! event name it, `Ir::check` types and refuses each form, the printer writes it, and serde round-trips it.

use piperine_ir::{
    BodyId, BodyNode, BodySpec, Carrier, CarrierRole, CarrierWindow, Child, CommitTarget, TypeConstant, Drive, Event, EventSource, Expression, ExpressionId, InstanceSpec, Ir, IrBuilder, IrNetId,
    BuildNetSpec, NodeArray, NodeRef, NodeRole, NodeSpec, IrOrigin, Projection, Statement, ValueType,
};

/// The bodies and designs the carrier-array tests check, each beside the MSL it transcribes.
struct CarrierArrayDesign;

impl CarrierArrayDesign {
    const FILE: &'static str = "ram.msl";

    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: CarrierArrayDesign::FILE.into(), line, column: 5 }
    }

    /// `module Ram() { signal mem: [Bit<u8>; 8] = 0; signal en: Bit = false; }`: carrier 0 is the array, carrier 1 a
    /// scalar.
    fn memory(b: &mut IrBuilder) -> BodyId {
        let spec = BodySpec {
            name: "Ram".into(),
            origin: CarrierArrayDesign::origin(1),
            params: vec![],
            nodes: vec![],
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![],
        };
        let body = b.body(spec);
        let mem = Carrier {
            name: "mem".into(),
            value_type: ValueType::UnsignedInteger(8),
            role: CarrierRole::Signal,
            initial_value: Some(TypeConstant::Integer(0)),
            origin: CarrierArrayDesign::origin(2),
            count: Some(8),
        };
        b.carrier(body, mem).expect("a body this builder handed out");
        let en = Carrier { name: "en".into(), value_type: ValueType::Bool, role: CarrierRole::Signal, initial_value: None, origin: CarrierArrayDesign::origin(3), count: None };
        b.carrier(body, en).expect("a body this builder handed out");
        body
    }

    /// A body `name` of `nodes` and nothing else.
    fn spec(name: &str, nodes: Vec<BodyNode>) -> BodySpec {
        BodySpec {
            name: name.into(),
            origin: CarrierArrayDesign::origin(1),
            params: vec![],
            nodes,
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![],
        }
    }

    /// An expression of `kind` typed `value_type` at `line`.
    fn expression(b: &mut IrBuilder, kind: Expression, value_type: ValueType, line: u32) -> ExpressionId {
        b.expression(kind, value_type, CarrierArrayDesign::origin(line))
    }

    /// The design whose top places `body` once, binding one net per carrier.
    fn design(b: IrBuilder, body: BodyId, carriers: &[(&str, ValueType)]) -> Ir {
        CarrierArrayDesign::design_with_nodes(b, body, carriers, 0)
    }

    /// [`design`](CarrierArrayDesign::design) with `nodes` nodes of the first nature, `Ram.bl[k]`, bound to the body's nodes.
    fn design_with_nodes(mut b: IrBuilder, body: BodyId, carriers: &[(&str, ValueType)], nodes: u32) -> Ir {
        let top = b.next_instance_id();
        let nets: Vec<IrNetId> = carriers
            .iter()
            .map(|(name, value_type)| b.net(BuildNetSpec { path: format!("Ram.{name}"), value_type: value_type.clone(), declared_by: top, initial_value: None, origin: CarrierArrayDesign::origin(2) }))
            .collect();
        let nature = b.find_nature("Electrical");
        let bound: Vec<NodeRef> = match nature {
            Some(nature) => (0..nodes)
                .map(|k| NodeRef::Node(b.node(NodeSpec { path: format!("Ram.bl[{k}]"), nature, declared_by: top, initial_value: None, origin: CarrierArrayDesign::origin(2) })))
                .collect(),
            None => Vec::new(),
        };
        let id = b.instance(InstanceSpec {
            path: "Ram".into(),
            name: "Ram".into(),
            body,
            parent: None,
            nodes: bound,
            params: vec![],
            origin: CarrierArrayDesign::origin(1),
        });
        b.bind_nets(id, nets).unwrap();
        b.finish(id)
    }

    /// The array memory with the reads `reads` put in a reaction of the body, one `let` each.
    fn with_reads(reads: impl FnOnce(&mut IrBuilder) -> Vec<ExpressionId>) -> Vec<piperine_ir::Broken> {
        let mut b = IrBuilder::new();
        let body = CarrierArrayDesign::memory(&mut b);
        let mut lets = Vec::new();
        for (k, read) in reads(&mut b).into_iter().enumerate() {
            lets.push(b.statement(Statement::Let { local: k as u32, initial_value: read }));
        }
        let go = b.event(body, Event { source: EventSource::Settle, guard: None, origin: CarrierArrayDesign::origin(4) }).expect("a body this builder handed out");
        let locals = (0..lets.len()).map(|k| piperine_ir::Local { name: format!("v{k}"), value_type: ValueType::UnsignedInteger(8), mutable: false }).collect();
        b.reaction(body, piperine_ir::DigitalReaction { on: vec![go], statements: lets, locals, origin: CarrierArrayDesign::origin(5) }).expect("a body this builder handed out");
        CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("en", ValueType::Bool)]).check()
    }
}

#[test]
fn element_forms_are_checked_against_the_array() {
    // CV-24: `x[i]`, `x[k].prev()` and `x[k].changed()` on an array carrier with an integer index and a constant
    // element below the count are well formed.
    let ok = CarrierArrayDesign::with_reads(|b| {
        let at = CarrierArrayDesign::expression(b, Expression::Integer(3), ValueType::UnsignedInteger(8), 6);
        let read = CarrierArrayDesign::expression(b, Expression::CarrierElement { carrier: 0, index: at }, ValueType::UnsignedInteger(8), 6);
        let index = piperine_ir_fixtures::devices::ExpressionBuilder::copy(b, at);
        let previous = CarrierArrayDesign::expression(b, Expression::ElementPrevious { carrier: 0, index }, ValueType::UnsignedInteger(8), 7);
        vec![read, previous]
    });
    assert_eq!(ok, vec![], "the element forms of an array carrier are well formed");

    // each refused form is one entry that names its rule
    let past = CarrierArrayDesign::with_reads(|b| {
        let at = CarrierArrayDesign::expression(b, Expression::Integer(8), ValueType::UnsignedInteger(8), 6);
        vec![CarrierArrayDesign::expression(b, Expression::CarrierElement { carrier: 0, index: at }, ValueType::UnsignedInteger(8), 6)]
    });
    assert_eq!(past.len(), 1, "{past:#?}");
    assert!(past[0].what.contains("the constant index 8") && past[0].what.contains("out of range for an array of 8"), "{past:#?}");

    let scalar = CarrierArrayDesign::with_reads(|b| {
        let at = CarrierArrayDesign::expression(b, Expression::Integer(0), ValueType::UnsignedInteger(8), 6);
        vec![CarrierArrayDesign::expression(b, Expression::CarrierElement { carrier: 1, index: at }, ValueType::UnsignedInteger(8), 6)]
    });
    assert!(scalar.iter().any(|e| e.what.contains("which is no array of carriers")), "{scalar:#?}");

    let real_index = CarrierArrayDesign::with_reads(|b| {
        let at = CarrierArrayDesign::expression(b, Expression::Real(piperine_ir::IrReal::new(1.0)), ValueType::F64, 6);
        vec![CarrierArrayDesign::expression(b, Expression::CarrierElement { carrier: 0, index: at }, ValueType::UnsignedInteger(8), 6)]
    });
    assert!(real_index.iter().any(|e| e.what.contains("the index of an element read must be an integer")), "{real_index:#?}");

    // an element read typed other than the element's type, and `changed()` typed other than `bool`
    let mistyped = CarrierArrayDesign::with_reads(|b| {
        let at = CarrierArrayDesign::expression(b, Expression::Integer(0), ValueType::UnsignedInteger(8), 6);
        let wrong = CarrierArrayDesign::expression(b, Expression::CarrierElement { carrier: 0, index: at }, ValueType::UnsignedInteger(16), 6);
        let flag = CarrierArrayDesign::expression(b, Expression::ElementChanged { carrier: 0, index: at }, ValueType::UnsignedInteger(8), 7);
        vec![wrong, flag]
    });
    assert!(mistyped.iter().any(|e| e.what.contains("typed u16, its form gives u8")), "{mistyped:#?}");
    assert!(mistyped.iter().any(|e| e.what.contains("typed u8, its form gives bool")), "{mistyped:#?}");

    // a whole read is typed `[u8; 8]`, and its previous value is not read whole
    let whole = CarrierArrayDesign::with_reads(|b| {
        let array = ValueType::Array(Box::new(ValueType::UnsignedInteger(8)), 8);
        let whole = CarrierArrayDesign::expression(b, Expression::Carrier(0), array, 6);
        let wrong = CarrierArrayDesign::expression(b, Expression::Previous(0), ValueType::UnsignedInteger(8), 7);
        let _ = whole;
        vec![wrong]
    });
    assert!(whole.iter().any(|e| e.what.contains("an array of carriers: read one element's")), "{whole:#?}");
    let untyped = CarrierArrayDesign::with_reads(|b| vec![CarrierArrayDesign::expression(b, Expression::Carrier(0), ValueType::UnsignedInteger(8), 6)]);
    assert!(untyped.iter().any(|e| e.what.contains("typed u8, its form gives [u8; 8]")), "a whole read is the array: {untyped:#?}");
}

#[test]
fn an_element_event_names_an_element_of_an_array_carrier() {
    // CV-24: `on mem[3].changed()` is `EventSource::ElementChanged { carrier: 0, element: 3 }`.
    let mut b = IrBuilder::new();
    let body = CarrierArrayDesign::memory(&mut b);
    b.event(body, Event { source: EventSource::ElementChanged { carrier: 0, element: 3 }, guard: None, origin: CarrierArrayDesign::origin(4) }).expect("a body this builder handed out");
    let ir = CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("en", ValueType::Bool)]);
    assert_eq!(ir.check(), vec![]);
    assert!(ir.to_string().contains("event E0 changed mem[3]"), "{ir}");

    for (carrier, element, what) in [(0, 8, "out of range for an array of 8"), (1, 0, "which is no array of carriers"), (9, 0, "out of range (2 carriers)")] {
        let mut b = IrBuilder::new();
        let body = CarrierArrayDesign::memory(&mut b);
        b.event(body, Event { source: EventSource::ElementChanged { carrier, element }, guard: None, origin: CarrierArrayDesign::origin(4) }).expect("a body this builder handed out");
        let broken = CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("en", ValueType::Bool)]).check();
        assert!(broken.iter().any(|e| e.what.contains(what)), "carrier {carrier} element {element}: {broken:#?}");
    }
}

#[test]
fn an_array_of_nodes_names_consecutive_body_nodes_and_round_trips() {
    // CV-23: `signal bl: [Electrical; 4]` is four nodes `bl[0]` to `bl[3]` and one `NodeArray`.
    let mut b = IrBuilder::new();
    let potential = piperine_ir::IrQuantity { name: "Voltage".into(), access: "v".into(), units: "V".into(), abstol: piperine_ir::IrReal::new(1e-6) };
    let nature = b.nature("Electrical", potential, None);
    let nodes: Vec<BodyNode> = (0..4)
        .map(|k| BodyNode { name: format!("bl[{k}]"), nature, role: NodeRole::Signal, initial_value: None, origin: CarrierArrayDesign::origin(2) })
        .collect();
    let body = b.body(CarrierArrayDesign::spec("Ladder", nodes));
    b.node_array(body, NodeArray { name: "bl".into(), first: 0, count: 4, origin: CarrierArrayDesign::origin(2) }).expect("a body this builder handed out");
    let ir = CarrierArrayDesign::design_with_nodes(b, body, &[], 4);
    assert_eq!(ir.check(), vec![]);
    let json = serde_json::to_string(&ir).expect("an IR serializes");
    let back: Ir = serde_json::from_str(&json).expect("and reads back");
    assert_eq!(back, ir, "the node arrays survive serde");
    assert_eq!(ir.body(body).node_arrays().len(), 1);

    // an array that runs past the body's nodes, and one whose nodes are named otherwise, are each refused
    let mut b = IrBuilder::new();
    let body = b.body(CarrierArrayDesign::spec("Bad", vec![]));
    b.node_array(body, NodeArray { name: "bl".into(), first: 0, count: 4, origin: CarrierArrayDesign::origin(2) }).expect("a body this builder handed out");
    let broken = CarrierArrayDesign::design(b, body, &[]).check();
    assert!(broken.iter().any(|e| e.what.contains("array of nodes bl holds nodes 0..4, out of range (0 nodes)")), "{broken:#?}");
}

#[test]
fn an_array_of_nodes_generation_made_may_lack_elements_and_its_order_may_not_break() {
    // §8.2.7: the nodes of a generated array keep the indexes of their iterations, ascending; a gap is legal, a repeat is not
    let checked = |names: [&str; 3]| {
        let mut b = IrBuilder::new();
        let potential = piperine_ir::IrQuantity { name: "Voltage".into(), access: "v".into(), units: "V".into(), abstol: piperine_ir::IrReal::new(1e-6) };
        let nature = b.nature("Electrical", potential, None);
        let nodes: Vec<BodyNode> = names.iter().map(|name| BodyNode { name: name.to_string(), nature, role: NodeRole::Signal, initial_value: None, origin: CarrierArrayDesign::origin(2) }).collect();
        let body = b.body(CarrierArrayDesign::spec("Ladder", nodes));
        b.node_array(body, NodeArray { name: "bl".into(), first: 0, count: 3, origin: CarrierArrayDesign::origin(2) }).expect("a body this builder handed out");
        CarrierArrayDesign::design_with_nodes(b, body, &[], 3).check()
    };
    assert_eq!(checked(["bl[0]", "bl[2]", "bl[3]"]), vec![]);
    assert_eq!(checked(["bl[0][1]", "bl[1][0]", "bl[2][1]"]), vec![]);
    for broken in [["bl[0]", "bl[2]", "bl[1]"], ["bl[0]", "bl[0]", "bl[1]"], ["bl[0]", "bl[1][0]", "bl[2]"]] {
        assert!(checked(broken).iter().any(|e| e.what.contains("is no element after the one before it")), "{broken:?}");
    }
}

#[test]
fn the_element_names_of_an_array_name_each_of_its_elements() {
    // §8.2.7: `names` of 8 elements: places of a [3, 4] array, ascending and inside it, one per element
    let checked = |lengths: Vec<u64>, held: Option<Vec<u64>>| {
        let mut b = IrBuilder::new();
        let body = CarrierArrayDesign::memory(&mut b);
        b.element_names(body, piperine_ir::ElementNames { name: "mem".into(), lengths, held, origin: CarrierArrayDesign::origin(2) }).expect("a body this builder handed out");
        let ir = CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("en", ValueType::Bool)]);
        let names = ir.body(body).element_names("mem").expect("the record").clone();
        (ir.check(), names)
    };
    let (broken, names) = checked(vec![3, 4], Some(vec![0, 1, 2, 4, 5, 6, 8, 11]));
    assert_eq!(broken, vec![]);
    assert_eq!(names.indexes(3), Some(vec![1, 0]), "place 4 of [3, 4]");
    assert_eq!(names.stored(&[2, 3]), Some(7), "place 11 is the last element");
    assert_eq!(names.stored(&[0, 3]), None, "a gap");
    assert_eq!(names.stored(&[3, 0]), None, "past the end");
    assert_eq!(checked(vec![2, 4], None).0, vec![]);
    for (lengths, held) in [(vec![3, 4], None), (vec![3, 4], Some(vec![0, 1])), (vec![2, 4], Some(vec![0, 1, 2, 3, 4, 5, 6, 8])), (vec![3, 4], Some(vec![1, 0, 2, 4, 5, 6, 8, 11]))] {
        let broken = checked(lengths, held).0;
        assert!(broken.iter().any(|e| e.what.contains("the element names of mem do not name its 8 elements")), "{broken:?}");
    }
}

#[test]
fn a_kept_initial_value_is_that_of_a_carrier_that_has_one() {
    // §7 rule 10: `mem` (carrier 0) starts at 0, `en` (carrier 1) at nothing, and the body has no carrier 2
    let kept = |carrier: u32| {
        let mut b = IrBuilder::new();
        let body = CarrierArrayDesign::memory(&mut b);
        b.keep_initial_value(body, carrier).expect("a body this builder handed out");
        CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("en", ValueType::Bool)])
    };
    let ir = kept(0);
    assert_eq!(ir.check(), vec![]);
    let body = ir.instances().next().expect("the top").body();
    assert_eq!([0, 1].map(|carrier| body.keeps_initial_value(carrier)), [true, false]);
    assert!(ir.print_structural().contains("init 0 kept"), "{}", ir.print_structural());
    for (carrier, told) in [(1, "carrier en keeps an initial value it does not have"), (2, "the kept initial value of carrier 2, out of range (2 carriers)")] {
        let broken = kept(carrier).check();
        assert!(broken.iter().any(|one| one.what.contains(told)), "{broken:?}");
    }
}

/// The body `Regs`: `mem: [Bit<u8>; 8]` (carrier 0), `st: Bit<(u8, bool)>` (carrier 1), `en: Bit` (carrier 2).
struct Registers;

impl Registers {
    /// The pair `(u8, bool)` the scalar carrier `st` holds.
    fn pair() -> ValueType {
        ValueType::Tuple(vec![ValueType::UnsignedInteger(8), ValueType::Bool])
    }

    /// The design with the body `Regs` and the statements `write` returns as one reaction; its broken invariants.
    fn checked(write: impl FnOnce(&mut IrBuilder) -> Vec<Statement>) -> (Ir, Vec<piperine_ir::Broken>) {
        let mut b = IrBuilder::new();
        let body = b.body(CarrierArrayDesign::spec("Regs", vec![]));
        let carrier = |name: &str, value_type: ValueType, count: Option<u64>, line: u32| Carrier {
            name: name.into(),
            value_type,
            role: CarrierRole::Signal,
            initial_value: None,
            origin: CarrierArrayDesign::origin(line),
            count,
        };
        b.carrier(body, carrier("mem", ValueType::UnsignedInteger(8), Some(8), 2)).expect("a body this builder handed out");
        b.carrier(body, carrier("st", Registers::pair(), None, 3)).expect("a body this builder handed out");
        b.carrier(body, carrier("en", ValueType::Bool, None, 4)).expect("a body this builder handed out");
        let statements: Vec<_> = write(&mut b).into_iter().map(|statement| b.statement(statement)).collect();
        let go = b.event(body, Event { source: EventSource::Settle, guard: None, origin: CarrierArrayDesign::origin(5) }).expect("a body this builder handed out");
        b.reaction(body, piperine_ir::DigitalReaction { on: vec![go], statements, locals: vec![], origin: CarrierArrayDesign::origin(6) }).expect("a body this builder handed out");
        let ir = CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("st", Registers::pair()), ("en", ValueType::Bool)]);
        let broken = ir.check();
        (ir, broken)
    }

    /// A commit of `value` to carrier `carrier` through `target`.
    fn commit(carrier: u32, value: ExpressionId, target: Option<CommitTarget>) -> Statement {
        Statement::Commit { carrier, value, after: None, target }
    }
}

#[test]
fn commit_targets_and_windows_are_checked() {
    // CV-25: `mem[3] <- 5;`, `mem[i] <- 5;` (a run-time index) and `st.1 <- true;` are well formed and print with
    // their targets.
    let (ir, broken) = Registers::checked(|b| {
        let (five, three, yes) = (
            CarrierArrayDesign::expression(b, Expression::Integer(5), ValueType::UnsignedInteger(8), 7),
            CarrierArrayDesign::expression(b, Expression::Integer(3), ValueType::UnsignedInteger(8), 7),
            CarrierArrayDesign::expression(b, Expression::Bool(true), ValueType::Bool, 8),
        );
        vec![
            Registers::commit(0, five, Some(CommitTarget { element: Some(three), path: vec![] })),
            Registers::commit(1, yes, Some(CommitTarget { element: None, path: vec![Projection::Field(1)] })),
        ]
    });
    assert_eq!(broken, vec![]);
    let printed = ir.to_string();
    assert!(printed.contains("mem[3u8] <- 5u8") && printed.contains("st.1 <- true"), "the targets print:\n{printed}");

    // each refused target is one entry that names its rule
    let refused = |write: fn(&mut IrBuilder) -> Vec<Statement>, what: &str| {
        let (_, broken) = Registers::checked(write);
        assert!(broken.iter().any(|e| e.what.contains(what)), "{what}: {broken:#?}");
    };
    refused(
        |b| {
            let (yes, at) = (CarrierArrayDesign::expression(b, Expression::Bool(true), ValueType::Bool, 7), CarrierArrayDesign::expression(b, Expression::Integer(0), ValueType::UnsignedInteger(8), 7));
            vec![Registers::commit(2, yes, Some(CommitTarget { element: Some(at), path: vec![] }))]
        },
        "which is no array of carriers",
    );
    refused(
        |b| {
            let (five, at) = (CarrierArrayDesign::expression(b, Expression::Integer(5), ValueType::UnsignedInteger(8), 7), CarrierArrayDesign::expression(b, Expression::Integer(8), ValueType::UnsignedInteger(8), 7));
            vec![Registers::commit(0, five, Some(CommitTarget { element: Some(at), path: vec![] }))]
        },
        "the constant index 8 of a commit's element is out of range for an array of 8",
    );
    refused(
        |b| {
            let (yes, at) = (CarrierArrayDesign::expression(b, Expression::Bool(true), ValueType::Bool, 7), CarrierArrayDesign::expression(b, Expression::Integer(0), ValueType::UnsignedInteger(8), 7));
            vec![Registers::commit(0, yes, Some(CommitTarget { element: Some(at), path: vec![] }))]
        },
        "the value of a commit must be u8, found bool",
    );
    refused(
        |b| {
            let five = CarrierArrayDesign::expression(b, Expression::Integer(5), ValueType::UnsignedInteger(8), 7);
            vec![Registers::commit(1, five, Some(CommitTarget { element: None, path: vec![Projection::Field(2)] }))]
        },
        "field 2 of a tuple of 2",
    );
    refused(
        |b| {
            let yes = CarrierArrayDesign::expression(b, Expression::Bool(true), ValueType::Bool, 7);
            vec![Registers::commit(1, yes, Some(CommitTarget { element: None, path: vec![Projection::Field(0)] }))]
        },
        "the value of a commit must be u8, found bool",
    );

    // a definition of one element: `mem[2] = 7;` is well formed, element 9 is not
    for (element, ok) in [(2u64, true), (9, false)] {
        let mut b = IrBuilder::new();
        let body = CarrierArrayDesign::memory(&mut b);
        let value = CarrierArrayDesign::expression(&mut b, Expression::Integer(7), ValueType::UnsignedInteger(8), 7);
        b.drive(body, Drive { carrier: 0, value, after: None, origin: CarrierArrayDesign::origin(7), element: Some(element), path: vec![] }).expect("a body this builder handed out");
        let ir = CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("en", ValueType::Bool)]);
        let broken = ir.check();
        if ok {
            assert_eq!(broken, vec![]);
            assert!(ir.to_string().contains("drive mem[2] = 7u8"), "{ir}");
        } else {
            assert!(broken.iter().any(|e| e.what.contains("the element 9 of a definition is out of range for an array of 8")), "{broken:#?}");
        }
    }

    // a window of an array carrier given to a child's port: element 3 as a scalar is inside `mem`, element 8 is not
    for (first, ok) in [(3u64, true), (8, false)] {
        let mut b = IrBuilder::new();
        let leaf = b.body(CarrierArrayDesign::spec("Leaf", vec![]));
        b.carrier(leaf, Carrier { name: "d".into(), value_type: ValueType::UnsignedInteger(8), role: CarrierRole::In, initial_value: None, origin: CarrierArrayDesign::origin(2), count: None }).expect("a body this builder handed out");
        let child = Child { name: "leaf".into(), body: leaf, nodes: vec![], params: vec![], origin: CarrierArrayDesign::origin(3) };
        let ram = b.body(BodySpec { children: vec![child], ..CarrierArrayDesign::spec("Ram", vec![]) });
        b.carrier(
            ram,
            Carrier { name: "mem".into(), value_type: ValueType::UnsignedInteger(8), role: CarrierRole::Signal, initial_value: None, origin: CarrierArrayDesign::origin(4), count: Some(8) },
        ).expect("a body this builder handed out");
        b.bind_child_carriers(ram, 0, vec![Some(0)]).expect("a body this builder handed out");
        b.bind_child_windows(ram, 0, vec![Some(CarrierWindow { first, length: None })]).expect("a body this builder handed out");
        let top = b.next_instance_id();
        let net = b.net(BuildNetSpec { path: "Ram.mem".into(), value_type: ValueType::UnsignedInteger(8), declared_by: top, initial_value: None, origin: CarrierArrayDesign::origin(4) });
        let spec = |path: &str, body: BodyId, parent: Option<piperine_ir::InstanceId>| InstanceSpec {
            path: path.into(),
            name: path.rsplit('.').next().unwrap_or(path).into(),
            body,
            parent,
            nodes: vec![],
            params: vec![],
            origin: CarrierArrayDesign::origin(1),
        };
        let top = b.instance(spec("Ram", ram, None));
        b.bind_nets(top, vec![net]).unwrap();
        let child_instance = b.instance(spec("Ram.leaf", leaf, Some(top)));
        b.bind_nets(child_instance, vec![net]).unwrap();
        let ir = b.finish(top);
        let broken = ir.check();
        if ok {
            assert_eq!(broken, vec![], "element {first} is inside the array");
        } else {
            assert!(broken.iter().any(|e| e.what.contains("has the window 8..+1 of an array of 8")), "{broken:#?}");
        }
    }
}

#[test]
fn an_element_commit_in_a_loop_is_one_statement() {
    // §12.1.14: a commit in a loop is one statement, however many times the loop runs it; an element commit counts
    // like any other.
    let mut b = IrBuilder::new();
    let body = CarrierArrayDesign::memory(&mut b);
    let (zero, eight) = (CarrierArrayDesign::expression(&mut b, Expression::Integer(0), ValueType::UnsignedInteger(8), 7), CarrierArrayDesign::expression(&mut b, Expression::Integer(8), ValueType::UnsignedInteger(8), 7));
    let (index, five) = (CarrierArrayDesign::expression(&mut b, Expression::Local(0), ValueType::UnsignedInteger(8), 8), CarrierArrayDesign::expression(&mut b, Expression::Integer(5), ValueType::UnsignedInteger(8), 8));
    let commit = b.statement(Statement::Commit { carrier: 0, value: five, after: None, target: Some(CommitTarget { element: Some(index), path: vec![] }) });
    let looped = CarrierArrayDesign::expression(
        &mut b,
        Expression::ForRange { local: 0, low: zero, high: eight, inclusive: false, reverse: false, body: vec![commit] },
        ValueType::Unit,
        7,
    );
    let run = b.statement(Statement::Expression(looped));
    let go = b.event(body, Event { source: EventSource::Settle, guard: None, origin: CarrierArrayDesign::origin(4) }).expect("a body this builder handed out");
    let local = piperine_ir::Local { name: "k".into(), value_type: ValueType::UnsignedInteger(8), mutable: false };
    let reaction = b.reaction(body, piperine_ir::DigitalReaction { on: vec![go], statements: vec![run], locals: vec![local], origin: CarrierArrayDesign::origin(5) }).expect("a body this builder handed out");
    let ir = CarrierArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("en", ValueType::Bool)]);
    assert_eq!(ir.check(), vec![]);
    assert_eq!(ir.body(body).reaction_statements(reaction), vec![commit], "the loop's one commit is one statement");
}
