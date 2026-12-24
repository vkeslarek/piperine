//! Bind (design `bind`): how a netlist of device instances
//! becomes unknowns, nets and the two plans. One fixture module carries a pin
//! of every role (`PARAM`, `PORT` continuous and discrete, `GLOBAL`, `NAMED`,
//! `PRIVATE`) and the tests read what bind made of it by name and by the
//! plans' own nets.

use piperine_device_fixtures::solver_devices::bind::{BoundValuesProbe, CREATES, CreateCounter};

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::BYTE;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::specification::{ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, Linkage};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_solver::device_authoring::{ParamValue, BindPort, BoundNet};
use piperine_solver::prelude::{AnalogReference, CircuitBuilder, Tolerances};

#[test]
fn pins_bind_by_role() {
    let mut b = CircuitBuilder::new("roles");
    let gnd = b.ground();
    let (n1, n2) = (b.node("n1"), b.node("n2"));
    b.session_param("k", ParamValue::Real(7.0));
    b.device(
        BoundProbe::probe(),
        "x1",
        &[("r", ParamValue::Real(2.0e3))],
        &[BindPort::Node(n1.clone()), BindPort::Node(n2.clone()), BindPort::Net("code".into()), BindPort::Net("o1".into())],
    );
    b.device(
        BoundProbe::probe(),
        "x2",
        &[],
        &[BindPort::Node(n2.clone()), BindPort::Node(gnd), BindPort::Net("code".into()), BindPort::Net("o2".into())],
    );
    let circuit = b.build().expect("bind");
    let bound = circuit.bound();
    let (names, plan) = (&bound.names, bound.digital.plan());

    // PORT pins bind by position: the continuous ones to the nodes, the discrete ones to named nets.
    assert_eq!(names.pins[0].continuous[0], BoundNet::Unknown(n1));
    assert_eq!(names.pins[0].continuous[1], BoundNet::Unknown(n2.clone()));
    assert_eq!(names.pins[1].continuous[0], BoundNet::Unknown(n2));
    assert_eq!(names.pins[1].continuous[1], BoundNet::Ground);
    assert_eq!(names.pins[0].discrete[1], names.pins[1].discrete[1], "ports of one name share a net");
    assert_ne!(names.pins[0].discrete[2], names.pins[1].discrete[2]);

    // The circuit keeps the values each instance was created with, by name, and no others.
    assert_eq!(circuit.given("x1"), Some(&[("r".to_string(), ParamValue::Real(2.0e3))][..]));
    assert_eq!(circuit.given("x2"), Some(&[][..]));
    assert_eq!(circuit.given("x3"), None);

    // A PARAM binds by name to a net seeded with the value given, else the prototype's default.
    let seed = |path: &str| BoundProbe::real(&plan.nets[names.params[&(path.to_string(), "r".to_string())].0 as usize].initial_value);
    assert_eq!(seed("x1"), 2.0e3);
    assert_eq!(seed("x2"), 1.0e3);

    // A GLOBAL binds by constant to one design-wide net, a NAMED one by name.
    assert_eq!(names.pins[0].discrete[3], names.pins[1].discrete[3]);
    let BoundNet::Net(temp) = names.pins[0].discrete[3] else { panic!("temp is a net") };
    assert_eq!(BoundProbe::real(&plan.nets[temp.0 as usize].initial_value), Tolerances::default().temperature);
    let BoundNet::Net(k) = names.pins[0].discrete[4] else { panic!("k is a net") };
    assert_eq!(names.pins[1].discrete[4], BoundNet::Net(k));
    assert_eq!(BoundProbe::real(&plan.nets[k.0 as usize].initial_value), 7.0);

    // A PRIVATE pin is allocated: a branch unknown of its own per instance.
    let (BoundNet::Unknown(i1), BoundNet::Unknown(i2)) = (&names.pins[0].continuous[2], &names.pins[1].continuous[2]) else {
        panic!("i is an unknown");
    };
    assert!(i1.is_branch() && i2.is_branch() && i1 != i2);
}

