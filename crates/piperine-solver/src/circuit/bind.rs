//! Bind (ABI §4, §8.2, §8.3; design `bind`): turns a netlist of device instances
//! into the two plans. Each instance's `PORT` pins are bound by position, its
//! `PARAM` pins by name to a net seeded with the value given or the pin's
//! default, its `GLOBAL` pins by constant (or by name for `NAMED`) to one
//! design-wide net, and its `PRIVATE` pins to nets and unknowns the solver
//! allocates. The analog half is an [`AnalogPlan`] over an [`Assembly`], the
//! discrete half a [`DigitalPlan`] over a [`EngineDigital`] engine.
//!
//! The solver creates each placement once; the analog and the digital side
//! hold shares of the one instance.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::function_kind::FunctionKind;
use piperine_abi::raw::{RawDeviceType, RawShape, ShapeLayout, leaf};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};
use piperine_abi::shape::specification::{Aspect, DiscretePinFlag, LinkageKind, TermEnd, TermSpecification, ToleranceSource, TypedWrite};
use piperine_abi::shape::view::ShapeView;

use crate::circuit::bind_pins::{BindPin, BindPinTable, BindShapePins};
use crate::circuit::forceable::{BoundForce, ForceableNode};
use crate::circuit::fused::{FusedDevice, FusedStateNets, SliceLayout};
use crate::circuit::param_net::ParamNets;
use piperine_analog_solver::device::{SolveEnvironment, AnalogBinding, AnalogInstance, AnalogPlan, Assembly, ForceRow};
use piperine_analog_solver::error::{AnalogError, RunCode, RunError, SolverDomain};
use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, BranchIdentifier, AnalogNetlist, NodeIdentifier};
use piperine_analog_solver::tolerances::Tolerances;
use piperine_digital_solver::shared_bytes::{EqualBytes, SharedBytes};
use piperine_digital_solver::array::{ArrayInitialValue, ElementRunInitialValue};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::engine::{EngineDigital, EngineShadow};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::pin_tables::{PinPlace, PinTables};
use piperine_digital_solver::param_block::{BlockShape, ParamBlocks};
use piperine_digital_solver::change_measure::ChangeMeasure;
use piperine_digital_solver::plan::{DigitalBinding, DigitalPlan, DigitalInstancePlan, OutputPins};
use piperine_digital_solver::tick::{DigitalTick, Due, TickResolution};
use piperine_digital_solver::limits::DigitalLimits;

use crate::circuit::result::Result;
use crate::protocol::{AnalogCopySlot, EventNetId, SampleIndex, AcceptedSolution, SideObservation, ObservationKind};

/// What a netlist hands to one `PORT` pin.
#[derive(Clone, Debug, PartialEq)]
pub enum BindPort {
    /// A continuous pin on this analog node.
    Node(AnalogReference),
    /// A discrete or event pin on the design-wide net of this name.
    Net(NetName),
    /// Nothing: the pin is private (an `OPTIONAL` pin reads as zero bytes).
    Open,
    /// A discrete pin on `length` consecutive elements of the array net `net` from `first`: a scalar pin takes one
    /// element (`length` 1), an array pin of `length` elements takes that run.
    Window {
        /// Name of the design-wide array net.
        net: NetName,
        /// Index of the first selected element.
        first: u64,
        /// Number of consecutive elements selected.
        length: u64,
    },
}

/// An array net the builder declared: `count` elements, each starting at `init` (one element's bytes, every
/// element's bytes, or none for all zero).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ArrayDeclaration {
    pub name: String,
    pub count: u64,
    pub initial_value: Vec<u8>,
    /// What runs of its elements start at whatever the pins on them say, the one that holds first.
    pub kept: Vec<KeptElements>,
}

/// A run of elements of an array net that starts at a value of its own whatever the pins on it say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeptElements {
    /// The first element.
    pub first: u64,
    /// How many elements the run holds.
    pub length: u64,
    /// One element's bytes, which each starts at, or those of each.
    pub initial_value: Vec<u8>,
}

/// The name of a design-wide discrete or event net.
pub type NetName = String;

/// A value given for a `PARAM` pin, encoded in the pin's layout at bind.
#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    /// The pin's first field, an `F64` (or `F32`).
    Real(f64),
    /// The pin's first field, an integer leaf.
    Integer(i64),
    /// The pin's first field, a `BOOL` or `U8` leaf.
    Bool(bool),
    /// Exactly the pin's bytes.
    Bytes(Vec<u8>),
}

impl ParamValue {
    /// The bytes of the value in `layout` (P3: the bytes of its type and nothing else).
    pub(crate) fn encode(&self, layout: &ShapeLayout) -> std::result::Result<Vec<u8>, String> {
        let value = self;
        if let ParamValue::Bytes(b) = value {
            return if b.len() == layout.size as usize {
                Ok(b.clone())
            } else {
                Err(format!("{} bytes given for a layout of {}", b.len(), layout.size))
            };
        }
        let field = layout.fields.iter().next().ok_or("a layout with no field takes no value")?;
        let mut bytes = vec![0u8; layout.size as usize];
        let at = field.offset as usize;
        let put = |bytes: &mut [u8], b: &[u8]| -> std::result::Result<(), String> {
            bytes.get_mut(at..at + b.len()).ok_or("the layout is too small for the value")?.copy_from_slice(b);
            Ok(())
        };
        match (value, field.leaf) {
            (ParamValue::Real(v), leaf::F64) => put(&mut bytes, &v.to_le_bytes())?,
            (ParamValue::Real(v), leaf::F32) => put(&mut bytes, &(*v as f32).to_le_bytes())?,
            (ParamValue::Bool(v), leaf::BOOL | leaf::U8) => put(&mut bytes, &[u8::from(*v)])?,
            (ParamValue::Integer(v), l) => {
                let le = |n: usize| -> std::result::Result<Vec<u8>, String> {
                    let full = v.to_le_bytes();
                    let fits = match n {
                        1 => i8::try_from(*v).is_ok() || u8::try_from(*v).is_ok(),
                        2 => i16::try_from(*v).is_ok() || u16::try_from(*v).is_ok(),
                        4 => i32::try_from(*v).is_ok() || u32::try_from(*v).is_ok(),
                        _ => true,
                    };
                    if fits { Ok(full[..n].to_vec()) } else { Err(format!("{v} does not fit {n} bytes")) }
                };
                let n = match l {
                    leaf::U8 | leaf::I8 => 1,
                    leaf::U16 | leaf::I16 => 2,
                    leaf::U32 | leaf::I32 => 4,
                    leaf::U64 | leaf::I64 => 8,
                    _ => return Err("an integer needs an integer leaf".into()),
                };
                put(&mut bytes, &le(n)?)?;
            }
            _ => return Err("the value does not fit the first field of the layout".into()),
        }
        Ok(bytes)
    }

    /// The bytes of the value the session gave in the layout of a `SESSION_PARAMETER` pin: [`encode`](Self::encode),
    /// and a second field of leaf `BOOL`, where the layout has one, set to 1 (ABI §5.3). The fields are read by position;
    /// on a pin of another linkage a second field is an ordinary one.
    pub(crate) fn encode_session(&self, layout: &ShapeLayout) -> std::result::Result<Vec<u8>, String> {
        let mut bytes = self.encode(layout)?;
        let flag = layout.fields.iter().nth(1).filter(|field| field.leaf == leaf::BOOL);
        if let Some(byte) = flag.filter(|_| !matches!(self, ParamValue::Bytes(_))).and_then(|flag| bytes.get_mut(flag.offset as usize)) {
            *byte = 1;
        }
        Ok(bytes)
    }
}

/// One instance as the builder collects it.
#[derive(Clone, Debug)]
pub(crate) struct DeviceSpec {
    /// The device type the instance is created from.
    pub device_type: &'static RawDeviceType,
    pub path: String,
    pub values: Vec<(String, ParamValue)>,
    pub ports: Vec<BindPort>,
    /// What the instance stands for when it is a fused unit.
    pub fused: Option<FusedDevice>,
}

impl DeviceSpec {
    /// The name of the param that bounds the passes of one call of a fused unit.
    pub(crate) const PASS_LIMIT: &'static str = "pass_limit";

    /// Gives a fused unit that has a `pass_limit` param and no value for it the bound on the microsteps of one instant,
    /// so a call of the unit stops where the engine's microsteps would (design.md §8.4). A unit whose inputs are
    /// committed with a delay that is no tick of `resolution` is given 1: such a commit lands at the next microstep
    /// (part V §15 T3), inside the instant, so each later pass runs at its own microstep, on the inputs of that
    /// microstep.
    pub(crate) fn limit_passes(&mut self, microsteps: usize, resolution: TickResolution) {
        let given = self.values.iter().any(|(name, _)| name == Self::PASS_LIMIT);
        let declared = BindShapePins::of(self.device_type.default_shape()).is_ok_and(|pins| pins.parameter(Self::PASS_LIMIT).is_some());
        let Some(fused) = &self.fused else { return };
        if declared && !given {
            let within_an_instant = fused.least_delay.is_some_and(|delay| matches!(resolution.due(DigitalTick(0), delay), Ok(Due::NextMicrostep)));
            let passes = if within_an_instant { 1 } else { microsteps as i64 };
            self.values.push((Self::PASS_LIMIT.to_string(), ParamValue::Integer(passes)));
        }
    }
}

/// What the owner bound one pin to.
#[derive(Clone, Debug, PartialEq)]
pub enum BoundNet {
    /// A continuous pin on this unknown.
    Unknown(AnalogReference),
    /// A continuous pin on the reference node.
    Ground,
    /// A discrete or event pin on this net.
    Net(DigitalNetId),
    /// A scalar discrete pin on one element of an array net.
    ArrayElement {
        /// Identifier of the array net.
        net: DigitalNetId,
        /// Index of the bound element.
        element: u64,
    },
    /// An array pin on a run of elements of an array net.
    ArrayWindow {
        /// Identifier of the array net.
        net: DigitalNetId,
        /// Index of the first bound element.
        first: u64,
        /// Number of consecutive bound elements.
        length: u64,
    },
    /// A param in its instance's param net: the pin's bytes from `offset`, of a net of `size` bytes.
    Field {
        /// The param net.
        net: DigitalNetId,
        /// The first byte of the param.
        offset: u32,
        /// The bytes of the whole net.
        size: u32,
    },
    /// Nothing (an unbound `OPTIONAL` pin).
    Absent,
}

