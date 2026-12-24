//! `PlanNetlist::circuit`: the IR's instance table as `CircuitBuilder` calls, over whatever supplies
//! the module of each body, and with `FusionChoice::Units` the module of each fused unit.

use std::collections::BTreeMap;

use piperine_abi::raw::RawDeviceType;
use piperine_ir::{BodyId, CarrierRole, InstanceHandle, InstanceId, IrNetId, TypeConstant, Holder, Ir, NetWindows, NodeRef, StartItem, ValueType};
use piperine_solver::device_authoring::{AnalogError, FusedMemberPlace, SolverDomain};
use piperine_solver::prelude::{StartItem as SolverStart, AnalogReference, CircuitBuilder, CircuitInstance, ParamValue, BindPort, Result, TimePointRule};

use crate::BodyPlan;
use crate::bind_index::BindIndex;
use crate::array::ArrayPin;
use crate::fusion::FusedNet;
use crate::fusion::{FusedUnitPlan, FusionMode, FusionModeRequest, FusionPlan};
use crate::pin::PinLayout;
use crate::placement::FusedPlacement;

/// Whether the netlist places a fused domain as one device (design.md §8.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FusionChoice {
    /// Every instance is its own device: the circuit of a design with no fusion, the oracle of a fused run.
    #[default]
    Members,
    /// Each domain whose unit the supplier has is one device, in the mode the request gives it (design.md §9); its
    /// members are not placed.
    Units(FusionModeRequest),
}

/// Who supplies the module of a body: a compiled library.
pub trait Modules {
    /// The module of `body`; `None` for a body with nothing to run, or an id out of range.
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType>;

    /// The fused unit of domain `domain` of the design's `FusionPlan` in mode `mode`; `None` (the default) when this
    /// supplier fuses nothing, or past its last unit: the netlist then places the domain's
    /// members.
    fn fused(&self, _domain: usize, _mode: FusionMode) -> Option<&'static RawDeviceType> {
        None
    }

    /// The fusion plan the units of `fused` were made from; `None` (the default) when this supplier fuses nothing.
    fn fusion_plan(&self) -> Option<&FusionPlan> {
        None
    }

    /// The plan of the unit of domain `domain` (its shape and the net of each port); `None` (the default) when this
    /// supplier fuses nothing.
    fn fused_unit(&self, _domain: usize) -> Option<&FusedUnitPlan> {
        None
    }
}

/// The elements of array nets that start at what a bundle's field writes, whoever drives them (part II §7 rule 10).
#[derive(Default)]
struct KeptRuns {
    /// By net, each run as its first element and its length.
    runs: BTreeMap<IrNetId, Vec<(u64, u64)>>,
}

impl KeptRuns {
    /// Whether the element `element` of `net` is one of them.
    fn holds(&self, net: IrNetId, element: u64) -> bool {
        self.runs.get(&net).into_iter().flatten().any(|(first, length)| (*first..first.saturating_add(*length)).contains(&element))
    }
}

/// A unit the netlist places: its module and where it stands.
struct PlacedUnit<'a> {
    /// The unit's module.
    module: &'static RawDeviceType,
    /// The domain's index in the fusion plan.
    index: usize,
    /// The domain and its unit.
    placement: FusedPlacement<'a>,
}

/// The instance table of one design, ready to be bound to the modules of its bodies.
#[derive(Clone, Debug)]
pub struct PlanNetlist<'a> {
    ir: &'a Ir,
    resolution: Option<f64>,
    microsteps: Option<usize>,
    time_point_rule: Option<TimePointRule>,
    session_parameters: Vec<(String, f64)>,
    fusion: FusionChoice,
}

impl<'a> PlanNetlist<'a> {
    /// A netlist over the design, with solver defaults and no session parameters.
    pub fn new(ir: &'a Ir) -> PlanNetlist<'a> {
        PlanNetlist { ir, resolution: None, microsteps: None, time_point_rule: None, session_parameters: Vec::new(), fusion: FusionChoice::Members }
    }

    /// This netlist with the fusion choice `fusion`; `FusionChoice::Members` when never given.
    pub fn with_fusion(self, fusion: FusionChoice) -> PlanNetlist<'a> {
        PlanNetlist { fusion, ..self }
    }

