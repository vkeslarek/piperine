//! `PlanNetlist::circuit`: the IR's instance table as `CircuitBuilder` calls, over whatever supplies
//! the module of each body.

use piperine_abi::raw::RawDeviceType;
use piperine_ir::{BodyId, CarrierRole, TypeConstant, Holder, Ir, NodeRef};
use piperine_solver::device_authoring::{AnalogError, SolverDomain};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, ParamValue, BindPort, Result, TimePointRule};

use crate::BodyPlan;
use crate::array::ArrayPin;
use crate::pin::PinLayout;

/// Who supplies the module of a body: the interpreter, or a compiled library.
pub trait Modules {
    /// The module of `body`; `None` for a body with nothing to run, or an id out of range.
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType>;

    /// The fused unit of domain `domain` of the design's `FusionPlan`; `None` (the default) when this supplier fuses
    /// nothing, as the interpreter does, or past its last unit: the netlist then places the domain's members.
    fn fused(&self, _domain: usize) -> Option<&'static RawDeviceType> {
        None
    }
}

/// The instance table of one design, ready to be bound to the modules of its bodies.
#[derive(Clone, Debug)]
pub struct PlanNetlist<'a> {
    ir: &'a Ir,
    resolution: Option<f64>,
    microsteps: Option<usize>,
    time_point_rule: Option<TimePointRule>,
    session_parameters: Vec<(String, f64)>,
}

impl<'a> PlanNetlist<'a> {
    /// A netlist over the design, with solver defaults and no session parameters.
    pub fn new(ir: &'a Ir) -> PlanNetlist<'a> {
        PlanNetlist { ir, resolution: None, microsteps: None, time_point_rule: None, session_parameters: Vec::new() }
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
    /// is given no value and its pin keeps the default.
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
    /// solver the same way (F-B2).
    ///
    /// Refused by name, as an IR the elaborator never gives: a net whose `init` no carrier of
    /// its declaring instance bound to it holds (dropping it would start the net unknown), and
    /// a `signal` other instances' carriers meet on that its body binds to no child (the
    /// signal's pin is private, so they would never meet).
    pub fn circuit(&self, modules: &impl Modules) -> Result<CircuitInstance> {
        self.refuse_unbound_forms()?;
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
        for (name, value) in &self.session_parameters {
            builder.session_param(name, ParamValue::Real(*value));
        }
        for instance in ir.instances() {
            let body = instance.body();
            let Some(module) = modules.module(body.id()) else { continue };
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
                ports.push(match (instance.net(c), Self::window_of(instance, c)) {
                    (Some(net), Some(window)) => BindPort::Window { net: net.path().to_string(), first: window.first, length: window.length.unwrap_or(1) },
                    (Some(net), None) => BindPort::Net(net.path().to_string()),
                    (None, _) => BindPort::Open,
                });
            }
            // a drive of one element writes a scalar pin bound to that element of the array net (`PlanPins::element_drives`)
            for drive in body.drives().iter().filter(|d| d.element.is_some() && d.after.is_none()) {
                let window = match (instance.net(drive.carrier as usize), drive.element) {
                    (Some(net), Some(first)) => BindPort::Window { net: net.path().to_string(), first, length: 1 },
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
            let mut values: Vec<(&str, ParamValue)> = Vec::new();
            for (param, given) in body.params().iter().zip(instance.params()).filter(|(param, given)| param.default.as_ref() != Some(*given)) {
                let value = match given {
                    TypeConstant::Real(r) => ParamValue::Real(r.get()),
                    TypeConstant::Bool(b) => ParamValue::Bool(*b),
                    // The solver's integer leaf; an `N`-bit value fits its 64 bits.
                    TypeConstant::Integer(v) => ParamValue::Integer(*v as i64),
                    // A composite, a float of a width other than `f64` and an integer wider than 64
                    // bits are exactly the pin's bytes (`PinLayout::bytes_in`).
                    TypeConstant::Aggregate(_) | TypeConstant::FloatBits(_) | TypeConstant::Wide(_) => ParamValue::Bytes(PinLayout::bytes_in(ir, &param.value_type, *given).ok_or_else(|| {
                        AnalogError::simple(SolverDomain::Device, format!("instance `{}`: param `{}` holds a composite constant that is no value of {}", instance.path(), param.name, param.value_type))
                    })?),
                };
                values.push((param.name.as_str(), value));
            }
            builder.device(module, instance.path(), &values, &ports);
        }
        builder.build()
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

    /// The ports of the pins of resolved carrier `c` of `instance` besides its value pin (`PlanPins::resolved`): the drive pin
    /// is bound to the drive net of this instance's drive, and the others pin, when the body calls `others()`, to the
    /// others net of that drive, or to the value net when the instance holds no drive (§5.2.11). A net that records no
    /// resolution leaves both pins open.
    fn resolved_ports(ir: &Ir, instance: piperine_ir::InstanceHandle<'_>, c: usize) -> Vec<BindPort> {
        let reads_others = instance.body().reads_others(c as u32);
        let resolution = instance.net(c).and_then(|net| net.resolution().map(|resolution| (net, resolution)));
        let Some((value, resolution)) = resolution else {
            return if reads_others { vec![BindPort::Open, BindPort::Open] } else { vec![BindPort::Open] };
        };
        let held = resolution.holders.iter().position(|holder| *holder == Some(Holder { instance: instance.id(), carrier: c as u32 }));
        let drive = held.map_or(BindPort::Open, |k| BindPort::Net(ir.net(resolution.drives[k]).path().to_string()));
        let mut ports = vec![drive];
        if reads_others {
            ports.push(match held {
                Some(k) => resolution.others.iter().find(|(drive, _)| *drive as usize == k).map_or(BindPort::Open, |(_, net)| BindPort::Net(ir.net(*net).path().to_string())),
                None => BindPort::Net(value.path().to_string()),
            });
        }
        ports
    }

    /// The window of an array of carriers the parent of `instance` gives carrier `c` of it (an `in` or `out` port),
    /// `None` when it is given the whole net, or `c` is no port the parent binds.
    fn window_of(instance: piperine_ir::InstanceHandle<'_>, c: usize) -> Option<piperine_ir::CarrierWindow> {
        let parent = instance.parent()?;
        let child = parent.children().position(|i| i.id() == instance.id())?;
        let body = instance.body();
        let slot = body.carriers().iter().take(c).filter(|x| matches!(x.role, CarrierRole::In | CarrierRole::Out)).count();
        parent.body().child_windows(child).get(slot).copied().flatten()
    }

    /// The wiring this netlist cannot give the solver, as an error naming it (see `circuit`).
    fn refuse_unbound_forms(&self) -> Result<()> {
        for net in self.ir.nets() {
            let Some(init) = net.initial_value() else { continue };
            let declarer = net.declared_by();
            let carried = declarer.body().carriers().iter().enumerate().any(|(c, carrier)| {
                carrier.initial_value == Some(init) && declarer.net(c).is_some_and(|n| n.path() == net.path())
            });
            if !carried {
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
                if let Some(other) = net.instances().into_iter().find(|i| i.path() != instance.path()) {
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