#[test]
fn a_built_circuit_names_each_node_as_the_builder_did() {
    let mut b = CircuitBuilder::new("names");
    let gnd = b.ground();
    let (top, mid) = (b.node("Top.top"), b.node("Top.mid"));
    b.session_param("k", ParamValue::Real(7.0));
    b.device(BoundProbe::probe(), "x1", &[], &[BindPort::Node(top.clone()), BindPort::Node(mid.clone()), BindPort::Net("c".into()), BindPort::Net("o".into())]);
    b.device(BoundProbe::probe(), "x2", &[], &[BindPort::Node(mid.clone()), BindPort::Node(gnd), BindPort::Net("c".into()), BindPort::Net("o2".into())]);
    let circuit = b.build().expect("bind");
    assert_eq!(circuit.node("Top.top"), Some(&top));
    assert_eq!(circuit.node("Top.mid"), Some(&mid));
    assert_eq!(circuit.node("Top.out"), None);
    let label = |r: &AnalogReference| {
        circuit.nets().into_iter().find(|n| n.analog_variable() == Some(r.variable())).expect("a solved node").label().to_string()
    };
    assert_eq!(label(&top), "v(Top.top)");
    assert_eq!(label(&mid), "v(Top.mid)");
}

#[test]
fn a_named_global_nobody_set_fails_the_bind_naming_it() {
    let mut b = CircuitBuilder::new("named");
    let n1 = b.node("n1");
    b.device(BoundProbe::probe(), "x1", &[], &[BindPort::Node(n1.clone()), BindPort::Node(n1)]);
    let err = b.build().err().expect("a NAMED global with no session value").to_string();
    assert!(err.contains("`k`") && err.contains("x1"), "{err}");
}

#[test]
fn ports_on_one_net_share_one_unknown() {
    let mut b = CircuitBuilder::new("share");
    let (n1, n2) = (b.node("n1"), b.node("n2"));
    b.session_param("k", ParamValue::Real(1.0));
    for path in ["x1", "x2"] {
        b.device(BoundProbe::probe(), path, &[], &[BindPort::Node(n1.clone()), BindPort::Node(n2.clone())]);
    }
    let circuit = b.build().expect("bind");
    let names = &circuit.bound().names;

    let unknown = |inst: usize, pin: usize| -> AnalogReference {
        match &names.pins[inst].continuous[pin] {
            BoundNet::Unknown(r) => r.clone(),
            other => panic!("continuous pin {pin} of instance {inst} is {other:?}"),
        }
    };
    assert_eq!(unknown(0, 0), unknown(1, 0));
    assert_eq!(unknown(0, 1), unknown(1, 1));
    // Each private continuous pin is an unknown of its own, allocated in instance order.
    let (p1, p2) = (unknown(0, 2), unknown(1, 2));
    assert!(p1.is_branch() && p2.is_branch());
    assert_ne!(p1, p2);
    assert!(p1.index() < p2.index());
    assert!(p1.index() > unknown(0, 1).index(), "private pins come after the nodes");
}

#[test]
fn a_pin_abstol_tightens_its_node() {
    let mut b = CircuitBuilder::new("abstol");
    let (n, m) = (b.node("n"), b.node("m"));
    b.session_param("k", ParamValue::Real(1.0));
    // x1: `a` (1e-9) on n, `b` (4e-10) on m.
    b.device(BoundProbe::probe(), "x1", &[], &[BindPort::Node(n.clone()), BindPort::Node(m.clone())]);
    // x3: both pins on o.
    let o = b.node("o");
    b.device(BoundProbe::probe(), "x3", &[], &[BindPort::Node(o.clone()), BindPort::Node(o.clone())]);
    let circuit = b.build().expect("bind");
    let bound = circuit.bound();
    let id = |r: &AnalogReference| match r.variable().as_ref() {
        piperine_solver::device_authoring::AnalogVariable::Node(id) => id.clone(),
        other => panic!("{other:?}"),
    };

    // The smallest abstol of the pins on the node.
    assert_eq!(bound.vntol[&id(&n)], 1.0e-9);
    assert_eq!(bound.vntol[&id(&m)], 4.0e-10);
    assert_eq!(bound.vntol[&id(&o)], 4.0e-10, "a and b on one node: the smaller");

    // It reaches the convergence tests through the per-node override, never loosening one.
    let mut tol = Tolerances::default();
    let mut overrides = std::collections::HashMap::new();
    overrides.insert(id(&n), 1.0e-3);
    overrides.insert(id(&m), 1.0e-12);
    tol.node_vntol_overrides = std::sync::Arc::new(overrides);
    bound.tighten(&mut tol);
    assert_eq!(tol.node_vntol_overrides[&id(&n)], 1.0e-9);
    assert_eq!(tol.node_vntol_overrides[&id(&m)], 1.0e-12);
    assert_eq!(tol.node_vntol_overrides[&id(&o)], 4.0e-10);
}