/// What names a design-wide net: each kind has its own namespace.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NetKey {
    /// A net of the design, by the name its ports give.
    Wire(String),
    /// A record stream's net, the stream's alone.
    RecordStream(String),
    /// The session parameter a `NAMED` global reads, by its name.
    Session(String),
    /// The one net of a global constant of the session.
    Global(LinkageKind),
}

/// Where each thing of the design is, by name.
#[derive(Clone, Debug, Default)]
pub struct NameMap {
    /// Instance paths, in the order the plans hold them.
    pub instances: Vec<String>,
    /// `[instance]`: the site of each pin, by table.
    pub pins: Vec<PinTables<BoundNet>>,
    /// `[instance]`: each pin's name in its module's shape, by table.
    pub pin_names: Vec<PinTables<String>>,
    /// The design-wide nets (of named ports, record streams and globals).
    pub nets: HashMap<NetKey, DigitalNetId>,
    /// The net of `(instance path, PARAM pin name)`, for a param with a net of its own.
    pub params: HashMap<(String, String), DigitalNetId>,
    /// The param nets of the instances: every other param.
    pub blocks: Arc<ParamBlocks>,
    /// Discrete slot of the analog copy, by net.
    pub slots: HashMap<DigitalNetId, u32>,
    /// The net behind each analog slot.
    pub slot_nets: Vec<DigitalNetId>,
    /// The elements of its array net each analog slot holds, `(first, length)`; `None` for a slot that holds a whole net.
    pub slot_windows: Vec<Option<(u32, u32)>>,
    /// Discrete slot of the analog copy of the window `(first, length)` of an array net.
    pub window_slots: HashMap<(DigitalNetId, u32, u32), u32>,
    /// The nodes the host may hold at a voltage: their unknowns and their nets are the last of the design.
    pub forces: Vec<BoundForce>,
    /// The name each node was declared with.
    pub nodes: HashMap<NodeIdentifier, String>,
    /// The name of each node's unknown: what names one no pin holds.
    pub node_unknowns: HashMap<usize, String>,
    /// The unknowns that are the temperature of a thermal node: those a pin in kelvin stands on.
    pub thermal_unknowns: HashSet<usize>,
    /// The name of each unknown that is the output of a term (ABI §6.1.3), which no pin holds.
    pub definitions: HashMap<usize, String>,
}

impl NameMap {
    /// The unit of a temperature (`std`'s `Thermal` nature).
    const KELVIN: &'static str = "K";

    /// What a singular solve adds when every unknown it could not determine is a temperature: such a node has heat that
    /// goes in or out and nothing that says at what temperature.
    const NO_THERMAL_REFERENCE: &'static str = "; the thermal net has no reference, so nothing fixes its temperature: join it \
        to `gnd` through a thermal resistance (`pwr(t) +> temp(t) / rth;`) or fix a temperature on it (`temp(t) +> 25.0;`)";

    /// The id of param `name` of the instance at `path`: its net, or its place in the instance's param net.
    pub fn param(&self, path: &str, name: &str) -> Option<DigitalNetId> {
        self.params.get(&(path.to_string(), name.to_string())).copied().or_else(|| self.blocks.find(path, name))
    }

    /// The names of the params of the instance at `path`, sorted.
    pub fn param_names(&self, path: &str) -> Vec<&str> {
        let mut names: Vec<&str> = self.params.keys().filter(|(holder, _)| holder == path).map(|(_, name)| name.as_str()).collect();
        names.extend(self.blocks.of_path(path).into_iter().flat_map(|block| block.shape.fields().iter().map(|field| field.name.as_str())));
        names.sort_unstable();
        names
    }

    /// The instance path and name of the param `id` names, when it names one.
    pub fn param_holder(&self, id: DigitalNetId) -> Option<(String, String)> {
        match self.blocks.param(id) {
            Some(place) => Some((place.block.path.clone(), place.field.name.clone())),
            None => self.params.iter().find(|(_, held)| **held == id).map(|(holder, _)| holder.clone()),
        }
    }

    /// The net of an instance's event pin (a `CROSS` watch's), as bind placed it.
    pub(crate) fn event_net(&self, instance: usize, pin: EventPinIndex) -> Result<EventNetId> {
        match self.pins.get(instance).and_then(|p| p.get(PinPlace::Event(pin))) {
            Some(BoundNet::Net(n)) => Ok(EventNetId(n.0)),
            _ => Err(AnalogError::simple(
                SolverDomain::Device,
                format!("instance `{}`: crossing event pin {} is bound to no net", self.instances[instance], pin.position()),
            )),
        }
    }

    /// The slot of `net` (the whole net, or a window of an array net) and its bytes within the net's own, created on first use.
    fn slot_of(&mut self, net: DigitalNetId, window: Option<(u32, u32)>) -> AnalogCopySlot {
        let slot = match window {
            None => self.slots.get(&net).copied(),
            Some((first, length)) => self.window_slots.get(&(net, first, length)).copied(),
        };
        if let Some(slot) = slot {
            return AnalogCopySlot(slot);
        }
        let slot = self.slot_nets.len() as u32;
        self.slot_nets.push(net);
        self.slot_windows.push(window);
        match window {
            None => self.slots.insert(net, slot),
            Some((first, length)) => self.window_slots.insert((net, first, length), slot),
        };
        AnalogCopySlot(slot)
    }

    /// The bytes slot `slot` holds of `net_bytes`, the bytes of its whole net (`size` bytes an element) as the seed gives them. `net` names
    /// the net in the error of a window that falls outside them.
    pub fn slot_bytes(&self, slot: u32, net: &str, net_bytes: &[u8], size: u32) -> Result<Vec<u8>> {
        Self::window_bytes(net, self.slot_windows[slot as usize], net_bytes, size)
    }

    /// The bytes slot `slot` starts with, `spec` being its net: what its elements start at when some of an array net's start
    /// at bytes of their own, else the net's seed (`slot_bytes`).
    pub(crate) fn initial_slot_bytes(&self, slot: u32, spec: &DigitalNetSpec) -> Result<Vec<u8>> {
        if spec.element_runs.is_empty() {
            return self.slot_bytes(slot, &spec.name, spec.initial(), spec.size);
        }
        let (first, length) = self.slot_windows[slot as usize].map_or((0, spec.count), |(first, length)| (u64::from(first), u64::from(length)));
        Ok(spec.initial_elements(first, length))
    }

    /// The bytes of `window` of `net_bytes`, the bytes of a whole net `net` of `size` bytes an element: all of them for no window. An
    /// array net's seed of one element's bytes seeds every element; no seed gives none. A window outside the bytes is an internal error naming the net and
    /// the window: the lengths of the seed, the element size and the window's own disagree.
    pub fn window_bytes(net: &str, window: Option<(u32, u32)>, net_bytes: &[u8], size: u32) -> Result<Vec<u8>> {
        let Some((first, length)) = window else { return Ok(net_bytes.to_vec()) };
        // a net with no seed has none to cut: its slots start with no bytes, and the net's own initial value is `Default`
        if net_bytes.is_empty() {
            return Ok(Vec::new());
        }
        let size = size as usize;
        if net_bytes.len() == size {
            return Ok(net_bytes.repeat(length as usize));
        }
        net_bytes.get(first as usize * size..(first + length) as usize * size).map(<[u8]>::to_vec).ok_or_else(|| {
            AnalogError::simple(
                SolverDomain::Digital,
                format!("internal error: the window of elements {first}..{} of net `{net}` lies outside its {} bytes ({size} bytes an element)", first + length, net_bytes.len()),
            )
        })
    }

    /// The windows of the array net `net` of `count` elements that the analog copy holds, as `(slot, first, length)` in the order of the
    /// slots: a slot that holds the whole net holds all its elements. The engine hands the analog side these windows' bytes one after
    /// the other (`DigitalNetSpec::analog_windows`), so a slot's bytes are a range of them.
    pub fn array_slots(&self, net: DigitalNetId, count: u64) -> Vec<(AnalogCopySlot, u64, u64)> {
        self.slot_nets
            .iter()
            .enumerate()
            .filter(|(_, slot_net)| **slot_net == net)
            .map(|(slot, _)| match self.slot_windows[slot] {
                Some((first, length)) => (AnalogCopySlot(slot as u32), u64::from(first), u64::from(length)),
                None => (AnalogCopySlot(slot as u32), 0, count),
            })
            .collect()
    }
}

/// How many unknowns a run error names before it says how many more.
const NAMED_UNKNOWNS: usize = 8;

impl NameMap {
    /// Whether `reference` is the unknown of a node the host may hold, which is no signal of the circuit.
    pub(crate) fn is_force(&self, reference: &AnalogReference) -> bool {
        self.forces.iter().any(|force| force.current == *reference)
    }

    /// The unknown `unknown` by what the author wrote: a node by its declared name and every pin
    /// bound to it (an instance once, its pins joined by `+`), a flow by the
    /// instance and the private pin that carries it; the row of a node the
    /// host may hold is `force(<node>)`. `None` when no pin is bound to that
    /// unknown.
    pub fn describe(&self, unknown: usize) -> Option<String> {
        self.described(unknown, false)
    }

    /// A flow of the instance at `path` carried by the pin `pin`: the pin is named when it says more than "a branch of
    /// the instance", which the plan's `b<k>.flow` does not.
    fn flow_name(path: &str, pin: &str) -> String {
        let branch = pin.strip_prefix('b').and_then(|rest| rest.strip_suffix(".flow"));
        match branch {
            Some(number) if number.bytes().all(|byte| byte.is_ascii_digit()) => format!("flow of {path}"),
            _ => format!("flow of {path} ({pin})"),
        }
    }

