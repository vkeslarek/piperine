//! `FusedUnitPlan` (design.md §8.2): a fused domain as one device shape under the ABI. The pins come in a fixed
//! order: `registers` and `derived` (the flat state, private), one port per boundary input, one per boundary output and
//! one per member stream with an `emit` (each bound to the real net), the private `fault` and `trigger`, the private
//! `evaluate_fault` of a domain with definitions (the definition that faulted, which `evaluate` writes and nothing
//! reads but the engine, when the call fails) and its private `replay` (the definitions `evaluate` runs alone when the
//! engine replays a failed call on a copy of its store; zero in every call of a run), the global pins the members
//! read, and the parameter
//! `pass_limit`. Two digital functions, because a function that reads a
//! change writes only firings (ABI §7.3 condition 1): `evaluate` runs the definitions and writes `derived` and the
//! outputs they drive; `events` runs the event heads and fires `trigger`. One reaction `react`, whose commit sites are
//! 0 `registers`, 1 `fault`, then one per member statement that commits a boundary output, then one per member `emit`, in
//! the order of `FusedSites`: a statement of the unit stands for one statement of the source (part IV §12.1.4). A domain with no member reaction (a combinational one) has no `events`, no reaction, and no
//! `registers`, `fault` or `trigger`; a domain with no definition has no `evaluate`.

use std::collections::{BTreeMap, BTreeSet};

use piperine_abi::layout::{BIT, F64};
use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, aspect, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{DiscretePinIndex, EventPinIndex};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, Write,
};
use piperine_ir::{InstanceId, TypeConstant, ValueAnalysisKind};

use crate::digital::RecordLayout;
use crate::error::PlanError;
use crate::fusion::FusedDomainPlan;
use crate::fusion::nets::{FusedNet, FusionInputs};
use crate::fusion::order::FusedSites;
use crate::fusion::state::{BoundaryInput, BoundarySource, FusedState, ReadAspects, SlotWriter};
use crate::pin::PinLayout;
use crate::plan::{BodyPlan, PlanSource};

/// The net a port of the unit is bound to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitPinBinding {
    /// A net of the design, or a member's private carrier.
    Net(FusedNet),
    /// The net of a member's param.
    Param {
        /// The member.
        instance: InstanceId,
        /// The param's index in its body.
        param: u32,
    },
    /// A member's record net: its stream `stream`.
    Record {
        /// The member.
        instance: InstanceId,
        /// The stream's index in its body.
        stream: u32,
    },
}

/// A global value the members read, with a pin of its own linkage on the unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlobalPin {
    /// The run's temperature.
    Temperature,
    /// Whether the run set its temperature.
    TemperatureGiven,
    /// Whether the running analysis is of this kind.
    Analysis(ValueAnalysisKind),
}

/// What the members read beside the nets: the ambient values and the global pins, by function and by reaction.
#[derive(Debug, Default)]
struct MemberAmbientReads {
    function: BTreeSet<MemberAmbientRead>,
    reaction: BTreeSet<MemberAmbientRead>,
}

/// One value the members read that is no net of theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MemberAmbientRead {
    /// An ambient aspect with no table (`TIME`, `EQUILIBRIUM`, `FREQUENCY`, `MINIMUM_CONDUCTANCE`, `SOURCE_SCALE`).
    Ambient(u32),
    /// A global pin.
    Global(GlobalPin),
}

