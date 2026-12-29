//! Scope: the external body of an `extern "cosim"` module (Part III §8.5.7): `ExternalBody` round trips
//! through serde and the printer writes it, and `Ir::check` holds an external body to ports and listed params, refusing
//! behavior, nodes, children and a carrier that is not an `in` or `out` port.

use std::path::PathBuf;

use piperine_ir::{
    BodyId, BodyNode, BodyParam, BodySpec, BuildNetSpec, Carrier, CarrierRole, Child, Event, EventSource, ExternalAbi, ExternalBody, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal,
    NodeRole, TypeConstant, ValueType,
};
use piperine_ir_fixtures::devices::Devices;

/// The external designs every test of this module builds: one `extern "cosim" module Core(..)` placed as the top.
struct ExternalDesign;

impl ExternalDesign {
    const FILE: &'static str = "cosim.msl";

    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: ExternalDesign::FILE.into(), line, column: 1 }
    }

    /// The external record the tests attach: a library under `lib/` and the model `mcu`.
    fn external() -> ExternalBody {
        ExternalBody { abi: ExternalAbi::Cosim, library: PathBuf::from("/designs/lib/libblink.so"), model: Some("mcu".into()), origin: ExternalDesign::origin(1) }
    }

    /// A port carrier `name` of `role`, a `u8` array of `count` with an initial value.
    fn port(name: &str, role: CarrierRole, count: u64, line: u32) -> Carrier {
        Carrier { name: name.into(), value_type: ValueType::UnsignedInteger(8), role, initial_value: Some(TypeConstant::Integer(2)), origin: ExternalDesign::origin(line), count: Some(count) }
    }

    /// The body `Core` with the param `call_cost: f64 = 1e-6`, the `out drive` and `in level` ports and the external record.
    fn core(b: &mut IrBuilder, spec: impl FnOnce(BodySpec) -> BodySpec) -> BodyId {
        let param = BodyParam {
            name: "call_cost".into(),
            value_type: ValueType::F64,
            default: Some(TypeConstant::Real(IrReal::new(1e-6))),
            check: None,
            check_label: None,
            structure: piperine_ir::ParamStructure::Whole,
            source: Default::default(),
            origin: ExternalDesign::origin(2),
        };
        let base = BodySpec {
            name: "Core".into(),
            origin: ExternalDesign::origin(1),
            params: vec![param],
            nodes: vec![],
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![],
        };
        let body = b.body(spec(base));
        b.carrier(body, ExternalDesign::port("drive", CarrierRole::Out, 16, 3)).expect("a body this builder handed out");
        b.carrier(body, ExternalDesign::port("level", CarrierRole::In, 16, 4)).expect("a body this builder handed out");
        b.external(body, ExternalDesign::external()).expect("a body this builder handed out");
        body
    }

    /// The design whose top is the body `body`, with one net per carrier of `carriers` and the instance's params.
    fn design(mut b: IrBuilder, body: BodyId, carriers: &[&str]) -> Ir {
        let top = b.next_instance_id();
        let nets = carriers
            .iter()
            .map(|name| {
                b.net(BuildNetSpec { path: format!("Core.{name}"), value_type: ValueType::UnsignedInteger(8), declared_by: top, initial_value: None, origin: ExternalDesign::origin(3) })
            })
            .collect();
        let id = b.instance(InstanceSpec {
            path: "Core".into(),
            name: "Core".into(),
            body,
            parent: None,
            nodes: vec![],
            params: vec![TypeConstant::Real(IrReal::new(1e-6))],
            origin: ExternalDesign::origin(1),
        });
        b.bind_nets(id, nets).expect("an instance this builder handed out");
        b.finish(id)
    }

    /// The well-formed external design.
    fn well_formed() -> Ir {
        let mut b = IrBuilder::new();
        let body = ExternalDesign::core(&mut b, |spec| spec);
        ExternalDesign::design(b, body, &["drive", "level"])
    }

    /// The findings of `Ir::check` that name the external body.
    fn external_findings(ir: &Ir) -> Vec<String> {
        ir.check().into_iter().filter(|broken| broken.what.contains("external body")).map(|broken| broken.what).collect()
    }
}