    /// [`NameMap::describe`]; with `parts_first` a node is told by the pins bound to it and then its name.
    pub(crate) fn described(&self, unknown: usize, parts_first: bool) -> Option<String> {
        if let Some(force) = self.forces.iter().find(|force| force.current.index() == Some(unknown)) {
            return Some(force.node.label());
        }
        if let Some(defined) = self.definitions.get(&unknown) {
            return Some(defined.clone());
        }
        let mut nodes: Vec<(&str, Vec<&str>)> = Vec::new();
        let mut declared = None;
        for (instance, sites) in self.pins.iter().enumerate() {
            for (pin, site) in sites.iter() {
                let BoundNet::Unknown(reference) = site else { continue };
                if reference.index() != Some(unknown) {
                    continue;
                }
                let path = self.instances[instance].as_str();
                let pin_name = self.pin_names[instance][pin].as_str();
                if let AnalogVariable::Branch(_) = reference.variable().as_ref() {
                    return Some(Self::flow_name(path, pin_name));
                }
                if let AnalogVariable::Node(id) = reference.variable().as_ref() {
                    declared = self.nodes.get(id);
                }
                match nodes.last_mut() {
                    Some((last, pins)) if *last == path => pins.push(pin_name),
                    _ => nodes.push((path, vec![pin_name])),
                }
            }
        }
        if nodes.is_empty() {
            // a node nothing connects has a name all the same
            return self.node_unknowns.get(&unknown).map(|name| format!("node {name}"));
        }
        let mut pins: Vec<String> = nodes.iter().map(|(path, pins)| format!("{path}.{}", pins.join("+"))).collect();
        let Some(name) = declared else { return Some(format!("node of {}", pins.join(", "))) };
        // a signal of the top is itself a pin of the top instance: its name is written once
        pins.retain(|pin| pin != name);
        Some(match (pins.is_empty(), parts_first) {
            (true, _) => format!("node {name}"),
            (false, false) => format!("node {name} ({})", pins.join(", ")),
            (false, true) => format!("{} (node {name})", pins.join(", ")),
        })
    }
}

/// A continuous pin with `init`: Newton's start, held through a transient's
/// operating point.
#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    /// Analog unknown whose initial value is held.
    pub reference: AnalogReference,
    /// Initial value supplied for the pin.
    pub value: f64,
}

/// A circuit bound from device instances.
#[derive(Debug)]
pub struct BindBound {
    /// Analog device assembly for the bound circuit.
    pub analog: Assembly,
    /// Digital event engine for the bound circuit.
    pub digital: EngineDigital,
    /// Mapping from circuit names and pins to their bound locations.
    pub names: NameMap,
    /// The continuous pins with `init`.
    pub holds: Vec<Hold>,
    /// The smallest non-zero `abstol` of the pins on each node.
    pub vntol: HashMap<NodeIdentifier, f64>,
    /// The flow `abstol` of the pins of each branch unknown that has one.
    pub branch_abstol: HashMap<BranchIdentifier, f64>,
    /// The analysis-kind globals some pin reads (`ANALYSIS_DC`, `ANALYSIS_TRANSIENT`, `ANALYSIS_AC`,
    /// `ANALYSIS_NOISE`, `ANALYSIS_DC_SWEEP`): the linkage, its net and the bytes that mean "this analysis runs".
    pub analyses: Vec<(LinkageKind, DigitalNetId, Vec<u8>)>,
    /// The host's writes to param nets between analyses: committed at the
    /// start of every analysis after the `init`s (ABI Annex D).
    pub host_writes: Vec<(DigitalNetId, Vec<u8>)>,
    /// Each net the host wrote since the last operating point, with the value the engine held before the first of those
    /// writes: what the next point of a sweep commits (§16.1 rule 1).
    pub host_changes: Vec<(DigitalNetId, Vec<u8>)>,
    /// The solution of the last point of a sweep that another point follows: where Newton starts at that next point
    /// (§16.1 rule 5). A circuit bound anew holds none, since its unknowns may be others.
    pub sweep_solution: Option<Vec<f64>>,
    /// Why derivatives of a sweep that carries some are missing so far, for the next point: the engine's own name them by number.
    pub(crate) sweep_reasons: Option<crate::protocol::MissingReasons>,
    /// The run's temperature and whether the run set it, each when it is not
    /// what its net was seeded with: committed at the start of every analysis
    /// (the `TEMPERATURE` and `TEMPERATURE_GIVEN` globals hold the session's
    /// values, ABI §8.2, §8.3).
    pub temperature: Vec<(DigitalNetId, Vec<u8>)>,
    /// The bound on the microsteps of one instant the digital engine was built with.
    pub microsteps: usize,
    /// The layout of each member net of a fused unit: no pin is bound to one, so the plan has none for it.
    pub slice_layouts: HashMap<DigitalNetId, SliceLayout>,
}

/// What bind ran on, kept so that an instance can be created and bound again
/// (ABI §5.2, §9.3, §9.4: a `STRUCTURAL` write or a `RESHAPE` between analyses).
#[derive(Clone, Debug)]
pub(crate) struct Recipe {
    pub specs: Vec<DeviceSpec>,
    pub arrays: Vec<ArrayDeclaration>,
    /// How the changes of the nets whose layout does not tell their type are measured, by net name (part V §15 S3).
    pub measures: Arc<HashMap<String, Arc<ChangeMeasure>>>,
    pub session: Vec<(String, ParamValue)>,
    pub resolution: f64,
    pub microsteps: usize,
    pub time_point_rule: TimePointRule,
    pub temperature: f64,
    /// The nodes the host may hold at a voltage, in the order it named them.
    pub forceable: Vec<ForceableNode>,
    /// The run's temperature, kelvin, and whether the run gave it (`BindBound::set_temperature`); `None` until a host or
    /// the first analysis says it.
    pub run_temperature: Option<(f64, bool)>,
}

impl BindBound {
    /// Checks a host write of `bytes` to the net `net`, named `name`, on its shadow, and takes it (ABI Annex D). A
    /// refusal, or a write that needs an instance in another shape, is the error, and nothing changes.
    pub(crate) fn write_checked(&mut self, name: &str, net: DigitalNetId, bytes: Vec<u8>) -> Result<()> {
        let refused = |why: String| Err(AnalogError::simple(SolverDomain::Device, format!("`{name}`: {why}")));
        match self.digital.shadow(net, 0, &bytes).map_err(|e| AnalogError::simple(SolverDomain::Digital, e.to_string()))? {
            EngineShadow::Accept => {
                self.take_write(net, bytes);
                Ok(())
            }
            EngineShadow::Refused { check } => refused(format!("the write is refused, where condition {check} is false")),
            EngineShadow::Reshape { instance } => refused(format!("the write would need instance {instance} in another shape")),
        }
    }

    /// The nodes an operating point of a transient holds at their initial value (§16, H1): those with an `init`, but one
    /// the host forces from the start, which is at the voltage of the force.
    pub(crate) fn initial_holds(&self) -> Vec<Hold> {
        self.holds.iter().filter(|hold| !self.analog.forced_nodes().any(|node| *node == hold.reference)).cloned().collect()
    }

    /// Takes a host write already checked: one of the host's initial writes of every later analysis, in place of an
    /// earlier one of the same net. The analog copy holds it at once, and the idle engine too when the net is a param's,
    /// so the next write's `where` reads it.
    pub(crate) fn take_write(&mut self, net: DigitalNetId, bytes: Vec<u8>) {
        self.note_change(net);
        self.host_writes.retain(|(n, _)| *n != net);
        let (held, offset, _) = self.digital.plan().place_of(net);
        if let Some(slot) = self.names.slots.get(&held) {
            match net.is_param_field() {
                true => self.analog.set_discrete_part(*slot, offset, &bytes),
                false => self.analog.set_discrete(*slot, &bytes),
            }
        }
        if self.digital.plan().is_param(net) {
            self.digital.seed_param(net, &bytes);
        }
        self.host_writes.push((net, bytes));
    }

    /// Notes that the host writes `net`, with the value it held before the first write since the last operating point.
    fn note_change(&mut self, net: DigitalNetId) {
        if !self.host_changes.iter().any(|(n, _)| *n == net) {
            self.host_changes.push((net, self.digital.read(net).to_vec()));
        }
    }

    /// Takes the host's writes of `earlier`, the binding this one replaces: each to the net of the same name, whose id
    /// may be another. The params are not among them: the recipe both were bound from holds their values. A written net
    /// this binding does not have, or has with another layout, is refused by its name.
    pub(crate) fn keep_writes(&mut self, earlier: &BindBound) -> Result<()> {
        let plan = earlier.digital.plan();
        for (net, bytes) in &earlier.host_writes {
            // the params are not among them: the recipe holds their values
            if plan.is_param(*net) {
                continue;
            }
            let Some(written) = plan.nets.get(net.0 as usize) else {
                return Err(AnalogError::simple(SolverDomain::Device, "the circuit cannot be bound again while a run holds its digital engine"));
            };
            let gone = |why: &str| {
                let name = &written.name;
                Err(AnalogError::simple(SolverDomain::Device, format!("the host wrote the net `{name}`, and the circuit bound again {why}: the change is refused, for the value would be lost")))
            };
            let Some(kept) = self.digital.plan().net_by_name(&written.name) else { return gone("has no net of that name") };
            let spec = &self.digital.plan().nets[kept.0 as usize];
            let same_layout = match (plan.net_layout(*net), self.digital.plan().net_layout(kept)) {
                (Some(before), Some(now)) => before.equals(now),
                (None, None) => true,
                _ => false,
            };
            if !same_layout || (written.size, written.count) != (spec.size, spec.count) {
                return gone("has it with another layout");
            }
            self.write_checked(&written.name, kept, bytes.clone())?;
        }
        Ok(())
    }

    /// An accepted solution of the assembly, as the discrete side reads it.
    pub(crate) fn accepted(&mut self, x: &[f64], amb: SolveEnvironment) -> Result<(AcceptedSolution, f64)> {
        let acc = self.analog.accept(x, amb)?;
        let fired = acc.fired.iter().map(|(i, p)| self.names.event_net(*i, *p)).collect::<Result<Vec<EventNetId>>>()?;
        Ok((AcceptedSolution { fired, samples: self.analog.samples(x), host_crossings: Vec::new() }, acc.cap))
    }

    /// The trace records of the assembly, as the sink reads them.
    pub(crate) fn drain_traces(&mut self, time: f64, out: &mut Vec<SideObservation>) {
        for t in self.analog.drain_traces() {
            out.push(SideObservation {
                path: format!("{}.{}", t.instance, t.watch),
                analysis: Default::default(),
                time,
                microstep: 0,
                kind: ObservationKind::Trace { iteration: t.iteration as u32, bytes: t.bytes },
            });
        }
    }

    /// The warnings of the assembly, as the sink reads them.
    pub(crate) fn drain_warnings(&mut self, time: f64, out: &mut Vec<SideObservation>) {
        for warning in self.analog.drain_warnings() {
            out.push(SideObservation { path: warning.instance, analysis: Default::default(), time, microstep: 0, kind: ObservationKind::Warning { code: warning.code, message: warning.message } });
        }
    }

