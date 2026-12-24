//! Safe circuit assembly: [`CircuitBuilder`] wraps the manual `AnalogNetlist` API
//! and binds the device instances (ABI §8.2, §8.3) into a [`CircuitInstance`].

use std::collections::HashMap;

use piperine_analog_solver::netlist::{AnalogReference, AnalogNetlist, NodeIdentifier};
use crate::circuit::bind::{ArrayDeclaration, Bind, BindInput, DeviceSpec, ParamValue, BindPort, KeptElements};
use crate::circuit::fused::FusedDevice;
use crate::circuit::starts::{StartDeclaration, StartItem};
use crate::circuit::instance::CircuitInstance;
use crate::circuit::ground::GroundName;
use crate::circuit::result::Result;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_digital_solver::landing::TimePointRule;

// ── CircuitBuilder ────────────────────────────────────────────────────────────

/// Safe, discoverable circuit assembly. Wraps the manual `AnalogNetlist` API so
/// hosts never call `AnalogNetlist::connect_node` directly.
///
/// Construction boundary (design §6b): this builder is the one construction
/// path — [`build`](Self::build) is the sole intended caller of
/// [`CircuitInstance::from_netlist`], and `CircuitInstance` grows
/// no ad-hoc constructor beyond it. After construction, re-entry goes through
/// the analysis drivers (e.g. `TransientSolver::with_initial_state`) and the
/// Restamp path (`CircuitInstance::set` + re-run), never through a new
/// constructor.
///
/// ```ignore
/// use piperine_solver::prelude::*;
/// let mut b = CircuitBuilder::new("top");
/// let gnd = b.ground();
/// let vdd = b.node("vdd");
/// b.device(my_module, "x1", &[], &[Port::Node(vdd)]);
/// let circuit = b.build()?;
/// ```
pub struct CircuitBuilder {
    title: String,
    netlist: AnalogNetlist,
    /// name → reference cache (includes "gnd" → ground)
    nodes: HashMap<String, AnalogReference>,
    /// The device instances, bound in [`build`](Self::build).
    devices: Vec<DeviceSpec>,
    arrays: Vec<ArrayDeclaration>,
    shared_params: Vec<(String, ParamValue)>,
    session_params: Vec<(String, ParamValue)>,
    /// What starts at a value no pin gives.
    starts: Vec<StartDeclaration>,
    resolution: f64,
    /// The bound on the microsteps of one instant of the digital engine.
    microsteps: usize,
    /// Which scheduled instants the digital engine's look-ahead lands on.
    time_point_rule: TimePointRule,
    /// monotonically increasing counter for fresh Anonymous node IDs
    next_anon: usize,
    /// The refusals of the node names that spell ground otherwise than `gnd` (S21): [`build`](Self::build) fails with
    /// the first.
    refused_names: Vec<String>,
}