#[test]
fn a_discrete_net_an_analog_function_reads_is_flagged() {
    let mut b = CircuitBuilder::new("flags");
    let n = b.node("n");
    b.session_param("k", ParamValue::Real(1.0));
    b.device(
        BoundProbe::probe(),
        "x1",
        &[],
        &[BindPort::Node(n.clone()), BindPort::Node(n), BindPort::Net("read".into()), BindPort::Net("unread".into())],
    );
    let circuit = b.build().expect("bind");
    let bound = circuit.bound();
    let nets = &bound.digital.plan().nets;
    let net = |key: &str| &nets[bound.names.nets[key].0 as usize];

    assert!(net("net:read").analog_reads, "an analog function reads `code`");
    assert!(!net("net:unread").analog_reads, "no analog function reads `other`");
    // The parameter and the globals the function reads are the analog side's too.
    assert!(net("global:temperature").analog_reads);
    assert!(net("named:k").analog_reads);
    // Each flagged net has a slot in the analog copy.
    assert_eq!(bound.names.slot_nets.len(), 4, "code, r, temp and k");
}

#[test]
fn a_shared_param_net_feeds_every_instance_bound_to_it() {
    let mut b = CircuitBuilder::new("card");
    let n = b.node("n");
    b.session_param("k", ParamValue::Real(1.0));
    b.param_net("card", ParamValue::Real(5.0e3));
    for path in ["x1", "x2"] {
        b.device(
            BoundProbe::probe(),
            path,
            &[("r", ParamValue::Shared("card".into()))],
            &[BindPort::Node(n.clone()), BindPort::Node(n.clone())],
        );
    }
    b.device(BoundProbe::probe(), "x3", &[("r", ParamValue::Real(9.0e3))], &[BindPort::Node(n.clone()), BindPort::Node(n)]);
    let circuit = b.build().expect("bind");
    let bound = circuit.bound();
    let net = |path: &str| bound.names.params[&(path.to_string(), "r".to_string())];

    assert_eq!(net("x1"), net("x2"), "one net for the model card");
    assert_ne!(net("x1"), net("x3"));
    let nets = &bound.digital.plan().nets;
    assert_eq!(BoundProbe::real(&nets[net("x1").0 as usize].initial_value), 5.0e3);
    assert_eq!(BoundProbe::real(&nets[net("x3").0 as usize].initial_value), 9.0e3);
    assert_eq!(bound.names.slots[&net("x1")], bound.names.slots[&net("x2")], "one analog slot for both");
}

#[test]
fn bind_creates_each_placement_once_for_both_sides() {
    let module = CreateCounter::module();
    let mut b = CircuitBuilder::new("count");
    let n = b.node("n");
    for path in ["x1", "x2", "x3"] {
        b.device(module, path, &[], &[BindPort::Node(n.clone())]);
    }
    let before = CREATES.load(std::sync::atomic::Ordering::SeqCst);
    let circuit = b.build().expect("bind");
    assert_eq!(CREATES.load(std::sync::atomic::Ordering::SeqCst) - before, 3, "creates = placements");
    assert_eq!(circuit.bound().names.instances.len(), 3);
}