    /// The param net of `(path, param)` and the bytes of `value` in its layout.
    pub(crate) fn param_bytes(&self, path: &str, param: &str, value: &ParamValue) -> Result<(DigitalNetId, Vec<u8>)> {
        let net = self.names.param(path, param).ok_or_else(|| {
            let declared = self.names.param_names(path);
            if declared.is_empty() {
                Bind::error(path, format!("no PARAM pin `{param}`; the instance declares no writable parameters"))
            } else {
                Bind::error(path, format!("no PARAM pin `{param}`; available parameters: {}", declared.join(", ")))
            }
        })?;
        let layout = self.digital.plan().net_layout(net).ok_or_else(|| Bind::error(path, format!("`{param}` has no layout")))?;
        let bytes = value.encode(layout).map_err(|e| Bind::error(path, format!("`{param}`: {e}")))?;
        Ok((net, bytes))
    }

    /// The id of the discrete net `name` of the digital plan, and `value` in its layout.
    pub(crate) fn net_bytes(&self, name: &str, value: &ParamValue) -> Result<(DigitalNetId, Vec<u8>)> {
        let fail = |why: String| AnalogError::simple(SolverDomain::Device, format!("net `{name}`: {why}"));
        let net = self.digital.plan().net_by_name(name).ok_or_else(|| fail("no discrete net of the design has that name".into()))?;
        let session = self.names.nets.iter().any(|(key, at)| *at == net && matches!(key, NetKey::Session(_)));
        let value = if session {
            let layout = self.digital.plan().net_layout(net).ok_or_else(|| fail("no device pin reads it, so it has no layout".into()))?;
            return Ok((net, value.encode_session(layout).map_err(fail)?));
        } else {
            value
        };
        let bytes = match (self.digital.plan().net_layout(net), self.slice_layouts.get(&net)) {
            (Some(layout), _) => BindBound::encoded(layout, value),
            (None, Some(slice)) => slice.with_shape_layout(|layout| BindBound::encoded(layout, value)),
            (None, None) => Err("no device pin reads it, so it has no layout".into()),
        };
        Ok((net, bytes.map_err(fail)?))
    }

    /// `value` in `layout`; a write to a drive net of a resolved net is a drive that is present (ABI §9.1): its
    /// `driving` byte is 1.
    fn encoded(layout: &ShapeLayout<'_>, value: &ParamValue) -> std::result::Result<Vec<u8>, String> {
        let mut bytes = value.encode(layout)?;
        if let Some(driving) = layout.fields.iter().find(|field| field.name.as_bytes() == b"driving")
            && let Some(byte) = bytes.get_mut(driving.offset as usize)
            && !matches!(value, ParamValue::Bytes(_))
        {
            *byte = 1;
        }
        Ok(bytes)
    }
}

impl BindBound {
    /// Names the unknowns of a run error by their pins and branches (§17.1):
    /// every owner entry passes its error through here before returning it.
    pub fn name(&self, error: AnalogError) -> AnalogError {
        let AnalogError::Run(run) = &error else { return error };
        if run.unknowns.is_empty() || !run.names.is_empty() {
            return error;
        }
        let mut names: Vec<String> = run
            .unknowns
            .iter()
            .take(NAMED_UNKNOWNS)
            .map(|&u| self.names.described(u, run.code == RunCode::E0503).unwrap_or_else(|| format!("unknown #{u}")))
            .collect();
        // two branches of one instance have one name
        names.dedup();
        if run.unknowns.len() > NAMED_UNKNOWNS {
            names.push(format!("and {} more", run.unknowns.len() - NAMED_UNKNOWNS));
        }
        let thermal = run.code == RunCode::E0503 && run.unknowns.iter().all(|unknown| self.names.thermal_unknowns.contains(unknown));
        if !thermal {
            return error.with_names(names);
        }
        let detail = format!("{}{}", run.detail, NameMap::NO_THERMAL_REFERENCE);
        AnalogError::Run(RunError { detail, names, told: true, ..run.clone() })
    }

    /// The value the analysis global `net` holds in a run whose analyses are `active`: `true` for the global of one of
    /// them, the net's initial value for another's (zeros when the net states none); `None` when `net` is no analysis global.
    pub(crate) fn analysis_value(&self, net: DigitalNetId, initial: &[u8], active: &[LinkageKind]) -> Option<Vec<u8>> {
        let (kind, _, on) = self.analyses.iter().find(|(_, global, _)| *global == net)?;
        Some(match (active.contains(kind), initial.is_empty()) {
            (true, _) => on.clone(),
            (false, true) => vec![0; on.len()],
            (false, false) => initial.to_vec(),
        })
    }

    /// The analog functions read the analysis globals of a run whose analyses are `active` from its first solve on: the
    /// initial values are committed before the equilibrium is solved (Part V §16 steps 2 and 3).
    pub(crate) fn enter_analyses(&mut self, active: &[LinkageKind]) {
        for (_, net, _) in &self.analyses {
            let Some(slot) = self.names.slots.get(net) else { continue };
            let initial = &self.digital.plan().nets[net.0 as usize].initial_value;
            if let Some(bytes) = self.analysis_value(*net, initial, active) {
                self.analog.set_discrete(*slot, &bytes);
            }
        }
    }

    /// The `TEMPERATURE` global holds `t` from the next analysis on, and the
    /// `TEMPERATURE_GIVEN` global says whether the run set it (`given`); a net
    /// seeded with its value and never moved needs no write.
    pub(crate) fn set_temperature(&mut self, t: f64, given: bool) {
        let temperature = |layout: &ShapeLayout| ParamValue::Real(t).encode(layout);
        self.write_temperature_global(LinkageKind::Temperature, temperature);
        self.write_temperature_global(LinkageKind::TemperatureGiven, |layout| Self::flag_bytes(layout, given));
    }

    /// The bytes of a one-bit flag in `layout`: a `bool` when it takes one, `1.0` or `0.0` otherwise.
    pub(crate) fn flag_bytes(layout: &ShapeLayout, on: bool) -> std::result::Result<Vec<u8>, String> {
        ParamValue::Bool(on).encode(layout).or_else(|_| ParamValue::Real(if on { 1.0 } else { 0.0 }).encode(layout))
    }

    /// Writes the net of the global `linkage` with the bytes `encoded` gives for its layout, and records the write
    /// in `temperature` when the net is not at its seed or an earlier write is already recorded, and as a change the next
    /// point of a sweep commits (§16.1 rule 1).
    fn write_temperature_global(&mut self, linkage: LinkageKind, encoded: impl FnOnce(&ShapeLayout) -> std::result::Result<Vec<u8>, String>) {
        let Some(net) = self.names.nets.get(&NetKey::Global(linkage)).copied() else { return };
        let Some(layout) = self.digital.plan().net_layout(net) else { return };
        let Ok(bytes) = encoded(layout) else { return };
        let seeded = self.digital.plan().nets[net.0 as usize].initial_value == bytes;
        if let Some(slot) = self.names.slots.get(&net) {
            self.analog.set_discrete(*slot, &bytes);
        }
        let earlier = self.temperature.iter().position(|(n, _)| *n == net);
        if let Some(at) = earlier {
            self.temperature.remove(at);
        }
        if !seeded || earlier.is_some() {
            self.note_change(net);
            self.temperature.push((net, bytes));
        }
    }

    /// Tightens `tol` with the per-node tolerances of the pins: a node keeps
    /// the smaller of its present override and the pins' (design AC 4). A branch
    /// unknown takes the flow `abstol` of its pins (§17.1 rules 1 and 2). The unknowns the
    /// solver defines are named, so that the update test leaves them out.
    pub fn tighten(&self, tol: &mut Tolerances) {
        tol.defined_unknowns = self.analog.plan().defined_unknowns();
        if !self.vntol.is_empty() {
            let mut map = (*tol.node_vntol_overrides).clone();
            for (id, v) in &self.vntol {
                let entry = map.entry(id.clone()).or_insert(*v);
                *entry = entry.min(*v);
            }
            tol.node_vntol_overrides = std::sync::Arc::new(map);
        }
        if !self.branch_abstol.is_empty() {
            let mut map = (*tol.branch_abstol_overrides).clone();
            map.extend(self.branch_abstol.iter().map(|(id, v)| (id.clone(), *v)));
            tol.branch_abstol_overrides = std::sync::Arc::new(map);
        }
    }
}


/// What [`Bind::run`] takes: the recipe, and the netlist its devices add their unknowns to.
pub(crate) struct BindInput<'a> {
    /// What bind runs on.
    pub recipe: Recipe,
    /// The netlist the devices add their unknowns to.
    pub netlist: &'a mut AnalogNetlist,
}

/// The analysis a global pin's linkage names.
struct BindGlobals;

impl BindGlobals {
    /// The linkage itself when it is one of the five analysis kinds; `None` for any other.
    fn analysis(kind: LinkageKind) -> Option<LinkageKind> {
        matches!(kind, LinkageKind::AnalysisDc | LinkageKind::AnalysisTransient | LinkageKind::AnalysisAc | LinkageKind::AnalysisNoise | LinkageKind::AnalysisDcSweep)
            .then_some(kind)
    }
}

/// The design-wide nets, and who created each.
#[derive(Default)]
struct BindNets {
    specs: Vec<DigitalNetSpec>,
    named: HashMap<NetKey, usize>,
    /// The distinct bytes the param nets start with.
    blocks: EqualBytes,
}

impl BindNets {
    /// The net `key`, created with the shape of `pin` on first use.
    fn get_or_add(&mut self, key: NetKey, name: &str, pin: &BindPin<'_>) -> usize {
        if let Some(i) = self.named.get(&key) {
            return *i;
        }
        let i = self.add(name, pin);
        self.named.insert(key, i);
        i
    }

    /// The array net `decl`, created with the element shape of `pin` on first use.
    fn get_or_add_array(&mut self, key: NetKey, decl: &ArrayDeclaration, pin: &BindPin<'_>) -> usize {
        if let Some(i) = self.named.get(&key) {
            return *i;
        }
        let spec = DigitalNetSpec { initial_value: decl.initial_value.clone(), ..DigitalNetSpec::array(&decl.name, pin.layout.size, pin.layout.align, decl.count) };
        self.specs.push(spec);
        let i = self.specs.len() - 1;
        self.named.insert(key, i);
        i
    }

    /// A net of its own with the shape of `pin`.
    fn add(&mut self, name: &str, pin: &BindPin<'_>) -> usize {
        let spec = if pin.table == BindPinTable::Event {
            DigitalNetSpec::event(name)
        } else if pin.element_count > 0 {
            // an array pin no one shares: its own array net of the same element count (P4)
            DigitalNetSpec::array(name, pin.layout.size, pin.layout.align, pin.element_count)
        } else {
            DigitalNetSpec::discrete(name, pin.layout.size, pin.layout.align)
        };
        self.specs.push(spec);
        self.specs.len() - 1
    }