#[test]
fn external_body_round_trips_through_print_and_parse() {
    let ir = ExternalDesign::well_formed();
    assert_eq!(ir.check(), vec![], "the well-formed external design checks clean");
    let body = ir.top().body();
    assert_eq!(body.external(), Some(&ExternalDesign::external()), "the body reads back the external record it was given");
    let json = serde_json::to_string(&ir).expect("an Ir serializes");
    let back: Ir = serde_json::from_str(&json).expect("the text of an Ir deserializes");
    assert_eq!(back, ir, "the JSON round trip gives an equal Ir");
    assert_eq!(back.top().body().external(), Some(&ExternalDesign::external()), "the round trip keeps the external record");
    let printed = ir.to_string();
    assert!(printed.contains("  extern \"cosim\" link \"/designs/lib/libblink.so\" model mcu  @cosim.msl:1:1\n"), "the printer writes the extern line:\n{printed}");
    let structural = ir.print_structural();
    assert!(structural.contains("  extern \"cosim\" link \"/designs/lib/libblink.so\" model mcu\n"), "the structural form writes it with no origin:\n{structural}");
    let mut other = IrBuilder::new();
    let plain = ExternalDesign::core(&mut other, |spec| spec);
    other.external(plain, ExternalBody { model: None, ..ExternalDesign::external() }).expect("a body this builder handed out");
    let unnamed = ExternalDesign::design(other, plain, &["drive", "level"]);
    assert_ne!(unnamed.to_string(), printed, "a link with no model prints apart from one with a model");
    assert!(unnamed.to_string().contains("  extern \"cosim\" link \"/designs/lib/libblink.so\"  @cosim.msl:1:1\n"), "a link with no model prints no model");
}

#[test]
fn check_refuses_an_external_body_with_behavior_nodes_or_children() {
    let mut b = IrBuilder::new();
    let electrical = Devices::electrical(&mut b);
    let leaf = b.body(BodySpec { name: "Leaf".into(), origin: ExternalDesign::origin(9), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
    let node = BodyNode { name: "pad".into(), nature: electrical, role: NodeRole::Signal, initial_value: None, origin: ExternalDesign::origin(5) };
    let child = Child { name: "leaf".into(), body: leaf, nodes: vec![], params: vec![], origin: ExternalDesign::origin(6) };
    let body = ExternalDesign::core(&mut b, |spec| BodySpec { nodes: vec![node], analog: Some(vec![]), children: vec![child], ..spec });
    b.event(body, Event { source: EventSource::Changed(1), guard: None, origin: ExternalDesign::origin(7) }).expect("a body this builder handed out");
    b.carrier(body, ExternalDesign::port("state", CarrierRole::Signal, 4, 8)).expect("a body this builder handed out");
    let ir = ExternalDesign::design(b, body, &["drive", "level", "state"]);
    let findings = ExternalDesign::external_findings(&ir);
    assert_eq!(
        findings,
        vec![
            "an external body has an analog block (1): it stands for a foreign device".to_string(),
            "an external body has nodes (1): it stands for a foreign device".to_string(),
            "an external body has children (1): it stands for a foreign device".to_string(),
            "an external body has events (1): it stands for a foreign device".to_string(),
            "carrier state of an external body is not an `in` or `out` port".to_string(),
        ],
        "each forbidden part is named, in the order of the rule"
    );
    let clean = ExternalDesign::well_formed();
    assert!(ExternalDesign::external_findings(&clean).is_empty(), "ports and a listed param alone raise nothing");
    let mut plain = IrBuilder::new();
    let body = plain.body(BodySpec { name: "Plain".into(), origin: ExternalDesign::origin(1), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: Some(vec![]), children: vec![] });
    plain.carrier(body, ExternalDesign::port("state", CarrierRole::Signal, 4, 8)).expect("a body this builder handed out");
    let unmarked = ExternalDesign::design(plain, body, &["state"]);
    assert!(ExternalDesign::external_findings(&unmarked).is_empty(), "a body with no external record is not held to the rule");
}