impl MemberAmbientRead {
    /// The ambient value or global pin `source` names; `None` for a net, a param or a member's own event.
    fn of(source: PlanSource) -> Option<MemberAmbientRead> {
        match source {
            PlanSource::Time => Some(MemberAmbientRead::Ambient(aspect::TIME)),
            PlanSource::Static => Some(MemberAmbientRead::Ambient(aspect::EQUILIBRIUM)),
            PlanSource::Frequency => Some(MemberAmbientRead::Ambient(aspect::FREQUENCY)),
            PlanSource::Gmin => Some(MemberAmbientRead::Ambient(aspect::MINIMUM_CONDUCTANCE)),
            PlanSource::SourceScale => Some(MemberAmbientRead::Ambient(aspect::SOURCE_SCALE)),
            PlanSource::Temperature => Some(MemberAmbientRead::Global(GlobalPin::Temperature)),
            PlanSource::TemperatureGiven => Some(MemberAmbientRead::Global(GlobalPin::TemperatureGiven)),
            PlanSource::Analysis(kind) => Some(MemberAmbientRead::Global(GlobalPin::Analysis(kind))),
            _ => None,
        }
    }

    /// The read of an ambient aspect.
    fn ambient(at: u32) -> Read {
        match at {
            aspect::TIME => Read::time(),
            aspect::EQUILIBRIUM => Read::equilibrium(),
            aspect::FREQUENCY => Read::frequency(),
            aspect::MINIMUM_CONDUCTANCE => Read::minimum_conductance(),
            _ => Read::source_scale(),
        }
    }
}

impl MemberAmbientReads {
    /// What the members of `plan` read beside the nets, split by their digital functions and their reactions.
    fn of(inputs: &FusionInputs<'_>, plan: &FusedDomainPlan) -> MemberAmbientReads {
        let mut reads = MemberAmbientReads::default();
        for member in &plan.domain.members {
            let Some(body) = inputs.plan_of(*member) else { continue };
            reads.function.extend(body.digital_reads().filter_map(|r| MemberAmbientRead::of(*r)));
            reads.reaction.extend(body.reactions().iter().flat_map(|r| r.reads.iter()).filter_map(|r| MemberAmbientRead::of(*r)));
        }
        reads
    }

    /// The global pins either side reads, each once.
    fn globals(&self) -> BTreeSet<GlobalPin> {
        self.function.iter().chain(&self.reaction).filter_map(|r| if let MemberAmbientRead::Global(g) = r { Some(*g) } else { None }).collect()
    }
}

/// A discrete pin of the unit that carries a value the members read or write, with the aspects read of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValuePin {
    /// The pin.
    pub index: DiscretePinIndex,
    /// The aspects the members read of its net.
    pub aspects: ReadAspects,
}

/// The pins of a unit, in the order they are added: what the generated unit reads and writes by index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FusedUnitPins {
    /// `registers`, when the domain reacts.
    pub registers: Option<DiscretePinIndex>,
    /// `derived`, when the domain has definition slots.
    pub derived: Option<DiscretePinIndex>,
    /// One port per boundary input, in `FusedBoundary::inputs` order.
    pub inputs: Vec<ValuePin>,
    /// One port per boundary output, in `FusedBoundary::outputs` order, with its writer.
    pub outputs: Vec<(ValuePin, SlotWriter)>,
    /// One `RECORD` port per site of `FusedSites`, in site order.
    pub records: Vec<DiscretePinIndex>,
    /// `fault`, when the domain reacts.
    pub fault: Option<DiscretePinIndex>,
    /// `trigger`, when the domain reacts.
    pub trigger: Option<EventPinIndex>,
    /// `evaluate_fault`, when the domain has definitions.
    pub evaluate_fault: Option<DiscretePinIndex>,
    /// `replay`, when the domain has definitions: `evaluate`'s last read.
    pub replay: Option<DiscretePinIndex>,
    /// The global pins the members read.
    pub globals: Vec<(GlobalPin, DiscretePinIndex)>,
    /// `pass_limit`, when the domain reacts.
    pub pass_limit: Option<DiscretePinIndex>,
}

/// A domain as one device: its shape, the builder that froze it, its pins and the net each port is bound to.
#[derive(Clone, Debug)]
pub struct FusedUnitPlan {
    /// The unit's shape, valid under the ABI (it froze).
    pub shape: SharedShape,
    /// The builder the shape froze from: what a printer prints again.
    pub builder: std::sync::Arc<ShapeBuilder>,
    /// The unit's pins by role.
    pub pins: FusedUnitPins,
    /// The net each port is bound to, by port position.
    pub ports: Vec<UnitPinBinding>,
}