    /// The param net `name` of `size` bytes aligned to `align`, which start at `bytes`.
    fn add_block(&mut self, name: &str, size: u32, align: u32, bytes: Vec<u8>) -> usize {
        let mut bytes = SharedBytes::from(bytes);
        self.blocks.join(&mut bytes);
        self.specs.push(DigitalNetSpec { param: true, block: Some(bytes), ..DigitalNetSpec::discrete(name, size, align) });
        self.specs.len() - 1
    }

    /// Folds what `pin` says of its net (P7 flags, `STRUCTURAL`, `init`) in. A pin on the elements `window` of an array net
    /// says what those start at, and nothing of the others.
    fn merge(&mut self, net: usize, pin: &BindPin<'_>, window: Option<(u64, u64)>) {
        let spec = &mut self.specs[net];
        spec.quiet |= pin.has(DiscretePinFlag::Untracked);
        spec.record |= pin.has(DiscretePinFlag::RecordStream);
        spec.relax |= pin.has(DiscretePinFlag::RelaxedLoopAllowed);
        spec.structural |= pin.has(DiscretePinFlag::Structural);
        let Some(initial) = pin.initial_value.filter(|_| !pin.is_parameter()) else { return };
        match window {
            Some((first, length)) => spec.element_runs.give(first, ElementRunInitialValue { length, initial_value: ArrayInitialValue::of(initial, spec.size) }, spec.size),
            None if spec.initial_value.is_empty() => spec.initial_value = initial.to_vec(),
            None => {}
        }
    }

    /// Starts the elements each of `arrays` keeps a value for at that value, in place of what the pins on them gave (part II §7
    /// rule 10). An array no pin gave an element of starts at its own value, which is the kept one.
    fn keep_elements(&mut self, arrays: &[ArrayDeclaration]) -> Result<()> {
        for array in arrays.iter().filter(|array| !array.kept.is_empty()) {
            let Some(net) = self.named.get(&NetKey::Wire(array.name.clone())) else { continue };
            let spec = &mut self.specs[*net];
            if spec.element_runs.is_empty() {
                continue;
            }
            for KeptElements { first, length, initial_value } in array.kept.iter().rev() {
                let (found, element) = (initial_value.len() as u64, u64::from(spec.size));
                if first + length > array.count || (found != element && found != element * length) {
                    return Err(AnalogError::simple(SolverDomain::Digital, format!("elements {first}..+{length} of array net `{}` of {} elements are kept at {found} bytes, of {element} an element", array.name, array.count)));
                }
                spec.element_runs.give(*first, ElementRunInitialValue { length: *length, initial_value: ArrayInitialValue::of(initial_value, spec.size) }, spec.size);
            }
        }
        Ok(())
    }

    /// Checks every net's seed against its size: one element's bytes, or (an array net) every element's.
    fn check_seeds(&self) -> Result<()> {
        for spec in &self.specs {
            let element = spec.size as usize;
            let allowed = spec.initial_value.len() == element || (spec.count > 0 && spec.initial_value.len() as u64 == element as u64 * spec.count);
            if !spec.initial_value.is_empty() && !allowed {
                return Err(AnalogError::simple(
                    SolverDomain::Device,
                    format!("net `{}` holds {} bytes and its seed {}", spec.name, spec.size, spec.initial_value.len()),
                ));
            }
        }
        Ok(())
    }
}

/// One instance once its pins are bound: its two shares of the one placement, the site of each pin, and the net
/// of each discrete or event pin.
struct InstanceBinding {
    /// The instance's path.
    path: String,
    /// The analog share of the placement.
    analog: DeviceHandle,
    /// The digital share of the placement.
    digital: DeviceHandle,
    /// The site of each pin, by table.
    sites: PinTables<BoundNet>,
    /// The net index of each discrete or event pin, by table (`None` for a continuous pin).
    nets: PinTables<Option<usize>>,
    /// What the instance stands for when it is a fused unit.
    fused: Option<FusedDevice>,
}

/// What the analog side reads a pin for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum AnalogPinUse {
    /// Nothing: the analog copy does not hold it.
    Unread,
    /// The operating-point variables the host reads, and nothing else: a change of it moves nothing of the run.
    Observed,
    /// The solve, a crossing, a step bound, a trace or a tolerance.
    Solved,
}

impl InstanceBinding {
    /// The nets of the unit's state pins, found by name: `registers`, `derived`, `fault`, `trigger`, `evaluate_fault` and
    /// `replay`.
    fn state_nets(&self) -> Result<FusedStateNets> {
        let view = self.view()?;
        let net = |place: PinPlace| self.nets.get(place).copied().flatten().map(|n| DigitalNetId(n as u32));
        let discrete = |name: &str| view.discrete_pins().find(|(_, pin)| pin.name == name).and_then(|(index, _)| net(PinPlace::Discrete(index)));
        let trigger = view.event_pins().find(|(_, pin)| pin.name == FusedDevice::TRIGGER).and_then(|(index, _)| net(PinPlace::Event(index)));
        Ok(FusedStateNets {
            registers: discrete(FusedDevice::REGISTERS),
            derived: discrete(FusedDevice::DERIVED),
            fault: discrete(FusedDevice::FAULT),
            trigger,
            evaluate_fault: discrete(FusedDevice::EVALUATE_FAULT),
            replay: discrete(FusedDevice::REPLAY),
        })
    }

    /// The instance's shape read through the view.
    fn view(&self) -> Result<ShapeView<'_>> {
        ShapeView::of(self.analog.shape()).map_err(|e| Bind::error(&self.path, format!("shape: {e}")))
    }

    /// Whether `term` has no end: it adds to no equation, so what it reads changes no solution.
    fn is_unlinked(term: &TermSpecification<'_>) -> bool {
        term.positive == TermEnd::Ground && term.negative == TermEnd::Ground
    }

    /// What each pin of the instance's shape is read for on the analog side, by a function or as a term's or crossing's
    /// tolerance: the analog copy holds the discrete pins that are read.
    fn analog_pins(&self) -> Result<PinTables<AnalogPinUse>> {
        let view = self.view()?;
        let mut read = self.sites.map(|_| AnalogPinUse::Unread);
        let mut note = |place: PinPlace, reading: AnalogPinUse| {
            if let Some(noted) = read.get_mut(place) {
                *noted = reading.max(*noted);
            }
        };
        for (_, function) in view.functions() {
            if FunctionKind::of(function) == FunctionKind::Analog {
                let observed = |typed: &TypedWrite| match typed.write.aspect() {
                    Aspect::OperatingPointVariableValue => true,
                    Aspect::TermValue | Aspect::TermDelay | Aspect::TermKernelValue | Aspect::TermSteadyGain | Aspect::TermResponse => view.terms().nth(typed.write.index() as usize).is_some_and(|(_, term)| Self::is_unlinked(term)),
                    _ => false,
                };
                let observes = !function.writes.is_empty() && function.writes.iter().all(observed);
                let reading = if observes { AnalogPinUse::Observed } else { AnalogPinUse::Solved };
                for typed in &function.reads {
                    Self::mark_read_pin(typed.read.aspect(), typed.read.index(), &mut |place| note(place, reading));
                }
            }
        }
        for (_, term) in view.terms() {
            let reading = if Self::is_unlinked(&term) { AnalogPinUse::Observed } else { AnalogPinUse::Solved };
            for source in [term.maximum_delay, term.state_tolerance, term.compaction_relative_tolerance, term.compaction_absolute_tolerance] {
                if let ToleranceSource::Pin(pin) = source {
                    note(PinPlace::Discrete(pin), reading);
                }
            }
        }
        for (_, crossing) in view.crossings() {
            for source in [crossing.time_tolerance, crossing.value_tolerance] {
                if let ToleranceSource::Pin(pin) = source {
                    note(PinPlace::Discrete(pin), AnalogPinUse::Solved);
                }
            }
        }
        Ok(read)
    }

    /// Marks the pin a read of `aspect` at table row `index` names, when it names one.
    fn mark_read_pin(aspect: Aspect, index: u32, mark: &mut impl FnMut(PinPlace)) {
        match aspect {
            Aspect::ContinuousPinValue => mark(PinPlace::Continuous(ContinuousPinIndex::at(index))),
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged => mark(PinPlace::Discrete(DiscretePinIndex::at(index))),
            Aspect::EventPinFired => mark(PinPlace::Event(EventPinIndex::at(index))),
            _ => {}
        }
    }

    /// The analog and the digital binding of the pin `pin` at `site`: `read` says the analog copy holds it, `sample`
    /// is the sample a continuous pin is read through, and `names` takes the analog slot of a discrete pin.
    fn site_bindings(site: &BoundNet, pin: &BindPin<'_>, read: bool, sample: SampleIndex, names: &mut NameMap) -> (AnalogBinding, DigitalBinding) {
        let held = pin.table == BindPinTable::Discrete && read;
        match site {
            BoundNet::Unknown(r) => (AnalogBinding::Unknown(r.clone()), DigitalBinding::Sample(sample.0)),
            BoundNet::Ground => (AnalogBinding::Ground, DigitalBinding::Sample(sample.0)),
            BoundNet::Net(id) if held => (AnalogBinding::Discrete(names.slot_of(*id, None).0), DigitalBinding::Net(*id)),
            BoundNet::Net(id) => (AnalogBinding::Absent, DigitalBinding::Net(*id)),
            BoundNet::ArrayElement { net, element } => {
                let analog = if held { AnalogBinding::Discrete(names.slot_of(*net, Some((*element as u32, 1))).0) } else { AnalogBinding::Absent };
                (analog, DigitalBinding::ArrayElement { net: *net, element: *element })
            }
            BoundNet::ArrayWindow { net, first, length } => {
                let analog = if held { AnalogBinding::Discrete(names.slot_of(*net, Some((*first as u32, *length as u32))).0) } else { AnalogBinding::Absent };
                (analog, DigitalBinding::ArrayWindow { net: *net, first: *first, length: *length })
            }
            BoundNet::Field { net, offset, size } => {
                let analog = if held { AnalogBinding::Field { slot: names.slot_of(*net, None).0, offset: *offset, size: *size } } else { AnalogBinding::Absent };
                (analog, DigitalBinding::Field { net: *net, offset: *offset })
            }
            BoundNet::Absent => (AnalogBinding::Absent, DigitalBinding::Absent),
        }
    }

    /// The instance's analog and digital halves, the `index`-th of the design: `read` is its analog pins, `sample_of`
    /// the sample of each continuous pin a reaction reads; `names` records its path, pins and slots. Each half takes one
    /// binding vector per pin table.
    fn into_plans(self, index: usize, read: &PinTables<bool>, sample_of: &HashMap<(usize, ContinuousPinIndex), SampleIndex>, names: &mut NameMap) -> Result<(AnalogInstance, DigitalInstancePlan)> {
        let facts = BindShapePins::of(self.analog.shape()).map_err(|e| Bind::error(&self.path, format!("shape: {e}")))?;
        let mut analog = PinTables::default();
        let mut digital = PinTables::default();
        for (place, site) in self.sites.iter() {
            let pin = facts.pins().get(place).ok_or_else(|| Bind::error(&self.path, format!("no pin for site {place:?}")))?;
            let sample = match place {
                PinPlace::Continuous(row) => sample_of.get(&(index, row)).copied().unwrap_or(SampleIndex::UNREAD),
                _ => SampleIndex::UNREAD,
            };
            let (analog_binding, digital_binding) = Self::site_bindings(site, pin, read.get(place).copied().unwrap_or(false), sample, names);
            analog.table_mut(place).push(analog_binding);
            digital.table_mut(place).push(digital_binding);
            if let BoundNet::Unknown(reference) = site
                && pin.unit == NameMap::KELVIN
                && matches!(reference.variable().as_ref(), AnalogVariable::Node(_))
            {
                names.thermal_unknowns.extend(reference.index());
            }
        }
        let pinned = facts.pins().continuous.len();
        let view = ShapeView::of(self.analog.shape()).map_err(|e| Bind::error(&self.path, format!("shape: {e}")))?;
        for at in 0..OutputPins::of(&view).terms().len() {
            let sample = sample_of.get(&(index, ContinuousPinIndex::at((pinned + at) as u32))).copied().unwrap_or(SampleIndex::UNREAD);
            digital.continuous.push(DigitalBinding::Sample(sample.0));
        }
        names.instances.push(self.path.clone());
        names.pin_names.push(facts.pins().map(|p| p.name.to_string()));
        names.pins.push(self.sites);
        let PinTables { continuous, discrete, event } = analog;
        let analog = AnalogInstance { path: self.path.clone(), handle: self.analog, continuous_pins: continuous, discrete_pins: discrete, event_pins: event };
        Ok((analog, DigitalInstancePlan { path: self.path, handle: self.digital, pins: digital }))
    }
}