    /// This netlist with the session's tick length (the `RESOLUTION` global), in seconds; the
    /// solver's own default (one femtosecond) when never given.
    pub fn with_resolution(self, seconds_per_tick: f64) -> PlanNetlist<'a> {
        PlanNetlist { resolution: Some(seconds_per_tick), ..self }
    }

    /// This netlist with the bound on the microsteps of one instant of the digital engine; the
    /// engine's own default (1000) when never given.
    pub fn with_microsteps(self, bound: usize) -> PlanNetlist<'a> {
        PlanNetlist { microsteps: Some(bound), ..self }
    }

    /// This netlist with the rule that decides which scheduled instants the digital engine lands
    /// the analog step on; the engine's own default (`Observable`) when never given.
    pub fn with_time_point_rule(self, rule: TimePointRule) -> PlanNetlist<'a> {
        PlanNetlist { time_point_rule: Some(rule), ..self }
    }

    /// This netlist with the session's parameters, each handed to the builder as the value of the
    /// `GLOBAL NAMED` pin of that name (`simparam`, §14.4): a pin of a name not given here stays
    /// unknown, which an `OPTIONAL` pin reads as its default.
    pub fn with_session_parameters(self, parameters: &[(String, f64)]) -> PlanNetlist<'a> {
        PlanNetlist { session_parameters: parameters.to_vec(), ..self }
    }

    /// The session parameters this netlist hands to the builder, in the order given.
    pub fn session_parameters(&self) -> &[(String, f64)] {
        &self.session_parameters
    }

    /// The design as a solver circuit: one solver node per design node, in the IR's node order
    /// (so node `i` is `NodeIdentifier::Anonymous(i)`), named by its path to the builder; one
    /// `CircuitBuilder::device` per instance whose body has a module, under the instance's path.
    /// A body node is bound by position to the instance's design node (`NodeRef::Ground` to the
    /// reference). Each param is passed by name, except one that holds its body's default: it
    /// is given no value and its pin keeps the default. An external body's instance is given every
    /// param its body lists, a default included: the device's own default never stands for the MSL one.
    ///
    /// A carrier that is a `PORT` pin of its shape (an `in` or `out` carrier, or a `signal` a
    /// child's carrier port is bound to: `BodyPlan::carrier_is_port`) is bound, after the node
    /// ports and in the body's order, to the design net the instance gives it (`Port::Net`
    /// named by the net's path, so the net is read by that name); a carrier the instance gives
    /// no net is left open, its pin private to the instance. So a parent's `signal` and its
    /// children's ports are one solver net, and the parent's drives and commits reach the
    /// children (part II §5; `ir-rust` F-B1). A carrier's initial value is its pin's
    /// `HAS_INIT`, in the shape: it reaches the solver with the pin, and a net's own `init` is
    /// the initial value of the carrier that declares it, so it reaches the
    /// solver the same way (F-B2). One that starts at a param has none: the circuit starts its net at the param of the instance
    /// (`declare_starts`).
    ///
    /// Refused by name, as an IR the elaborator never gives: a net whose `init` no carrier of
    /// its declaring instance bound to it holds (dropping it would start the net unknown), and
    /// a `signal` other instances' carriers meet on that its body binds to no child (the
    /// signal's pin is private, so they would never meet).
    pub fn circuit(&self, modules: &impl Modules) -> Result<CircuitInstance> {
        let index = BindIndex::of(self.ir);
        self.refuse_unbound_forms(&index)?;
        let windows = NetWindows::of(self.ir);
        let ir = self.ir;
        let mut builder = CircuitBuilder::new(ir.top().path());
        let nodes: Vec<_> = ir.nodes().map(|n| builder.node(n.path())).collect();
        let ground = builder.ground();
        if let Some(seconds) = self.resolution {
            builder.resolution(seconds);
        }
        if let Some(bound) = self.microsteps {
            builder.microsteps(bound);
        }
        if let Some(rule) = self.time_point_rule {
            builder.time_point_rule(rule);
        }
        self.declare_array_nets(&mut builder);
        let kept = self.keep_element_values(&windows, &mut builder);
        for (name, value) in &self.session_parameters {
            builder.session_param(name, ParamValue::Real(*value));
        }
        let units = self.placed_units(modules);
        let unit_of: BTreeMap<InstanceId, usize> = units.iter().enumerate().flat_map(|(k, unit)| unit.placement.members().iter().map(move |member| (*member, k))).collect();
        let detached: BTreeMap<String, String> = units.iter().flat_map(|unit| unit.placement.internal_nets().map(|net| (net.clone(), format!("{}.{net}", FusedPlacement::path(unit.index))))).collect();
        let places = self.member_places(modules, &unit_of, units.len());
        let mut placed = vec![false; units.len()];
        for instance in ir.instances() {
            // a member of a placed unit is not placed; the unit stands where its first member would
            if let Some(&k) = unit_of.get(&instance.id()) {
                if !std::mem::replace(&mut placed[k], true) {
                    let unit = &units[k];
                    builder.fused_device(unit.module, &FusedPlacement::path(unit.index), &[], &unit.placement.ports()?, unit.placement.device(&places)?);
                }
                continue;
            }
            let Some(module) = modules.module(instance.body().id()) else { continue };
            // a port on a unit's internal net is no reader of it (the fusion plan saw none): it is given a net of its own
            let ports = self.instance_ports(instance, (&nodes, &ground), &windows).into_iter().map(|port| match port {
                BindPort::Net(net) if detached.contains_key(&net) => BindPort::Net(detached[&net].clone()),
                port => port,
            });
            let ports: Vec<BindPort> = ports.collect();
            let values = self.instance_values(instance)?;
            builder.device(module, instance.path(), &values, &ports);
        }
        for instance in ir.instances().filter(|instance| unit_of.contains_key(&instance.id()) || modules.module(instance.body().id()).is_some()) {
            self.declare_starts(&mut builder, instance, &nodes, (&windows, &kept));
        }
        builder.build()
    }

    /// Starts each carrier and node of `instance` whose initial value a param of it holds at that param (`CircuitBuilder::start`):
    /// the net it is bound to, the elements of the array net its parent gives it, or its design node among `nodes`. A node bound to
    /// ground starts nothing, nor does a carrier on an element that starts at what a bundle's field writes, whoever drives it (`kept`).
    fn declare_starts(&self, builder: &mut CircuitBuilder, instance: InstanceHandle<'_>, nodes: &[AnalogReference], (windows, kept): (&NetWindows, &KeptRuns)) {
        let body = instance.body();
        for start in body.live_starts() {
            let item = match start.item {
                StartItem::Carrier(carrier) => {
                    let net = FusedNet::of(instance, carrier).path(self.ir);
                    match windows.window(instance, carrier as usize) {
                        Some(window) if instance.net(carrier as usize).is_some_and(|held| kept.holds(held.id(), window.first)) => continue,
                        Some(window) => SolverStart::Elements { net, first: window.first, length: window.length.unwrap_or(1) },
                        None => SolverStart::Net(net),
                    }
                }
                StartItem::Node(node) => match instance.bindings().get(node as usize) {
                    Some(NodeRef::Node(id)) => SolverStart::Node(nodes[id.index()].clone()),
                    Some(NodeRef::Ground) | None => continue,
                },
            };
            builder.start(item, instance.path(), &body.params()[start.param as usize].name);
        }
    }

    /// Where each member of the `units` placed units stands among the devices when nothing is fused: the netlist
    /// places a unit where its first member would stand, so a device between two members comes after members it
    /// precedes one by one. The walk is the one `circuit` places the devices by.
    fn member_places(&self, modules: &impl Modules, unit_of: &BTreeMap<InstanceId, usize>, units: usize) -> BTreeMap<InstanceId, FusedMemberPlace> {
        let mut places = BTreeMap::new();
        let mut positions: Vec<Option<u32>> = vec![None; units];
        let (mut devices, mut order) = (0u32, 0u32);
        for instance in self.ir.instances() {
            let Some(&k) = unit_of.get(&instance.id()) else {
                devices += u32::from(modules.module(instance.body().id()).is_some());
                continue;
            };
            let position = match positions[k] {
                Some(position) => position,
                None => {
                    devices += 1;
                    *positions[k].insert(devices - 1)
                }
            };
            places.insert(instance.id(), FusedMemberPlace { passed: devices - position - 1, order });
            order += 1;
        }
        places
    }

    /// The units this netlist places: none for `FusionChoice::Members`; for `FusionChoice::Units`, each domain of the
    /// supplier's fusion plan whose module, in the mode the request gives the domain, and unit plan it supplies (a
    /// domain with no module is placed as its members).
    fn placed_units<'m>(&self, modules: &'m impl Modules) -> Vec<PlacedUnit<'m>>
    where
        'a: 'm,
    {
        let FusionChoice::Units(request) = self.fusion else { return Vec::new() };
        let Some(plan) = modules.fusion_plan() else { return Vec::new() };
        let mut units = Vec::new();
        for ((index, domain), mode) in plan.domains.iter().enumerate().zip(plan.modes(request)) {
            let (Some(module), Some(unit)) = (modules.fused(index, mode), modules.fused_unit(index)) else { continue };
            units.push(PlacedUnit { module, index, placement: FusedPlacement::new(self.ir, domain, unit, &plan.usage) });
        }
        units
    }

    /// The ports of `instance`: its nodes by position (`ground` for the reference), then each carrier that is a port,
    /// each element drive's window and each resolved carrier's drive and others pins.
    fn instance_ports(&self, instance: InstanceHandle<'_>, (nodes, ground): (&[AnalogReference], &AnalogReference), windows: &NetWindows) -> Vec<BindPort> {
        let body = instance.body();
        let mut ports: Vec<BindPort> = instance
            .bindings()
            .iter()
            .map(|r| match r {
                NodeRef::Node(id) => BindPort::Node(nodes[id.index()].clone()),
                NodeRef::Ground => BindPort::Node(ground.clone()),
            })
            .collect();
        for c in 0..body.carriers().len() {
            if !BodyPlan::carrier_is_port(body, c as u32) {
                continue;
            }
            ports.push(match (instance.net(c), windows.window(instance, c)) {
                (Some(net), Some(window)) => BindPort::Window { net: net.path().to_string(), first: window.first, length: window.length.unwrap_or(1) },
                (Some(net), None) => BindPort::Net(net.path().to_string()),
                (None, _) => BindPort::Open,
            });
        }
        // a drive of one element writes a scalar pin bound to that element of the array net (`PlanPins::element_drives`)
        for drive in body.drives().iter().filter(|d| d.element.is_some() && d.after.is_none()) {
            let window = match (instance.net(drive.carrier as usize), drive.element) {
                (Some(net), Some(element)) => {
                    // the element counts from the first one the parent gives the carrier
                    let first = windows.element(instance, drive.carrier as usize, element).first;
                    BindPort::Window { net: net.path().to_string(), first, length: 1 }
                }
                _ => BindPort::Open,
            };
            ports.push(window);
        }
        // a resolved carrier's drive pin, then its others pin when the body calls `others()`, in carrier order
        for (c, carrier) in body.carriers().iter().enumerate() {
            if matches!(carrier.role, CarrierRole::Resolved { .. }) {
                ports.extend(Self::resolved_ports(self.ir, instance, c));
            }
        }
        ports
    }

    /// The value of each param of `instance` that does not hold its body's default, by name; of every param, for an
    /// instance of an external body.
    fn instance_values(&self, instance: InstanceHandle<'a>) -> Result<Vec<(&'a str, ParamValue)>> {
        let body = instance.body();
        let every = body.external().is_some();
        let mut values: Vec<(&'a str, ParamValue)> = Vec::new();
        for (param, given) in body.params().iter().zip(instance.params()).filter(|(param, given)| every || param.default.as_ref() != Some(*given)) {
            let value = match given {
                // a `str` param's `TEXT_INDEX` leaf is no integer leaf: its index is written as the pin's own bytes; so are the levels
                // of a struct or an enum whose `Repr` the author wrote
                TypeConstant::Integer(_) if matches!(param.value_type, ValueType::Text | ValueType::Struct(_) | ValueType::Enum(_)) => ParamValue::Bytes(PinLayout::bytes_in(self.ir, &param.value_type, *given).ok_or_else(|| {
                    AnalogError::simple(SolverDomain::Device, format!("instance `{}`: param `{}` holds a constant that is no value of {}", instance.path(), param.name, param.value_type))
                })?),
                TypeConstant::Real(r) => ParamValue::Real(r.get()),
                TypeConstant::Bool(b) => ParamValue::Bool(*b),
                // The solver's integer leaf; an `N`-bit value fits its 64 bits.
                TypeConstant::Integer(v) => ParamValue::Integer(*v as i64),
                // A composite, a float of a width other than `f64` and an integer wider than 64
                // bits are exactly the pin's bytes (`PinLayout::bytes_in`).
                TypeConstant::Aggregate(_) | TypeConstant::FloatBits(_) | TypeConstant::Wide(_) => ParamValue::Bytes(PinLayout::bytes_in(self.ir, &param.value_type, *given).ok_or_else(|| {
                    AnalogError::simple(SolverDomain::Device, format!("instance `{}`: param `{}` holds a composite constant that is no value of {}", instance.path(), param.name, param.value_type))
                })?),
            };
            values.push((param.name.as_str(), value));
        }
        Ok(values)
    }

    /// Declares, for every array carrier a design net is declared for, the array net of that name with its element
    /// count and initial value (`CircuitBuilder::array_net`), so the pins and windows bound to it find it.
    fn declare_array_nets(&self, builder: &mut CircuitBuilder) {
        for instance in self.ir.instances() {
            for (c, carrier) in instance.body().carriers().iter().enumerate() {
                let Some(count) = carrier.count else { continue };
                let Some(net) = instance.net(c).filter(|n| n.declared_by().id() == instance.id()) else { continue };
                let init = carrier.initial_value.and_then(|value| ArrayPin::initial_value(self.ir, carrier, value)).unwrap_or_default();
                builder.array_net(net.path(), count, &init);
            }
        }
    }

    /// Declares what the elements of an array net start at whoever drives them: those of each carrier, in instance order, whose
    /// initial value a bundle's field writes (`Body::keeps_initial_value`, part II §7 rule 10). Gives the runs.
    fn keep_element_values(&self, windows: &NetWindows, builder: &mut CircuitBuilder) -> KeptRuns {
        let mut kept = KeptRuns::default();
        for instance in self.ir.instances() {
            let body = instance.body();
            for (c, carrier) in body.carriers().iter().enumerate().filter(|(c, _)| body.keeps_initial_value(*c as u32)) {
                let Some(net) = instance.net(c).filter(|net| windows.is_array(net.id())) else { continue };
                let Some(value) = carrier.initial_value else { continue };
                let bytes = ArrayPin::initial_value(self.ir, carrier, value).or_else(|| PinLayout::bytes_in(self.ir, &carrier.value_type, value));
                let run = windows.window(instance, c).map(|window| (window.first, window.length.unwrap_or(1)));
                kept.runs.entry(net.id()).or_default().push(run.unwrap_or((0, u64::MAX)));
                builder.kept_elements(net.path(), run, &bytes.unwrap_or_default());
            }
        }
        kept
    }

    /// The ports of the pins of resolved carrier `c` of `instance` besides its value pin (`PlanPins::resolved`): the drive pin
    /// is bound to the drive net of this instance's drive, and the others pin, when the body calls `others()`, to the
    /// others net of that drive, or to the value net when the instance holds no drive (§5.2.11). A net that records no
    /// resolution leaves both pins open.
    fn resolved_ports(ir: &Ir, instance: piperine_ir::InstanceHandle<'_>, c: usize) -> Vec<BindPort> {
        let reads_others = BodyPlan::reads_others(instance.body(), c as u32);
        // a carrier the body only reads has no driven type and no drive pin (`PlanPins::resolved`)
        let drives = matches!(instance.body().carriers()[c].role, CarrierRole::Resolved { driven: Some(_), .. });
        let resolution = instance.net(c).and_then(|net| net.resolution().map(|resolution| (net, resolution)));
        let Some((value, resolution)) = resolution else {
            return std::iter::repeat_n(BindPort::Open, usize::from(drives) + usize::from(reads_others)).collect();
        };
        let held = resolution.holders.iter().position(|holder| *holder == Some(Holder { instance: instance.id(), carrier: c as u32 }));
        let drive = held.map_or(BindPort::Open, |k| BindPort::Net(ir.net(resolution.drives[k]).path().to_string()));
        let mut ports: Vec<BindPort> = drives.then_some(drive).into_iter().collect();
        if reads_others {
            ports.push(match held {
                Some(k) => resolution.others.iter().find(|(drive, _)| *drive as usize == k).map_or(BindPort::Open, |(_, net)| BindPort::Net(ir.net(*net).path().to_string())),
                None => BindPort::Net(value.path().to_string()),
            });
        }
        ports
    }

    /// The wiring this netlist cannot give the solver, as an error naming it (see `circuit`).
    fn refuse_unbound_forms(&self, index: &BindIndex) -> Result<()> {
        for net in self.ir.nets() {
            if net.initial_value().is_none() {
                continue;
            }
            let declarer = net.declared_by();
            if !index.carries_initial_value(net.id()) {
                return Err(AnalogError::simple(
                    SolverDomain::Digital,
                    format!(
                        "{}: the net `{}` has an initial value that no carrier of `{}` bound to it holds; \
                         a net's `init` reaches the solver as the initial value of the carrier that declares it",
                        net.origin(),
                        net.path(),
                        declarer.path()
                    ),
                ));
            }
        }
        for instance in self.ir.instances() {
            let body = instance.body();
            for (c, carrier) in body.carriers().iter().enumerate() {
                if BodyPlan::carrier_is_port(body, c as u32) {
                    continue;
                }
                let Some(net) = instance.net(c) else { continue };
                if let Some(other) = index.other_instance(net.id(), instance.id()).map(|other| self.ir.instance(other)) {
                    return Err(AnalogError::simple(
                        SolverDomain::Digital,
                        format!(
                            "{}: the signal `{}` of `{}` is the net `{}` that `{}` meets it on, but body `{}` binds it \
                             to no child (its placements record no carrier binding)",
                            carrier.origin,
                            carrier.name,
                            instance.path(),
                            net.path(),
                            other.path(),
                            body.name()
                        ),
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BodySpec, InstanceSpec, IrBuilder, IrOrigin};

    use super::*;

    /// No body has a module: the circuit is the design's empty top.
    struct Nothing;

    impl Modules for Nothing {
        fn module(&self, _: BodyId) -> Option<&'static RawDeviceType> {
            None
        }
    }

    /// An empty design the netlist tests place instances in.
    struct EmptyDesign;

    impl EmptyDesign {
        fn empty_design() -> Ir {
            let origin = || IrOrigin { file: "netlist.rs".into(), line: 1, column: 1 };
            let mut b = IrBuilder::new();
            let body = b.body(BodySpec {
                name: "Top".into(),
                origin: origin(),
                params: Vec::new(),
                nodes: Vec::new(),
                branches: Vec::new(),
                limits: Vec::new(),
                stimuli: Vec::new(),
                locals: Vec::new(),
                analog: None,
                children: Vec::new(),
            });
            let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: Vec::new(), params: Vec::new(), origin: origin() });
            b.finish(top)
        }
    }

    #[test]
    fn with_microsteps_reaches_the_builder() {
        // HII-02 AC 7: the bound a netlist carries is the bound the circuit binds the digital
        // engine with; a netlist that was never given one keeps the engine's 1000
        let ir = EmptyDesign::empty_design();
        let given = PlanNetlist::new(&ir).with_microsteps(7).circuit(&Nothing).expect("binds");
        assert_eq!(given.bound().microsteps, 7);
        let default = PlanNetlist::new(&ir).circuit(&Nothing).expect("binds");
        assert_eq!(default.bound().microsteps, 1000);
    }

    #[test]
    fn with_time_point_rule_reaches_the_digital_engine() {
        // the rule a netlist carries is the rule the engine binds with; the default is Observable
        let ir = EmptyDesign::empty_design();
        let given = PlanNetlist::new(&ir).with_time_point_rule(TimePointRule::Declared).circuit(&Nothing).expect("binds");
        assert_eq!(given.bound().digital.time_point_rule(), TimePointRule::Declared);
        let default = PlanNetlist::new(&ir).circuit(&Nothing).expect("binds");
        assert_eq!(default.bound().digital.time_point_rule(), TimePointRule::Observable);
    }
}