#[test]
fn a_window_outside_its_nets_bytes_is_an_error_naming_the_net_and_the_window() {
    // a seed of 2 elements of 2 bytes holds elements 0 and 1: the window of elements 1..3 is outside it, and an empty copy would hide it
    let seed = [1u8, 2, 3, 4];
    let inside = piperine_solver::device_authoring::NameMap::window_bytes("mem", Some((1, 1)), &seed, 2).expect("element 1 is inside");
    assert_eq!(inside, [3, 4]);
    let error = piperine_solver::device_authoring::NameMap::window_bytes("mem", Some((1, 2)), &seed, 2).expect_err("element 2 is outside");
    let text = error.to_string();
    assert!(text.contains("`mem`") && text.contains("1..3") && text.contains("4 bytes"), "{text}");
    // a net with no seed has none to cut
    assert_eq!(piperine_solver::device_authoring::NameMap::window_bytes("mem", Some((1, 2)), &[], 2).expect("no seed, no bytes"), Vec::<u8>::new());
}

/// A probe bound to a net, and the real it reads.
struct BoundProbe;

impl BoundProbe {

    /// The probe helper `probe`.
    fn probe() -> &'static RawDeviceType {
        BoundValuesProbe::module()
    }

    /// The real helper `real`.
    fn real(bytes: &[u8]) -> f64 {
        f64::from_le_bytes(bytes[..8].try_into().expect("8 bytes"))
    }
}

/// Pins that say something of the net they are on, and no code.
/// pins: branch=0 (PRIVATE continuous, potential tolerance 1e-3, flow tolerance 1e-15); port=1 (PORT continuous, flow tolerance 2e-14);
/// silent=0 (PORT BYTE); structural=1 (PORT BYTE, STRUCTURAL, starts at 7); untracked=2 (PORT BYTE, UNTRACKED, starts at 9);
/// relaxed=3 (PORT BYTE, RELAXED_LOOP_ALLOWED)
struct NetPins;

impl NetPins {
    /// The shape of `NetPins`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("branch", Linkage::private()).potential_tolerance(1e-3).flow_tolerance(1e-15));
        builder.continuous_pin(ContinuousPinSpecification::new("port", Linkage::port(0)).flow_tolerance(2e-14));
        let byte = |name, position| DiscretePinSpecification::new(name, &BYTE, Linkage::port(position));
        builder.discrete_pin(byte("silent", 1));
        builder.discrete_pin(byte("structural", 2).flag(DiscretePinFlag::Structural).initial_value(&[7]));
        builder.discrete_pin(byte("untracked", 3).flag(DiscretePinFlag::Untracked).initial_value(&[9]));
        builder.discrete_pin(byte("relaxed", 4).flag(DiscretePinFlag::RelaxedLoopAllowed));
        builder.freeze().expect("the shape of the net pins freezes")
    }

    /// The module of the device.
    fn module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<NetPins>(&MODULE, "net_pins")
    }
}