impl FusedUnitPlan {
    /// The name of the function of the definitions.
    pub const EVALUATE: &'static str = "evaluate";
    /// The name of the function of the event heads.
    pub const EVENTS: &'static str = "events";
    /// The name of the reaction.
    pub const REACT: &'static str = "react";
    /// The name of the parameter that bounds the passes of one call.
    pub const PASS_LIMIT: &'static str = "pass_limit";
    /// The name of the pin that names the definition that faulted.
    pub const EVALUATE_FAULT: &'static str = "evaluate_fault";
    /// The name of the pin that marks the definitions `evaluate` runs alone in a replay.
    pub const REPLAY: &'static str = "replay";

    /// The unit of `plan`, a domain of the design `inputs` reads; refused when the shape does not freeze.
    pub fn of(inputs: &FusionInputs<'_>, plan: &FusedDomainPlan) -> Result<FusedUnitPlan, PlanError> {
        let reacts = !plan.schedule.reactions.is_empty();
        let ambient = MemberAmbientReads::of(inputs, plan);
        let mut builder = ShapeBuilder::new();
        let mut ports = Vec::new();
        let pins = Self::pins(inputs, plan, reacts, &ambient, &mut builder, &mut ports)?;
        let evaluate = Self::evaluate(&builder, &pins, &ambient, &Self::inputs_of_definitions(inputs, plan));
        if !evaluate.writes.is_empty() {
            builder.function(evaluate);
        }
        if reacts {
            builder.function(Self::events(&builder, &pins, &ambient));
            builder.reaction(Self::react(&builder, &pins, &ambient, &plan.sites));
        }
        let name = Self::name(inputs, plan);
        let shape = builder.freeze().map_err(|refused| PlanError::new(&name, format!("the unit's shape is refused: {refused}")))?;
        Ok(FusedUnitPlan { shape, builder: std::sync::Arc::new(builder), pins, ports })
    }

    /// The name of the unit in an error: its first member's path.
    fn name(inputs: &FusionInputs<'_>, plan: &FusedDomainPlan) -> String {
        plan.domain.members.first().map_or_else(|| "fused unit".to_string(), |m| format!("fused unit of {}", inputs.ir.instance(*m).path()))
    }

    /// A private byte block of `size` bytes at `align`, initially `initial`.
    fn block(builder: &mut ShapeBuilder, name: &str, (size, align): (u32, u32), initial: Option<&[u8]>) -> DiscretePinIndex {
        let fields = [ShapeField { name: Str::from_str("bytes"), leaf: leaf::U8, offset: 0, count: size }];
        let layout = ShapeLayout { size, align, fields: List::from_slice(if size == 0 { &fields[..0] } else { &fields }) };
        let pin = DiscretePinSpecification::new(name, &layout, Linkage::private());
        builder.discrete_pin(match initial {
            Some(bytes) => pin.initial_value(bytes),
            None => pin,
        })
    }