impl CircuitBuilder {
    /// Create an empty builder with the given circuit title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            netlist: AnalogNetlist::new(),
            nodes: HashMap::new(),
            devices: Vec::new(),
            arrays: Vec::new(),
            shared_params: Vec::new(),
            session_params: Vec::new(),
            starts: Vec::new(),
            resolution: piperine_digital_solver::tick::TickResolution::default().seconds_per_tick,
            microsteps: piperine_digital_solver::limits::DigitalLimits::default().max_delta_cycles,
            time_point_rule: TimePointRule::default(),
            next_anon: 0,
            refused_names: Vec::new(),
        }
    }

    /// Ground reference. Idempotent — repeated calls return the same reference.
    pub fn ground(&mut self) -> AnalogReference {
        self.nodes
            .entry("gnd".to_string())
            .or_insert_with(|| self.netlist.connect_node(NodeIdentifier::Gnd))
            .clone()
    }

    /// Named analog node. Same name → same reference (idempotent lookup).
    /// `gnd` (see [`GroundName`]) routes to ground; `GND`, `vss` and `VSS` are refused: [`build`](Self::build)
    /// fails naming `gnd`. The builder only sees resolved names (the full path of a design's node, `Top.vss`, never a
    /// bare `vss`), so a design that declares a node `vss` is never refused here; a host that resolves names itself
    /// refuses an alias only when the design has none (the noise request does).
    pub fn node(&mut self, name: &str) -> AnalogReference {
        if GroundName::names(name) {
            return self.ground();
        }
        if let Some(refusal) = GroundName::refusal(name) {
            self.refused_names.push(refusal);
        }
        if let Some(r) = self.nodes.get(name) {
            return r.clone();
        }
        // NodeIdentifier has no Named variant; use Anonymous with a fresh counter.
        // The name→reference mapping is tracked by the builder's nodes HashMap.
        let id = NodeIdentifier::Anonymous(self.next_anon);
        self.next_anon += 1;
        let r = self.netlist.connect_node(id);
        self.nodes.insert(name.to_string(), r.clone());
        r
    }

    /// Adds an instance of `device_type` at `path`: its `PORT` pins bind by
    /// position to `ports`, its `PARAM` pins by name to `values` (a pin
    /// without one keeps the prototype's default), its `GLOBAL` pins to the
    /// session and its `PRIVATE` pins to nets the solver allocates (ABI §4). Bind runs in [`build`](Self::build).
    pub fn device(
        &mut self,
        device_type: &'static piperine_abi::raw::RawDeviceType,
        path: &str,
        values: &[(&str, ParamValue)],
        ports: &[BindPort],
    ) -> &mut Self {
        self.devices.push(DeviceSpec {
            device_type,
            path: path.to_string(),
            values: values.iter().map(|(n, v)| (n.to_string(), v.clone())).collect(),
            ports: ports.to_vec(),
            fused: None,
        });
        self
    }

    /// Adds the fused unit `unit_type` at `path` (design.md §8.5), its ports bound as `device` binds them: a device that
    /// stands for the members of a domain. `fused` says what it holds: each member net becomes a net of the digital
    /// plan read through its slot of the unit's state, by its own name; each member's param is its port's net, set by
    /// the member's path and the param's name. A `pass_limit` param no value is given for is the microstep bound
    /// [`build`](Self::build) binds with.
    pub fn fused_device(&mut self, unit_type: &'static piperine_abi::raw::RawDeviceType, path: &str, values: &[(&str, ParamValue)], ports: &[BindPort], fused: FusedDevice) -> &mut Self {
        self.device(unit_type, path, values, ports);
        if let Some(spec) = self.devices.last_mut() {
            spec.fused = Some(fused);
        }
        self
    }

    /// An array net `name` of `count` elements: a pin binds to one element or a run of its
    /// elements with [`Port::Window`], an array pin of `count` elements to the whole net with [`Port::Net`]. `init` is
    /// one element's bytes (every element starts there), every element's bytes, or empty for all zero.
    pub fn array_net(&mut self, name: &str, count: u64, init: &[u8]) -> &mut Self {
        self.arrays.push(ArrayDeclaration { name: name.to_string(), count, initial_value: init.to_vec(), kept: Vec::new() });
        self
    }

    /// What elements of the array net `name`, declared before, start at whatever the pins on them say: the `length` ones from
    /// `first` on of the run `(first, length)`, or every one for `None`. `init` is one element's bytes or those of each. Of two
    /// that name an element, the one given first holds.
    pub fn kept_elements(&mut self, name: &str, run: Option<(u64, u64)>, init: &[u8]) -> &mut Self {
        if let Some(array) = self.arrays.iter_mut().find(|array| array.name == name) {
            let (first, length) = run.unwrap_or((0, array.count));
            array.kept.push(KeptElements { first, length, initial_value: init.to_vec() });
        }
        self
    }

    /// A shared param net (a model card, ABI §5.2): every instance whose
    /// `PARAM` is given `ParamValue::Shared(name)` is bound to it.
    /// Kept for a host that names the net of a param (`tests/bind.rs`).
    pub fn param_net(&mut self, name: &str, seed: ParamValue) -> &mut Self {
        self.shared_params.push((name.to_string(), seed));
        self
    }

    /// The host's session parameter `name`, read by a `NAMED` global.
    pub fn session_param(&mut self, name: &str, value: ParamValue) -> &mut Self {
        self.session_params.push((name.to_string(), value));
        self
    }

    /// `item` starts every analysis at the value the param `param` of the instance at `instance` holds then, so a write of the param
    /// moves the start of the next one. A net started whole has no pin that gives it an initial value; [`build`](Self::build)
    /// refuses one that has, a param or a net no pin has and a value of another size.
    pub fn start(&mut self, item: StartItem, instance: &str, param: &str) -> &mut Self {
        self.starts.push(StartDeclaration { item, instance: instance.to_string(), param: param.to_string() });
        self
    }

    /// The session's tick length (the `RESOLUTION` global), seconds.
    pub fn resolution(&mut self, seconds_per_tick: f64) -> &mut Self {
        self.resolution = seconds_per_tick;
        self
    }

    /// The bound on the microsteps of one instant: an instant that needs more fails with `E0501`
    /// naming it. The default is the digital engine's own, 1000.
    pub fn microsteps(&mut self, bound: usize) -> &mut Self {
        self.microsteps = bound;
        self
    }

    /// Which scheduled instants the digital engine lands the analog step on (Part V §17.2 rule 2):
    /// only those something observes (the default) or every one the static reach analysis marks.
    pub fn time_point_rule(&mut self, rule: TimePointRule) -> &mut Self {
        self.time_point_rule = rule;
        self
    }

    /// Freeze: bind the device instances (ABI §8.2, §8.3) into a circuit.
    pub fn build(mut self) -> Result<CircuitInstance> {
        if let Some(refusal) = self.refused_names.first() {
            return Err(AnalogError::simple(SolverDomain::Device, refusal.clone()));
        }
        for spec in &mut self.devices {
            spec.limit_passes(self.microsteps, piperine_digital_solver::tick::TickResolution { seconds_per_tick: self.resolution });
        }
        let temperature = piperine_analog_solver::tolerances::Tolerances::default().temperature;
        let recipe = crate::circuit::bind::Recipe {
            specs: std::mem::take(&mut self.devices),
            arrays: std::mem::take(&mut self.arrays),
            shared: std::mem::take(&mut self.shared_params),
            session: std::mem::take(&mut self.session_params),
            starts: std::mem::take(&mut self.starts),
            resolution: self.resolution,
            microsteps: self.microsteps,
            time_point_rule: self.time_point_rule,
            temperature,
            forceable: Vec::new(),
            run_temperature: None,
        };
        let bound = Bind::run(BindInput {
            specs: recipe.specs.clone(),
            arrays: recipe.arrays.clone(),
            shared: recipe.shared.clone(),
            session: recipe.session.clone(),
            starts: recipe.starts.clone(),
            netlist: &mut self.netlist,
            resolution: recipe.resolution,
            microsteps: recipe.microsteps,
            time_point_rule: recipe.time_point_rule,
            temperature: recipe.temperature,
            forceable: recipe.forceable.clone(),
        })?;
        let ground = self.nodes.get("gnd").cloned();
        let mut node_names: Vec<(String, AnalogReference)> =
            self.nodes.drain().filter(|(_, r)| Some(r) != ground.as_ref()).collect();
        node_names.sort_by(|a, b| a.0.cmp(&b.0));
        let mut instance = CircuitInstance::from_netlist(self.title, self.netlist, bound, recipe);
        instance.node_names = node_names;
        Ok(instance)
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac1_new_builder_is_empty() {
        // AC1: no instances, no nodes, no ground
        let b = CircuitBuilder::new("top");
        assert_eq!(b.devices.len(), 0);
        assert!(b.nodes.is_empty());
    }

    #[test]
    fn ac2_ground_is_idempotent() {
        // AC2: .ground() twice → same reference
        let mut b = CircuitBuilder::new("top");
        let g1 = b.ground();
        let g2 = b.ground();
        assert_eq!(g1, g2);
    }

    #[test]
    fn ac3_node_is_idempotent() {
        // AC3: .node("out") twice → same reference
        let mut b = CircuitBuilder::new("top");
        let r1 = b.node("out");
        let r2 = b.node("out");
        assert_eq!(r1, r2);
    }

    #[test]
    fn ac7_build_without_ground_succeeds() {
        // AC7: .build() without .ground() succeeds (pure digital / resistor-only)
        let b = CircuitBuilder::new("pure_digital");
        let circuit = b.build();
        assert!(circuit.is_ok());
    }

    #[test]
    fn edge_empty_build_succeeds() {
        // Edge: zero instances → valid empty CircuitInstance (no panic)
        let b = CircuitBuilder::new("empty");
        let circuit = b.build().expect("empty build should succeed");
        assert_eq!(circuit.bound().names.instances.len(), 0);
    }

    #[test]
    fn edge_a_ground_alias_is_refused() {
        // Edge: .node("gnd") routes to the ground reference; `GND`, `vss` and `VSS` are refused, naming `gnd` (S21)
        let mut b = CircuitBuilder::new("top");
        let g = b.ground();
        let n = b.node("gnd");
        assert_eq!(g, n);
        for alias in ["GND", "vss", "VSS"] {
            let mut b = CircuitBuilder::new("top");
            b.node(alias);
            let message = b.build().err().expect("a ground alias is refused").to_string();
            assert!(message.contains(alias) && message.contains("`gnd`"), "{message}");
        }
    }
}