impl DeviceImplementation for NetPins {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, NetPins::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((NetPins, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

#[test]
fn a_flow_tolerance_tightens_the_branch_unknown_of_its_pin() {
    // ABI §4.1: a branch unknown takes the flow tolerance of its pin and not the potential one; a port on a node takes no flow tolerance, and
    // one left unconnected is on a branch unknown of its own
    let mut b = CircuitBuilder::new("flow tolerance");
    let n = b.node("n");
    b.device(NetPins::module(), "x1", &[], &[BindPort::Node(n)]);
    b.device(NetPins::module(), "x2", &[], &[BindPort::Open]);
    let circuit = b.build().expect("bind");
    let bound = circuit.bound();
    let branch = |instance: usize, pin: usize| match &bound.names.pins[instance].continuous[pin] {
        BoundNet::Unknown(r) => match r.variable().as_ref() {
            piperine_solver::device_authoring::AnalogVariable::Branch(id) => id.clone(),
            other => panic!("pin {pin} of instance {instance} is on {other:?}"),
        },
        other => panic!("pin {pin} of instance {instance} is {other:?}"),
    };
    let (first, second, open) = (branch(0, 0), branch(1, 0), branch(1, 1));
    assert_eq!((bound.branch_abstol[&first], bound.branch_abstol[&second], bound.branch_abstol[&open]), (1e-15, 1e-15, 2e-14));
    assert_eq!(bound.branch_abstol.len(), 3, "the port on a node adds none: {:?}", bound.branch_abstol);
    assert!(bound.vntol.is_empty(), "no node has a tolerance: {:?}", bound.vntol);

    // It reaches the convergence tests through the per-branch override.
    let mut tolerances = Tolerances::default();
    bound.tighten(&mut tolerances);
    assert_eq!((tolerances.branch_abstol_overrides[&first], tolerances.branch_abstol_overrides[&open]), (1e-15, 2e-14));
}

#[test]
fn a_shared_net_has_every_flag_of_its_pins_and_the_first_initial_value() {
    // ABI §4.2: the flags and the initial value describe the net: it has a flag when any of its pins sets it, and takes its initial value from the
    // first pin that has one
    let mut b = CircuitBuilder::new("shared nets");
    let n = b.node("n");
    let net = |name: &str| BindPort::Net(name.into());
    b.device(NetPins::module(), "x1", &[], &[BindPort::Node(n.clone()), net("both"), net("plain"), net("late"), net("both")]);
    b.device(NetPins::module(), "x2", &[], &[BindPort::Node(n), net("quiet"), net("both"), net("both"), net("quiet")]);
    b.device(NetPins::module(), "x3", &[], &[BindPort::Open, net("late"), net("late"), net("quiet"), net("plain")]);
    let circuit = b.build().expect("bind");
    let bound = circuit.bound();
    let read = |name: &str| {
        let spec = &bound.digital.plan().nets[bound.names.nets[&format!("net:{name}")].0 as usize];
        ((spec.quiet, spec.structural, spec.relax, spec.record), spec.initial_value.clone())
    };
    // x1.silent, x1.relaxed, x2.structural (7), x2.untracked (9): one flag of each, from pins of two instances
    assert_eq!(read("both"), ((true, true, true, false), vec![7]), "the first pin has no initial value, the third gives it");
    // x1.structural (7), x3.relaxed
    assert_eq!(read("plain"), ((false, true, true, false), vec![7]));
    // x1.untracked (9), x3.silent, x3.structural (7): the pin that comes first gives the value, not the one of the lower position
    assert_eq!(read("late"), ((true, true, false, false), vec![9]));
    // x2.silent, x2.relaxed, x3.untracked (9)
    assert_eq!(read("quiet"), ((true, false, true, false), vec![9]));
}

#[test]
fn a_port_left_unconnected_has_a_net_of_its_own() {
    // ABI §5.1: said by `BindPort::Open` or by a connection list that ends before the port
    let mut b = CircuitBuilder::new("open ports");
    let n = b.node("n");
    b.device(NetPins::module(), "x1", &[], &[BindPort::Node(n), BindPort::Net("shared".into()), BindPort::Open]);
    b.device(NetPins::module(), "x2", &[], &[BindPort::Open, BindPort::Net("shared".into())]);
    b.device(NetPins::module(), "x3", &[], &[]);
    let circuit = b.build().expect("bind");
    let bound = circuit.bound();
    let pins = &bound.names.pins;
    assert_eq!(pins[0].discrete[0], pins[1].discrete[0], "a port that is connected shares its net");

    let mut own = vec![pins[2].discrete[0].clone()];
    own.extend(pins.iter().flat_map(|pins| pins.discrete[1..].iter().cloned()));
    let mut nets: Vec<u32> = own
        .iter()
        .map(|site| match site {
            BoundNet::Net(id) => id.0,
            other => panic!("an open port is on a net of its own, found {other:?}"),
        })
        .collect();
    nets.sort_unstable();
    nets.dedup();
    assert_eq!(nets.len(), 10, "three ports of each instance and `silent` of x3, no two on one net: {own:?}");
    let BoundNet::Net(connected) = pins[0].discrete[0] else { panic!("`shared` is a net") };
    assert!(!nets.contains(&connected.0), "nor on the net of a port that is connected");
    // the net keeps what its one pin says of it
    let BoundNet::Net(structural) = pins[2].discrete[1] else { panic!("a net") };
    assert_eq!(bound.digital.plan().nets[structural.0 as usize].initial_value, [7]);

    let (BoundNet::Unknown(second), BoundNet::Unknown(third)) = (&pins[1].continuous[1], &pins[2].continuous[1]) else { panic!("an open continuous port is an unknown") };
    assert!(second.is_branch() && third.is_branch() && second != third, "each on a branch unknown of its own");
}