/// What one instance hands its pins while they are bound: its path, its `PORT` connections in position order (and
/// how many a pin took), and the bytes of the `PARAM` values given, by prototype pin.
struct InstanceInput<'s> {
    /// The instance's path.
    path: &'s str,
    /// The `PORT` connections, by port position.
    ports: &'s [BindPort],
    /// How many of `ports` a `PORT` pin took.
    taken: usize,
    /// The bytes of each `PARAM` value given.
    seeds: HashMap<DiscretePinIndex, Vec<u8>>,
}

impl InstanceInput<'_> {
    /// The `PORT` connection of the port at `position`, or `Port::Open` when the netlist gave none that far.
    fn port(&mut self, position: u32) -> BindPort {
        match self.ports.get(position as usize) {
            Some(p) => {
                self.taken += 1;
                p.clone()
            }
            None => BindPort::Open,
        }
    }
}

/// Bind in progress (ABI §4, §8.2, §8.3): what the builder declared design-wide, and what binding the instances one
/// by one builds — the nets, the continuous pins' holds and tolerances, the param nets, the analysis flags. Each
/// pin is bound by its kind and its role (`PORT`, `PARAM`, `GLOBAL`, `PRIVATE`).
pub(crate) struct Bind<'a> {
    /// The array nets the builder declared.
    arrays: Vec<ArrayDeclaration>,
    /// The measures the builder declared, by net name.
    measures: Arc<HashMap<String, Arc<ChangeMeasure>>>,
    /// The session parameters by name, for `NAMED` globals.
    session: HashMap<String, ParamValue>,
    /// The netlist the continuous pins connect into.
    netlist: &'a mut AnalogNetlist,
    /// The session resolution: seconds per tick.
    resolution: f64,
    /// The circuit temperature, kelvin.
    temperature: f64,
    /// The nets bound so far.
    nets: BindNets,
    /// The continuous pins with `init`.
    holds: Vec<Hold>,
    /// The smallest non-zero `abstol` of the pins on each node.
    vntol: HashMap<NodeIdentifier, f64>,
    /// The flow `abstol` of the pins of each branch unknown that has one.
    branch_abstol: HashMap<BranchIdentifier, f64>,
    /// The net of `(instance path, PARAM pin name)`.
    params: HashMap<(String, String), DigitalNetId>,
    /// The analysis-kind globals some pin reads: the linkage, its net and the bytes that mean "this analysis runs".
    analyses: Vec<(LinkageKind, DigitalNetId, Vec<u8>)>,
    /// The nodes the host may hold at a voltage.
    forceable: Vec<ForceableNode>,
    /// The param net of each shape met.
    param_nets: ParamNets,
    /// The param nets of the instances bound so far.
    blocks: ParamBlocks,
}