    /// Adds every pin in the fixed order; `ports` gets the binding of each port as it is added.
    fn pins(inputs: &FusionInputs<'_>, plan: &FusedDomainPlan, reacts: bool, ambient: &MemberAmbientReads, builder: &mut ShapeBuilder, ports: &mut Vec<UnitPinBinding>) -> Result<FusedUnitPins, PlanError> {
        let state = &plan.state;
        let seeds = FusedState::seeds(inputs);
        let mut pins = FusedUnitPins::default();
        if reacts {
            let initial = state.initial_registers();
            let align = state.registers.iter().chain(&state.register_previous).map(|s| s.align).max().unwrap_or(1);
            pins.registers = Some(Self::block(builder, "registers", (state.registers_size, align), Some(&initial)));
        }
        if state.derived_pin_size > 0 {
            let align = state.derived.iter().chain(&state.derived_previous).map(|s| s.align).max().unwrap_or(1);
            pins.derived = Some(Self::block(builder, "derived", (state.derived_pin_size, align), None));
        }
        for input in &plan.boundary.inputs {
            let (binding, layout, initial) = Self::input_value(inputs, &seeds, input.source)?;
            pins.inputs.push(ValuePin { index: Self::port(builder, ports, (&input.name, &layout, initial.as_deref()), binding), aspects: input.aspects });
        }
        for output in &plan.boundary.outputs {
            let (binding, layout, initial) = Self::input_value(inputs, &seeds, BoundarySource::Net(output.net))?;
            pins.outputs.push((ValuePin { index: Self::port(builder, ports, (&output.name, &layout, initial.as_deref()), binding), aspects: output.aspects }, output.writer));
        }
        for site in &plan.sites.sites {
            pins.records.push(Self::record_port(inputs, builder, ports, site.member, &site.record_pin)?);
        }
        if reacts {
            pins.fault = Some(Self::fault_pin(builder));
            pins.trigger = Some(builder.event_pin(EventPinSpecification::new("trigger", Linkage::private())));
        }
        if state.derived_pin_size > 0 || plan.boundary.outputs.iter().any(|output| output.writer == SlotWriter::Definition) {
            pins.evaluate_fault = Some(Self::member_pin(builder, Self::EVALUATE_FAULT));
            pins.replay = Some(Self::replay_pin(builder, plan.order.definitions.len()));
        }
        pins.globals = ambient.globals().into_iter().map(|global| (global, Self::global_pin(builder, global))).collect();
        if reacts {
            let fields = [ShapeField { name: Str::from_str(Self::PASS_LIMIT), leaf: leaf::U32, offset: 0, count: 1 }];
            let layout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&fields) };
            pins.pass_limit = Some(builder.discrete_pin(DiscretePinSpecification::new(Self::PASS_LIMIT, &layout, Linkage::parameter())));
        }
        Ok(pins)
    }

    /// The private `QUIET` pin `fault`: the ordinal of the member whose code faulted (design.md §8.5).
    fn fault_pin(builder: &mut ShapeBuilder) -> DiscretePinIndex {
        Self::member_pin(builder, "fault")
    }

    /// A private `QUIET` pin `name` that holds one member: `fault`, which `react` commits the ordinal of the member
    /// whose reaction faulted through, and `evaluate_fault`, which `evaluate` writes one more than the position in the
    /// static order of the definition that faulted into (0, the pin's first value, names none).
    fn member_pin(builder: &mut ShapeBuilder, name: &str) -> DiscretePinIndex {
        let fields = [ShapeField { name: Str::from_str("member"), leaf: leaf::U32, offset: 0, count: 1 }];
        let layout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&fields) };
        builder.discrete_pin(DiscretePinSpecification::new(name, &layout, Linkage::private()).flag(DiscretePinFlag::Untracked))
    }

    /// The private pin `replay` of a domain of `definitions` definitions, which `evaluate` reads last and nothing writes:
    /// zero in every call of a run. When a call of the unit fails, the engine replays the evaluation on a copy of its
    /// store, and runs each definition alone by setting it there: a nonzero `asked`, and in `marks` bit `p % 8` of
    /// byte `p / 8` set for each definition at position `p` of the static order the call runs (the definition and those
    /// that run before it when nothing is fused). The pin is tracked (`evaluate` reads it, ABI §7.3 condition 2).
    fn replay_pin(builder: &mut ShapeBuilder, definitions: usize) -> DiscretePinIndex {
        let marks = 4 * definitions.div_ceil(32) as u32;
        let fields = [
            ShapeField { name: Str::from_str("asked"), leaf: leaf::U32, offset: 0, count: 1 },
            ShapeField { name: Str::from_str("marks"), leaf: leaf::U8, offset: 4, count: marks },
        ];
        let layout = ShapeLayout { size: 4 + marks, align: 4, fields: List::from_slice(if marks == 0 { &fields[..1] } else { &fields }) };
        builder.discrete_pin(DiscretePinSpecification::new(Self::REPLAY, &layout, Linkage::private()))
    }

    /// The binding, layout and initial value of the net or param `source`; `seeds` holds each design net's initial value.
    fn input_value(inputs: &FusionInputs<'_>, seeds: &BTreeMap<FusedNet, TypeConstant>, source: BoundarySource) -> Result<(UnitPinBinding, PinLayout, Option<Vec<u8>>), PlanError> {
        let ir = inputs.ir;
        let (binding, value_type, initial) = match source {
            BoundarySource::Net(net) => {
                let (value_type, initial) = FusedState::type_and_initial(ir, seeds, &net);
                (UnitPinBinding::Net(net), value_type, initial)
            }
            BoundarySource::Param { instance, param } => {
                let body = ir.instance(instance).body();
                let value_type = body.params().get(param as usize).map(|p| p.value_type.clone());
                let value_type = value_type.ok_or_else(|| PlanError::new(body.name(), format!("param {param} is out of range")))?;
                (UnitPinBinding::Param { instance, param }, value_type, None)
            }
        };
        let layout = PinLayout::in_ir(ir, &value_type).ok_or_else(|| PlanError::new("fused unit", format!("{source:?} holds a type no pin holds")))?;
        let initial = initial.and_then(|value| PinLayout::bytes_in(ir, &value_type, value));
        Ok((binding, layout, initial))
    }

    /// Adds a port named `name` of `layout` with `initial`, bound to `binding`.
    fn port(builder: &mut ShapeBuilder, ports: &mut Vec<UnitPinBinding>, (name, layout, initial): (&str, &PinLayout, Option<&[u8]>), binding: UnitPinBinding) -> DiscretePinIndex {
        let fields = layout.fields();
        let shape_layout = layout.layout(&fields);
        let pin = DiscretePinSpecification::new(name, &shape_layout, Linkage::port(ports.len() as u32));
        ports.push(binding);
        builder.discrete_pin(match initial {
            Some(bytes) => pin.initial_value(bytes),
            None => pin,
        })
    }

    /// Adds the `RECORD` port of the stream of `member` whose record pin is `name` (`{member path}.{stream}`).
    fn record_port(inputs: &FusionInputs<'_>, builder: &mut ShapeBuilder, ports: &mut Vec<UnitPinBinding>, member: InstanceId, name: &str) -> Result<DiscretePinIndex, PlanError> {
        let instance = inputs.ir.instance(member);
        let body = instance.body();
        let stream_name = name.strip_prefix(&format!("{}.", instance.path())).unwrap_or(name);
        let found = body.streams().iter().enumerate().find(|(_, s)| s.name == stream_name);
        let (stream, held) = found.ok_or_else(|| PlanError::new(body.name(), format!("no stream {stream_name}")))?;
        let record = RecordLayout::in_ir(inputs.ir, held).ok_or_else(|| PlanError::new(body.name(), format!("stream {stream_name} holds a field no pin holds")))?;
        let fields = record.abi_fields();
        let layout = ShapeLayout { size: record.size, align: record.align, fields: List::from_slice(&fields) };
        let pin = DiscretePinSpecification::new(name, &layout, Linkage::port(ports.len() as u32)).flag(DiscretePinFlag::RecordStream);
        ports.push(UnitPinBinding::Record { instance: member, stream: stream as u32 });
        Ok(builder.discrete_pin(pin))
    }

    /// Adds the pin of a global value, with the linkage and the name a body's own plan gives it.
    fn global_pin(builder: &mut ShapeBuilder, global: GlobalPin) -> DiscretePinIndex {
        let (name, layout, linkage) = match global {
            GlobalPin::Temperature => ("temperature", &F64, Linkage::temperature()),
            GlobalPin::TemperatureGiven => ("temperature_given", &BIT, Linkage::temperature_given()),
            GlobalPin::Analysis(kind) => {
                let (linkage, name) = BodyPlan::analysis_pin(kind);
                (name, &BIT, linkage)
            }
        };
        builder.discrete_pin(DiscretePinSpecification::new(name, layout, linkage))
    }

    /// The reads of a value pin, one per aspect read, in the order `VALUE`, `PREVIOUS`, `CHANGED`; with `changes`
    /// false, no `CHANGED` (a function that writes a value).
    fn value_reads(pin: &ValuePin, changes: bool) -> Vec<Read> {
        let mut reads = Vec::new();
        if pin.aspects.value || !(pin.aspects.previous || pin.aspects.changed) {
            reads.push(Read::discrete_pin_value(pin.index));
        }
        if pin.aspects.previous {
            reads.push(Read::discrete_pin_previous(pin.index));
        }
        if pin.aspects.changed && changes {
            reads.push(Read::discrete_pin_changed(pin.index));
        }
        reads
    }

    /// The three aspects of a state pin.
    fn every_aspect(pin: DiscretePinIndex) -> [Read; 3] {
        [Read::discrete_pin_value(pin), Read::discrete_pin_previous(pin), Read::discrete_pin_changed(pin)]
    }

    /// What the event heads read: `registers` and `derived` with their three aspects, each boundary input and each
    /// output a member reads with its aspects.
    fn event_reads(pins: &FusedUnitPins) -> Vec<Read> {
        let mut reads: Vec<Read> = pins.registers.iter().chain(&pins.derived).flat_map(|pin| Self::every_aspect(*pin)).collect();
        reads.extend(pins.inputs.iter().flat_map(|pin| Self::value_reads(pin, true)));
        reads.extend(pins.outputs.iter().filter(|(pin, _)| pin.aspects != ReadAspects::default()).flat_map(|(pin, _)| Self::value_reads(pin, true)));
        reads
    }

    /// The reads of the ambient values and global pins in `reads`.
    fn ambient_reads<'a>(reads: &'a BTreeSet<MemberAmbientRead>, pins: &'a FusedUnitPins) -> impl Iterator<Item = Read> + 'a {
        reads.iter().filter_map(|read| match read {
            MemberAmbientRead::Ambient(at) => Some(MemberAmbientRead::ambient(*at)),
            MemberAmbientRead::Global(global) => pins.globals.iter().find(|(g, _)| g == global).map(|(_, pin)| Read::discrete_pin_value(*pin)),
        })
    }

    /// Per boundary input of `plan`, whether a definition of a member reads it: a param (a host writes it, no function
    /// does), or a net some member definition reads. An input only a member reaction or event head reads is no read of
    /// `evaluate`: the engine orders the functions by the reads they declare (ABI §9.1), and a read the definitions do
    /// not make would close a loop through an unfused definition that the members, run one by one, do not have.
    fn inputs_of_definitions(inputs: &FusionInputs<'_>, plan: &FusedDomainPlan) -> Vec<bool> {
        let members = plan.domain.members.iter().map(|member| inputs.usage.instance(*member));
        let read: BTreeSet<FusedNet> = members.flat_map(|nets| nets.functions.iter().filter(|function| function.definition)).flat_map(|function| function.reads.iter().copied()).collect();
        let reads = |input: &BoundaryInput| match input.source {
            BoundarySource::Param { .. } => true,
            BoundarySource::Net(net) => read.contains(&net),
        };
        plan.boundary.inputs.iter().map(reads).collect()
    }

    /// The function `evaluate`: reads `registers`, each boundary input a definition reads (`of_definitions`, by input)
    /// and each output the reaction commits that a member reads (`VALUE` and `PREVIOUS`; a definition reads no
    /// change), the ambient values the member functions read, and last `replay`; writes `derived` and the outputs the
    /// definitions drive, then `evaluate_fault`, which it leaves as it is unless a definition faults.
    fn evaluate<'a>(builder: &ShapeBuilder, pins: &FusedUnitPins, ambient: &MemberAmbientReads, of_definitions: &[bool]) -> FunctionSpecification<'a> {
        let mut function = FunctionSpecification::new(Self::EVALUATE);
        let mut reads: Vec<Read> = pins.registers.map(Read::discrete_pin_value).into_iter().collect();
        reads.extend(pins.inputs.iter().zip(of_definitions).filter(|(_, read)| **read).flat_map(|(pin, _)| Self::value_reads(pin, false)));
        reads.extend(pins.outputs.iter().filter(|(pin, writer)| *writer == SlotWriter::Register && pin.aspects != ReadAspects::default()).flat_map(|(pin, _)| Self::value_reads(pin, false)));
        reads.extend(Self::ambient_reads(&ambient.function, pins));
        reads.extend(pins.replay.map(Read::discrete_pin_value));
        for read in reads {
            function.read_bytes(read, builder.read_length(read).unwrap_or(0));
        }
        let mut writes: Vec<Write> = pins.derived.map(Write::discrete_pin_value).into_iter().collect();
        writes.extend(pins.outputs.iter().filter(|(_, writer)| *writer == SlotWriter::Definition).map(|(pin, _)| Write::discrete_pin_value(pin.index)));
        writes.extend(pins.evaluate_fault.map(Write::discrete_pin_value));
        for write in writes {
            function.write_bytes(write, builder.write_length(write).unwrap_or(0));
        }
        function
    }

    /// The function `events`: reads what the event heads read and the ambient values the member functions read; fires
    /// `trigger` when a member reaction is triggered.
    fn events<'a>(builder: &ShapeBuilder, pins: &FusedUnitPins, ambient: &MemberAmbientReads) -> FunctionSpecification<'a> {
        let mut function = FunctionSpecification::new(Self::EVENTS);
        let reads = Self::event_reads(pins).into_iter().chain(Self::ambient_reads(&ambient.function, pins));
        for read in reads.collect::<Vec<_>>() {
            function.read_bytes(read, builder.read_length(read).unwrap_or(0));
        }
        if let Some(write) = pins.trigger.map(Write::event_pin_fired) {
            function.write_bytes(write, builder.write_length(write).unwrap_or(0));
        }
        function
    }

    /// The reaction `react`, on `trigger`: reads what the event heads read (it finds which member reactions run, and
    /// runs the later passes of a closed domain), `pass_limit` and the ambient values the member reactions read; commits through 0 `registers`, 1 `fault`,
    /// then each commit of a member to an output, one site per member statement (`FusedSites::commits`), then each record.
    fn react<'a>(builder: &ShapeBuilder, pins: &FusedUnitPins, ambient: &MemberAmbientReads, member_sites: &FusedSites) -> ReactionSpecification<'a> {
        let mut reaction = ReactionSpecification::new(Self::REACT);
        reaction.triggering_events.extend(pins.trigger);
        let mut reads = Self::event_reads(pins);
        reads.extend(pins.pass_limit.map(Read::discrete_pin_value));
        reads.extend(Self::ambient_reads(&ambient.reaction, pins));
        for read in reads {
            reaction.read_bytes(read, builder.read_length(read).unwrap_or(0));
        }
        let whole = |pin: DiscretePinIndex| CommitSiteSpecification::discrete_pin(pin, 0, builder.write_length(Write::discrete_pin_value(pin)).unwrap_or(0));
        let mut sites: Vec<CommitSiteSpecification> = pins.registers.iter().chain(&pins.fault).map(|pin| whole(*pin)).collect();
        // over the whole output, as a pass keeps a commit by its place in the output
        sites.extend(member_sites.commits.iter().map(|site| whole(pins.outputs[site.output].0.index)));
        sites.extend(pins.records.iter().map(|pin| whole(*pin)));
        for site in sites {
            reaction.commit_site(site);
        }
        reaction
    }
}