impl Bind<'_> {
    /// The error of the instance at `path`.
    fn error(path: &str, detail: impl std::fmt::Display) -> AnalogError {
        AnalogError::simple(SolverDomain::Device, format!("instance `{path}`: {detail}"))
    }

    /// Binds `input` to its two plans.
    pub(crate) fn run(input: BindInput<'_>) -> Result<BindBound> {
        let BindInput { recipe, netlist } = input;
        let Recipe { specs, arrays, measures, session, resolution, microsteps, time_point_rule, temperature, forceable, run_temperature: _ } = recipe;
        let mut bind = Bind {
            arrays,
            measures,
            session: session.into_iter().collect(),
            netlist,
            resolution,
            temperature,
            nets: BindNets::default(),
            holds: Vec::new(),
            vntol: HashMap::new(),
            branch_abstol: HashMap::new(),
            params: HashMap::new(),
            analyses: Vec::new(),
            forceable,
            param_nets: ParamNets::default(),
            blocks: ParamBlocks::default(),
        };
        let mut paths = std::collections::HashSet::new();
        let mut instances: Vec<InstanceBinding> = Vec::with_capacity(specs.len());
        for spec in &specs {
            if !paths.insert(spec.path.clone()) {
                return Err(Bind::error(&spec.path, "an instance of this path exists"));
            }
            let position = instances.len() as u32;
            instances.push(bind.instance(spec, position)?);
        }
        bind.finish(instances, microsteps, time_point_rule)
    }

    /// The values `spec` gives, by prototype pin (P5: `Value.pin` means the same pin in every shape), in the order
    /// given: their bytes, recorded in `input`.
    fn given_values(&self, spec: &DeviceSpec, input: &mut InstanceInput<'_>) -> Result<Vec<(DiscretePinIndex, Vec<u8>)>> {
        let path = input.path;
        let proto = BindShapePins::of(spec.device_type.default_shape()).map_err(|e| Bind::error(path, format!("prototype: {e}")))?;
        let mut values: Vec<(DiscretePinIndex, Vec<u8>)> = Vec::new();
        for (name, value) in &spec.values {
            let Some((pi, pin)) = proto.parameter(name) else {
                return Err(Bind::error(path, format!("no PARAM pin `{name}`")));
            };
            let bytes = value.encode(pin.layout).map_err(|e| Bind::error(path, format!("`{name}`: {e}")))?;
            input.seeds.insert(pi, bytes.clone());
            values.push((pi, bytes));
        }
        Ok(values)
    }

    /// The analog and the digital share of the instance `created`, one `create` per placement: both sides reach the
    /// same instance (an external device holds state; two copies would diverge). When the shape has an analog function
    /// both sides call it, and each call takes the instance's lock; otherwise the analog side holds a shape share, which
    /// makes no call, and the digital side calls the instance alone, with no lock.
    fn shares(created: DeviceHandle, path: &str) -> Result<(DeviceHandle, DeviceHandle)> {
        let view = ShapeView::of(created.shape()).map_err(|e| Bind::error(path, format!("shape: {e}")))?;
        let analog_calls = view.functions().any(|(_, function)| FunctionKind::of(function) == FunctionKind::Analog);
        if analog_calls {
            let digital = created.share();
            return Ok((created, digital));
        }
        Ok((created.share_shape(), created))
    }

    /// Creates the instance `spec` places and binds each of its pins.
    fn instance(&mut self, spec: &DeviceSpec, position: u32) -> Result<InstanceBinding> {
        let path = spec.path.as_str();
        let mut input = InstanceInput { path, ports: &spec.ports, taken: 0, seeds: HashMap::new() };
        let values = self.given_values(spec, &mut input)?;
        // `create` names a value by the parameter's row in the prototype's discrete pin table.
        let given: Vec<(u32, &[u8])> = values.iter().map(|(p, b)| (p.position(), b.as_slice())).collect();
        let created = DeviceHandle::create(spec.device_type, &given).map_err(|e| Bind::error(path, format!("create: {e}")))?;
        let (analog, digital) = Self::shares(created, path)?;
        let facts = BindShapePins::of(analog.shape()).map_err(|e| Bind::error(path, format!("shape: {e}")))?;
        let mut sites = PinTables::default();
        let mut pin_nets = PinTables::default();
        let block = self.param_net(&input, position, analog.shape(), &facts)?;
        for (place, pin) in facts.pins().iter() {
            let (site, net) = match place {
                PinPlace::Continuous(_) => (self.continuous_pin(&mut input, pin)?, None),
                PinPlace::Discrete(_) if pin.is_parameter() && block.as_ref().is_some_and(|(_, shape)| shape.position(pin.name).is_some()) => {
                    let Some((net, shape)) = block.as_ref() else { continue };
                    let Some(at) = shape.position(pin.name) else { continue };
                    let offset = shape.fields()[at].offset;
                    (BoundNet::Field { net: DigitalNetId(*net as u32), offset, size: shape.size() }, Some(*net))
                }
                PinPlace::Discrete(row) => self.discrete_pin(&mut input, Some(row), pin)?,
                PinPlace::Event(_) => self.discrete_pin(&mut input, None, pin)?,
            };
            sites.table_mut(place).push(site);
            pin_nets.table_mut(place).push(net);
        }
        if input.taken < spec.ports.len() {
            return Err(Bind::error(path, format!("{} ports given for {} PORT pins", spec.ports.len(), input.taken)));
        }
        if let Some(fused) = &spec.fused {
            self.fused_params(path, fused)?;
        }
        Ok(InstanceBinding { path: spec.path.clone(), analog, digital, sites, nets: pin_nets, fused: spec.fused.clone() })
    }

    /// The param net of the instance at `position`, whose shape is `shape`: the net and its layout, its bytes each
    /// param's value given, or its pin's initial value, or zero. `None` when no param of the shape lies in one.
    fn param_net(&mut self, input: &InstanceInput<'_>, position: u32, shape: &RawShape<'_>, facts: &BindShapePins<'_>) -> Result<Option<(usize, Arc<BlockShape>)>> {
        let path = input.path;
        let block = self.param_nets.of(shape).map_err(|e| Bind::error(path, format!("shape: {e}")))?;
        if block.fields().is_empty() {
            return Ok(None);
        }
        let mut bytes = vec![0u8; block.size() as usize];
        let mut seeded = Vec::new();
        for (at, field) in block.fields().iter().enumerate() {
            let row = DiscretePinIndex::at(field.pin);
            let initial = facts.pins().get(PinPlace::Discrete(row)).and_then(|pin| pin.initial_value);
            let Some(seed) = input.seeds.get(&row).map(Vec::as_slice).or(initial) else { continue };
            if seed.len() != field.size as usize {
                return Err(Bind::error(path, format!("`{}` holds {} bytes and its seed {}", field.name, field.size, seed.len())));
            }
            bytes[field.range()].copy_from_slice(seed);
            seeded.push(at);
        }
        let net = self.nets.add_block(&format!("{path}.param:block"), block.size(), block.align(), bytes);
        self.blocks.add(DigitalNetId(net as u32), position, path, Arc::clone(&block), seeded);
        Ok(Some((net, block)))
    }

    /// The params of the members of the unit at `path`: each port's net becomes a param net seeded with the param's
    /// value, filed under the member's path and the param's name.
    fn fused_params(&mut self, path: &str, fused: &FusedDevice) -> Result<()> {
        for param in &fused.params {
            let Some(&n) = self.nets.named.get(&NetKey::Wire(param.net.clone())) else {
                return Err(Bind::error(path, format!("the param `{}.{}` names net `{}`, which no port of the unit is bound to", param.member, param.param, param.net)));
            };
            let spec = &mut self.nets.specs[n];
            if spec.initial_value.is_empty() {
                spec.initial_value = param.seed.clone();
            }
            spec.param = true;
            self.params.insert((param.member.clone(), param.param.clone()), DigitalNetId(n as u32));
        }
        Ok(())
    }

    /// The member nets of each fused unit among `instances`, declared after the nets of the pins, and the engine's
    /// table of each unit by instance position; each member net's layout goes into `layouts`.
    fn fused_units(&mut self, instances: &[InstanceBinding], layouts: &mut HashMap<DigitalNetId, SliceLayout>) -> Result<Vec<(usize, piperine_digital_solver::fused::FusedUnit)>> {
        let mut units = Vec::new();
        for (position, binding) in instances.iter().enumerate() {
            let Some(fused) = &binding.fused else { continue };
            let state = binding.state_nets()?;
            let first = self.nets.specs.len();
            let mut unit = fused.declare(&binding.path, state, &mut self.nets.specs, layouts).map_err(|e| Bind::error(&binding.path, e))?;
            for at in first..self.nets.specs.len() {
                let name = self.nets.specs[at].name.clone();
                if self.nets.named.insert(NetKey::Wire(name.clone()), at).is_some() {
                    return Err(Bind::error(&binding.path, format!("the member net `{name}` is a net of the design already")));
                }
            }
            let named = &self.nets.named;
            unit.definitions = fused.definitions(|name| named.get(&NetKey::Wire(name.to_string())).map(|at| DigitalNetId(*at as u32))).map_err(|e| Bind::error(&binding.path, e))?;
            units.push((position, unit));
        }
        Ok(units)
    }

    /// A continuous pin: a `PORT` on the node it is given (its own branch when open), a `PRIVATE` on a branch of its
    /// own; its `init` is a hold and its `abstol` tightens its unknown's tolerance.
    fn continuous_pin(&mut self, input: &mut InstanceInput<'_>, pin: &BindPin<'_>) -> Result<BoundNet> {
        let (path, pname) = (input.path, pin.name);
        let site = match pin.linkage.kind() {
            LinkageKind::Port => match input.port(pin.linkage.port_position()) {
                BindPort::Node(r) if r.variable().is_ground() => BoundNet::Ground,
                BindPort::Node(r) => BoundNet::Unknown(r),
                BindPort::Open => BoundNet::Unknown(self.netlist.connect_branch(BranchIdentifier::new(path, pname))),
                BindPort::Net(n) | BindPort::Window { net: n, .. } => {
                    return Err(Bind::error(path, format!("continuous pin `{pname}` bound to net `{n}`")));
                }
            },
            LinkageKind::Private => BoundNet::Unknown(self.netlist.connect_branch(BranchIdentifier::new(path, pname))),
            _ => return Err(Bind::error(path, format!("continuous pin `{pname}` is neither PORT nor PRIVATE"))),
        };
        if let BoundNet::Unknown(r) = &site {
            self.hold_and_tolerance(pin, r);
        }
        Ok(site)
    }

    /// Records the hold of the continuous pin `pin` on unknown `r`, and its node or flow tolerance.
    fn hold_and_tolerance(&mut self, pin: &BindPin<'_>, r: &AnalogReference) {
        if let Some(value) = pin.hold_potential {
            self.holds.push(Hold { reference: r.clone(), value });
        }
        let potential = pin.potential_tolerance.filter(|tolerance| *tolerance > 0.0);
        let flow = pin.flow_tolerance.filter(|tolerance| *tolerance > 0.0);
        match (r.variable().as_ref(), potential, flow) {
            (AnalogVariable::Node(id), Some(tolerance), _) => {
                let e = self.vntol.entry(id.clone()).or_insert(tolerance);
                *e = e.min(tolerance);
            }
            (AnalogVariable::Branch(id), _, Some(tolerance)) => {
                let e = self.branch_abstol.entry(id.clone()).or_insert(tolerance);
                *e = e.min(tolerance);
            }
            _ => {}
        }
    }

    /// A discrete or event pin, by role: its site and its net (none for an absent pin). `row` is a discrete pin's row in
    /// its table, `None` for an event pin, which is no parameter.
    fn discrete_pin(&mut self, input: &mut InstanceInput<'_>, row: Option<DiscretePinIndex>, pin: &BindPin<'_>) -> Result<(BoundNet, Option<usize>)> {
        let (net, window) = match pin.linkage.kind() {
            LinkageKind::Port => self.discrete_port(input, pin)?,
            LinkageKind::Parameter => {
                let row = row.ok_or_else(|| Bind::error(input.path, format!("event pin `{}` is a parameter", pin.name)))?;
                (Some(self.parameter_pin(input, row, pin)), None)
            }
            LinkageKind::Private => (Some(self.nets.add(&format!("{}.{}", input.path, pin.name), pin)), None),
            _ => (self.global_pin(input.path, pin)?, None),
        };
        if let Some(n) = net {
            self.nets.merge(n, pin, window);
        }
        let site = match (net, window) {
            (None, _) => BoundNet::Absent,
            (Some(n), None) => BoundNet::Net(DigitalNetId(n as u32)),
            (Some(n), Some((element, 1))) if pin.element_count == 0 => BoundNet::ArrayElement { net: DigitalNetId(n as u32), element },
            (Some(n), Some((first, length))) => BoundNet::ArrayWindow { net: DigitalNetId(n as u32), first, length },
        };
        Ok((site, net))
    }

    /// A discrete `PORT` pin: the named net (or array net) it is given (for a `RECORD` pin, the stream net of that name), a
    /// window of an array net, a net of its own when open, nothing when open and `OPTIONAL`. The window is
    /// `(first, length)` for a window.
    fn discrete_port(&mut self, input: &mut InstanceInput<'_>, pin: &BindPin<'_>) -> Result<(Option<usize>, Option<(u64, u64)>)> {
        let (path, pname) = (input.path, pin.name);
        match input.port(pin.linkage.port_position()) {
            BindPort::Net(n) => match self.arrays.iter().find(|decl| decl.name == n) {
                Some(decl) if pin.element_count == decl.count => Ok((Some(self.nets.get_or_add_array(NetKey::Wire(n), decl, pin)), None)),
                Some(decl) => Err(Bind::error(path, format!("pin `{pname}` of {} elements bound to array net `{n}` of {} elements", pin.element_count, decl.count))),
                // a record stream's net is the stream's alone: one of that name is no design net (a unit's ports of one
                // member stream share it, and the member's own record pin would have made it under the same name)
                None if pin.has(DiscretePinFlag::RecordStream) => Ok((Some(self.nets.get_or_add(NetKey::RecordStream(n.clone()), &n, pin)), None)),
                None => Ok((Some(self.nets.get_or_add(NetKey::Wire(n.clone()), &n, pin)), None)),
            },
            BindPort::Window { net: n, first, length } => {
                let Some(decl) = self.arrays.iter().find(|decl| decl.name == n) else {
                    return Err(Bind::error(path, format!("pin `{pname}` bound to a window of `{n}`, which is no array net")));
                };
                if first.checked_add(length).is_none_or(|end| end > decl.count) || length == 0 {
                    return Err(Bind::error(path, format!("pin `{pname}` bound to elements {first}..+{length} of array net `{n}` of {} elements", decl.count)));
                }
                if length != pin.element_count.max(1) {
                    return Err(Bind::error(path, format!("pin `{pname}` of {} elements bound to a window of {length} elements of `{n}`", pin.element_count.max(1))));
                }
                Ok((Some(self.nets.get_or_add_array(NetKey::Wire(n), decl, pin)), Some((first, length))))
            }
            BindPort::Open if pin.is_optional() => Ok((None, None)),
            BindPort::Open => Ok((Some(self.nets.add(&format!("{path}.{pname}"), pin)), None)),
            BindPort::Node(_) => Err(Bind::error(path, format!("discrete pin `{pname}` bound to an analog node"))),
        }
    }

    /// A `PARAM` pin: a net of its own, seeded with the value given or the pin's `init`.
    fn parameter_pin(&mut self, input: &InstanceInput<'_>, pi: DiscretePinIndex, pin: &BindPin<'_>) -> usize {
        let (path, pname) = (input.path, pin.name);
        let seed = input.seeds.get(&pi).cloned().or_else(|| pin.initial_value.map(<[u8]>::to_vec));
        let n = self.nets.add(&format!("{path}.{pname}"), pin);
        if self.nets.specs[n].initial_value.is_empty() {
            self.nets.specs[n].initial_value = seed.unwrap_or_default();
        }
        self.nets.specs[n].param = true;
        self.params.insert((path.to_string(), pname.to_string()), DigitalNetId(n as u32));
        n
    }

    /// A `GLOBAL` pin: the one design-wide net of its constant (of its name for `NAMED`), seeded with the session's
    /// value; an analysis-kind global records the bytes that mean "this analysis runs". `None` for an `OPTIONAL`
    /// named global no session parameter sets.
    fn global_pin(&mut self, path: &str, pin: &BindPin<'_>) -> Result<Option<usize>> {
        let Some((key, name, seed)) = self.global_net(path, pin)? else { return Ok(None) };
        let n = self.nets.get_or_add(key, &name, pin);
        if self.nets.specs[n].initial_value.is_empty() {
            self.nets.specs[n].initial_value = seed.unwrap_or_default();
        }
        if let Some(analysis) = BindGlobals::analysis(pin.linkage.kind())
            && !self.analyses.iter().any(|(g, _, _)| *g == analysis)
        {
            let on = BindBound::flag_bytes(pin.layout, true).map_err(|e| Bind::error(path, format!("`{}`: {e}", pin.name)))?;
            self.analyses.push((analysis, DigitalNetId(n as u32), on));
        }
        Ok(Some(n))
    }

    /// The key, name and seed of the net of the global pin `pin`; `None` for an `OPTIONAL` named global no session
    /// parameter sets.
    fn global_net(&self, path: &str, pin: &BindPin<'_>) -> Result<Option<(NetKey, String, Option<Vec<u8>>)>> {
        let pname = pin.name;
        let seeded = |value: std::result::Result<Vec<u8>, String>| value.map(Some).map_err(|e| Bind::error(path, format!("`{pname}`: {e}")));
        let net = |name: &str, seed: Option<Vec<u8>>| Ok(Some((NetKey::Global(pin.linkage.kind()), name.to_string(), seed)));
        match pin.linkage.kind() {
            LinkageKind::Temperature => net("$temperature", seeded(ParamValue::Real(self.temperature).encode(pin.layout))?),
            LinkageKind::TemperatureGiven => net("$temperature_given", seeded(BindBound::flag_bytes(pin.layout, false))?),
            LinkageKind::Resolution => net("$resolution", seeded(ParamValue::Real(self.resolution).encode(pin.layout))?),
            LinkageKind::AnalysisDc => net("$dc", None),
            LinkageKind::AnalysisTransient => net("$tran", None),
            LinkageKind::AnalysisAc => net("$ac", None),
            LinkageKind::AnalysisNoise => net("$noise", None),
            LinkageKind::AnalysisDcSweep => net("$dc_sweep", None),
            LinkageKind::Start => net("$start", None),
            LinkageKind::Settle => net("$settle", None),
            _ => {
                let Some(value) = self.session.get(pname) else {
                    if pin.is_optional() {
                        return Ok(None);
                    }
                    return Err(Bind::error(path, format!("global `{pname}` names a session parameter nobody set")));
                };
                let bytes = value.encode_session(pin.layout).map_err(|e| Bind::error(path, format!("`{pname}`: {e}")))?;
                Ok(Some((NetKey::Session(pname.to_string()), format!("${pname}"), Some(bytes))))
            }
        }
    }

    /// Marks the nets the analog side reads, those only a variable of the host reads apart, and the crossing nets: the analog pins of
    /// each instance, in order.
    fn mark_analog_reads(&mut self, instances: &[InstanceBinding]) -> Result<Vec<PinTables<bool>>> {
        let mut analog_read: Vec<PinTables<bool>> = Vec::with_capacity(instances.len());
        for b in instances {
            let view = b.view()?;
            let read = b.analog_pins()?;
            for (net, read) in b.nets.discrete.iter().zip(&read.discrete) {
                if let Some(n) = net {
                    self.nets.specs[*n].analog_reads |= *read == AnalogPinUse::Solved;
                    self.nets.specs[*n].observed |= *read == AnalogPinUse::Observed;
                }
            }
            for (_, crossing) in view.crossings() {
                if let Some(Some(n)) = b.nets.get(PinPlace::Event(crossing.event_pin)) {
                    self.nets.specs[*n].crossing = true;
                }
            }
            analog_read.push(read.map(|reading| *reading != AnalogPinUse::Unread));
        }
        Ok(analog_read)
    }

    /// The samples analog and digital agree on: by instance, reaction and read order, the number of each continuous
    /// pin a reaction reads.
    fn sample_numbers(instances: &[InstanceBinding]) -> Result<HashMap<(usize, ContinuousPinIndex), SampleIndex>> {
        let mut sample_count = 0u32;
        let mut sample_of: HashMap<(usize, ContinuousPinIndex), SampleIndex> = HashMap::new();
        for (i, b) in instances.iter().enumerate() {
            let view = b.view()?;
            let outputs = OutputPins::of(&view);
            let pinned = view.continuous_pins().count();
            for (_, reaction) in view.reactions() {
                for typed in &reaction.reads {
                    let row = match typed.read.aspect() {
                        Aspect::ContinuousPinValue => Some(typed.read.index() as usize).filter(|row| b.sites.get(PinPlace::Continuous(ContinuousPinIndex::at(*row as u32))).is_some()),
                        // the output of a term is sampled through a pin of the digital plan after those of the shape
                        Aspect::TermOutput => outputs.position(typed.read.index() as usize).map(|at| pinned + at),
                        _ => None,
                    };
                    if let Some(row) = row {
                        sample_of.entry((i, ContinuousPinIndex::at(row as u32))).or_insert(SampleIndex(sample_count));
                        sample_count += 1;
                    }
                }
            }
        }
        Ok(sample_of)
    }

    /// The unknown, the net and the analog slot of each node the host may hold, added after every one of the instances'
    /// so that none of theirs moves, and the rows the assembly stamps for them.
    fn force_rows(&mut self, names: &mut NameMap) -> Vec<ForceRow> {
        let mut rows = Vec::with_capacity(self.forceable.len());
        for node in std::mem::take(&mut self.forceable) {
            let current = self.netlist.connect_branch(node.branch());
            let net = DigitalNetId(self.nets.specs.len() as u32);
            self.nets.specs.push(node.net());
            rows.push(ForceRow::new(node.node.clone(), current.clone(), names.slot_of(net, None).0));
            names.forces.push(BoundForce { node, current, net });
        }
        rows
    }

    /// Builds the two plans of the bound `instances`, the analog copy's slots and seeds, and the engines over them.
    fn finish(mut self, instances: Vec<InstanceBinding>, microsteps: usize, time_point_rule: TimePointRule) -> Result<BindBound> {
        let mut names = NameMap::default();
        let mut slice_layouts = HashMap::new();
        let units = self.fused_units(&instances, &mut slice_layouts)?;
        let analog_read = self.mark_analog_reads(&instances)?;
        let sample_of = Self::sample_numbers(&instances)?;
        let mut analog_instances = Vec::with_capacity(instances.len());
        let mut digital_instances = Vec::with_capacity(instances.len());
        for (i, b) in instances.into_iter().enumerate() {
            let (analog, digital) = b.into_plans(i, &analog_read[i], &sample_of, &mut names)?;
            analog_instances.push(analog);
            digital_instances.push(digital);
        }
        let forces = self.force_rows(&mut names);
        self.nets.check_seeds()?;
        self.nets.keep_elements(&self.arrays)?;
        names.nets = self.nets.named.iter().map(|(k, v)| (k.clone(), DigitalNetId(*v as u32))).collect();
        names.params = self.params;
        names.blocks = Arc::new(self.blocks);
        // an array net the analog side reads hands it the windows its slots hold, no more
        for (net, spec) in self.nets.specs.iter_mut().enumerate().filter(|(_, spec)| spec.count > 0) {
            spec.analog_windows = names.array_slots(DigitalNetId(net as u32), spec.count).into_iter().map(|(_, first, length)| (first, length)).collect();
        }
        let seeds: Vec<(u32, Vec<u8>)> = names
            .slot_nets
            .iter()
            .enumerate()
            .map(|(slot, id)| {
                let spec = &self.nets.specs[id.0 as usize];
                names.initial_slot_bytes(slot as u32, spec).map(|bytes| (slot as u32, bytes))
            })
            .collect::<Result<_>>()?;
        let analog_plan = AnalogPlan::bind(analog_instances, self.netlist)?.with_forces(forces);
        names.definitions = analog_plan.definitions().map(|(unknown, path, term)| (unknown, NameMap::flow_name(path, term))).collect();
        let digital_plan = DigitalPlan::bind_fused(self.nets.specs, digital_instances, TickResolution { seconds_per_tick: self.resolution, discrete_alone: false }, units)
            .map_err(|e| AnalogError::simple(SolverDomain::Digital, e.to_string()))?
            .with_params(Arc::clone(&names.blocks))
            .with_change_measures(&self.measures);
        let constant: Vec<bool> = names.slot_nets.iter().map(|net| digital_plan.is_parameter_net(*net)).collect();
        analog_plan.refuse_kernel_reads(&constant)?;
        let mut analog = Assembly::new(analog_plan);
        for (slot, init) in seeds {
            if !init.is_empty() {
                analog.set_discrete(slot, &init);
            }
        }
        let mut digital = EngineDigital::new(digital_plan, DigitalLimits { max_delta_cycles: microsteps, ..DigitalLimits::default() }, time_point_rule);
        // nothing continuous of its own: a run evaluates the variables of the host where what they read changes
        digital.land_on_observed(self.netlist.max_index().is_none() && !analog.reports());
        let (holds, vntol, branch_abstol, analyses) = (self.holds, self.vntol, self.branch_abstol, self.analyses);
        Ok(BindBound { analog, digital, names, holds, vntol, branch_abstol, analyses, host_writes: Vec::new(), host_changes: Vec::new(), sweep_solution: None, sweep_reasons: None, temperature: Vec::new(), microsteps, slice_layouts })
    }
}
