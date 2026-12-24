//! `FusedBoundary` and `FusedState` (design.md §8.2): which nets of a domain are its own and which cross its edge, and
//! the flat layout of its own nets in two pins. A net has one writer kind, so the state is `registers` (every internal
//! net a member reaction commits, a previous slot for each one a member reads the `PREVIOUS` of, then the commit mask)
//! and `derived` (every internal net a member definition writes, in the order given, a previous slot for each one a
//! member reads the `PREVIOUS` of: the pin; then one `changed` byte per internal net a member reads the `CHANGED` of
//! and one trigger byte per member reaction: the unit's scratch, past the pin's end).

use std::collections::{BTreeMap, BTreeSet};

use piperine_abi::raw::aspect;
use piperine_ir::{CarrierRole, InstanceId, Ir, StartItem, TypeConstant, ValueType};

use crate::fusion::grouping::FusedDomain;
use crate::fusion::nets::{FusedNet, FusionInputs};
use crate::pin::PinLayout;
use crate::plan::PlanSource;

/// Who writes a net of a domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotWriter {
    /// A member reaction commits it.
    Register,
    /// A member definition writes it.
    Definition,
}

/// The aspects of a net the members read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadAspects {
    /// Its `VALUE`.
    pub value: bool,
    /// Its `PREVIOUS`.
    pub previous: bool,
    /// Its `CHANGED` byte.
    pub changed: bool,
}

impl ReadAspects {
    /// These aspects and the one `at` names (`aspect::DISCRETE_PIN_*`).
    fn with(self, at: u32) -> ReadAspects {
        match at {
            aspect::DISCRETE_PIN_PREVIOUS => ReadAspects { previous: true, ..self },
            aspect::DISCRETE_PIN_CHANGED => ReadAspects { changed: true, ..self },
            _ => ReadAspects { value: true, ..self },
        }
    }
}

/// Where a boundary input of a domain comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BoundarySource {
    /// A net the members read and no member writes.
    Net(FusedNet),
    /// A param of a member.
    Param {
        /// The member.
        instance: InstanceId,
        /// The param's index in the member's body.
        param: u32,
    },
}

/// A value read by the members from outside the domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundaryInput {
    /// Where it comes from.
    pub source: BoundarySource,
    /// The net's path, or the member's path and the param's name.
    pub name: String,
    /// The aspects the members read of it.
    pub aspects: ReadAspects,
}

/// A net a member writes that something outside the domain reads (or a port of the design).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundaryOutput {
    /// The net.
    pub net: FusedNet,
    /// Its path.
    pub name: String,
    /// Whether the function writes it or the reaction commits it.
    pub writer: SlotWriter,
    /// The aspects the members themselves read of it.
    pub aspects: ReadAspects,
}

/// The edge of a domain: its internal nets, and what crosses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedBoundary {
    /// The nets a member writes whose every reader and writer is a member, sorted.
    pub internal: Vec<FusedNet>,
    /// The values read from outside: nets in net order, then params in member and param order.
    pub inputs: Vec<BoundaryInput>,
    /// The nets written for outside, in net order.
    pub outputs: Vec<BoundaryOutput>,
}

/// What the members of a domain read, by net, and the params they read.
#[derive(Clone, Debug, Default)]
struct MemberReads {
    nets: BTreeMap<FusedNet, ReadAspects>,
    params: BTreeMap<(InstanceId, u32), ReadAspects>,
}

impl MemberReads {
    /// Every read of a digital function or a reaction of the members of `domain`, and each param a carrier of a member starts at,
    /// which no function reads: the solver does when an analysis starts, from the net of the unit's port.
    fn of(inputs: &FusionInputs<'_>, domain: &FusedDomain) -> MemberReads {
        let mut reads = MemberReads::default();
        for member in &domain.members {
            let instance = inputs.ir.instance(*member);
            let Some(plan) = inputs.plan_of(*member) else { continue };
            for start in instance.body().live_starts() {
                reads.params.entry((*member, start.param)).or_default();
            }
            for read in plan.digital_reads().chain(plan.reactions().iter().flat_map(|r| r.reads.iter())) {
                reads.add(instance, *read);
            }
        }
        reads
    }

    /// Notes one read of `instance`.
    fn add(&mut self, instance: piperine_ir::InstanceHandle<'_>, read: PlanSource) {
        let carrier = |c: u32, at: u32| (FusedNet::of(instance, c), at);
        let (net, at) = match read {
            PlanSource::Carrier(c) => carrier(c, aspect::DISCRETE_PIN_VALUE),
            PlanSource::CarrierPrevious(c) => carrier(c, aspect::DISCRETE_PIN_PREVIOUS),
            PlanSource::CarrierChanged(c) => carrier(c, aspect::DISCRETE_PIN_CHANGED),
            PlanSource::Param(p) => return self.add_param(instance.id(), p, aspect::DISCRETE_PIN_VALUE),
            PlanSource::ParamPrevious(p) => return self.add_param(instance.id(), p, aspect::DISCRETE_PIN_PREVIOUS),
            PlanSource::ParamChanged(p) => return self.add_param(instance.id(), p, aspect::DISCRETE_PIN_CHANGED),
            _ => return,
        };
        let held = self.nets.entry(net).or_default();
        *held = held.with(at);
    }

    /// Notes a read of param `param` of `instance`.
    fn add_param(&mut self, instance: InstanceId, param: u32, at: u32) {
        let held = self.params.entry((instance, param)).or_default();
        *held = held.with(at);
    }
}

impl FusedBoundary {
    /// The edge of `domain`, whose nets `usage` says who reads and writes.
    pub fn of(inputs: &FusionInputs<'_>, domain: &FusedDomain) -> FusedBoundary {
        let (ir, usage) = (inputs.ir, inputs.usage);
        let reads = MemberReads::of(inputs, domain);
        let mut written: BTreeMap<FusedNet, SlotWriter> = BTreeMap::new();
        for member in &domain.members {
            usage.instance(*member).commits.iter().for_each(|net| {
                written.insert(*net, SlotWriter::Register);
            });
            usage.instance(*member).defines.iter().for_each(|net| {
                written.insert(*net, SlotWriter::Definition);
            });
        }
        let outside_use = Self::used_outside(ir, usage, domain);
        let internal: Vec<FusedNet> = written.keys().filter(|net| !outside_use.contains(net)).copied().collect();
        let outputs = written
            .iter()
            .filter(|(net, _)| outside_use.contains(net))
            .map(|(net, writer)| BoundaryOutput { net: *net, name: net.path(ir), writer: *writer, aspects: reads.nets.get(net).copied().unwrap_or_default() })
            .collect();
        let nets = reads.nets.iter().filter(|(net, _)| !written.contains_key(net)).map(|(net, aspects)| BoundaryInput { source: BoundarySource::Net(*net), name: net.path(ir), aspects: *aspects });
        let params = reads.params.iter().map(|((instance, param), aspects)| {
            let held = ir.instance(*instance);
            let name = held.body().params().get(*param as usize).map_or("?", |p| p.name.as_str());
            BoundaryInput { source: BoundarySource::Param { instance: *instance, param: *param }, name: format!("{}.{name}", held.path()), aspects: *aspects }
        });
        FusedBoundary { internal, inputs: nets.chain(params).collect(), outputs }
    }

    /// The nets something outside the domain reads or writes, the ports of the design (an `in` or `out` carrier of the top),
    /// which the host reaches, and the nets that start at a param, which the solver starts by name: a slot of the unit's state
    /// starts at bytes of its shape.
    fn used_outside(ir: &Ir, usage: &crate::fusion::nets::NetUsage, domain: &FusedDomain) -> BTreeSet<FusedNet> {
        let mut used: BTreeSet<FusedNet> = BTreeSet::new();
        for instance in ir.instances().filter(|i| !domain.holds(i.id())) {
            let nets = usage.instance(instance.id());
            used.extend(nets.reads.iter().chain(&nets.analog_reads).chain(&nets.defines).chain(&nets.commits).copied());
        }
        let top = ir.top();
        let ports = top.body().carriers().iter().enumerate().filter(|(_, c)| matches!(c.role, CarrierRole::In | CarrierRole::Out));
        used.extend(ports.map(|(c, _)| FusedNet::of(top, c as u32)));
        used.extend(domain.members.iter().flat_map(|member| Self::started_at_params(ir.instance(*member))));
        used
    }

    /// The nets of `instance` that start at a param of its.
    fn started_at_params(instance: piperine_ir::InstanceHandle<'_>) -> impl Iterator<Item = FusedNet> {
        instance.body().live_starts().iter().filter_map(move |start| match start.item {
            StartItem::Carrier(carrier) => Some(FusedNet::of(instance, carrier)),
            StartItem::Node(_) => None,
        })
    }

    /// Whether `net` is internal to the domain.
    pub fn is_internal(&self, net: &FusedNet) -> bool {
        self.internal.binary_search(net).is_ok()
    }
}

/// One slot of a state pin: a net (or its previous value) as a byte range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedSlot {
    /// The net it holds.
    pub net: FusedNet,
    /// The net's path, the name a host and a probe read it by.
    pub name: String,
    /// Its first byte in the pin.
    pub offset: u32,
    /// Its length in bytes.
    pub length: u32,
    /// Its alignment.
    pub align: u32,
    /// The bytes of the net's initial value, if it has one.
    pub initial: Option<Vec<u8>>,
    /// Who writes the net.
    pub writer: SlotWriter,
}

/// One byte of the `derived` pin and what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateByte<T> {
    /// What the byte is about.
    pub about: T,
    /// Its offset in the pin.
    pub offset: u32,
}

/// A reaction of a member: the trigger byte's subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MemberReaction {
    /// The member.
    pub instance: InstanceId,
    /// The reaction's index in the member's plan.
    pub reaction: u32,
}

/// The flat state of a domain: the layout of `registers` and `derived`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedState {
    /// The register slots, in the order the members commit them first.
    pub registers: Vec<FusedSlot>,
    /// The previous slot of each register a member reads the `PREVIOUS` of, in register order.
    pub register_previous: Vec<FusedSlot>,
    /// The commit mask: its first byte and length (one bit per register slot, in register order).
    pub mask: (u32, u32),
    /// The size of `registers`.
    pub registers_size: u32,
    /// The definition slots, in the order of the definitions given.
    pub derived: Vec<FusedSlot>,
    /// The previous slot of each derived net a member reads the `PREVIOUS` of, in derived order.
    pub derived_previous: Vec<FusedSlot>,
    /// The size of the `derived` pin: the definition slots and their previous slots. The `changed` and trigger bytes
    /// after them are the unit's own scratch, not the pin's: a function that writes a value reads no change (ABI §7.3
    /// condition 1), so the event heads are computed where they are read, by the event function and the reaction.
    pub derived_pin_size: u32,
    /// One `changed` byte per internal net a member reads the `CHANGED` of, in net order.
    pub changed: Vec<StateByte<FusedNet>>,
    /// One trigger byte per member reaction, in member and reaction order.
    pub triggers: Vec<StateByte<MemberReaction>>,
    /// The size of the whole `derived` layout, scratch bytes included.
    pub derived_size: u32,
}

/// Lays slots one after the other, each at its alignment.
#[derive(Debug, Default)]
struct SlotCursor {
    end: u32,
    align: u32,
}

impl SlotCursor {
    /// The offset of the next item of `length` bytes at `align`.
    fn place(&mut self, length: u32, align: u32) -> u32 {
        let align = align.max(1);
        let offset = self.end.div_ceil(align) * align;
        self.end = offset + length;
        self.align = self.align.max(align);
        offset
    }

    /// The size of what was laid, rounded up to the largest alignment.
    fn size(&self) -> u32 {
        let align = self.align.max(1);
        self.end.div_ceil(align) * align
    }
}

impl FusedState {
    /// The state of `domain`: `boundary` says which nets are internal, `definitions` (each `(member, function)` of a
    /// definition) the order of the derived slots.
    pub fn of(inputs: &FusionInputs<'_>, domain: &FusedDomain, boundary: &FusedBoundary, definitions: &[(InstanceId, u32)]) -> FusedState {
        let (ir, usage) = (inputs.ir, inputs.usage);
        let reads = MemberReads::of(inputs, domain);
        let seeds = Self::seeds(inputs);
        let previous_read = |net: &FusedNet| reads.nets.get(net).is_some_and(|aspects| aspects.previous);
        let commits = domain.members.iter().flat_map(|member| usage.instance(*member).commits.iter().copied());
        let registers_order = Self::first_seen(commits.filter(|net| boundary.is_internal(net)));
        let defined = definitions.iter().flat_map(|(member, function)| usage.instance(*member).functions.iter().filter(move |f| f.function == *function).flat_map(|f| f.writes.iter().copied()));
        let derived_order = Self::first_seen(defined.filter(|net| boundary.is_internal(net)));
        let mut cursor = SlotCursor::default();
        let registers = Self::slots(ir, &seeds, &registers_order, SlotWriter::Register, &mut cursor);
        let register_previous = Self::slots(ir, &seeds, &registers_order.iter().filter(|n| previous_read(n)).copied().collect::<Vec<_>>(), SlotWriter::Register, &mut cursor);
        let mask_length = (registers.len() as u32).div_ceil(8);
        let mask = (cursor.place(mask_length, 1), mask_length);
        let registers_size = cursor.size();
        let mut cursor = SlotCursor::default();
        let derived = Self::slots(ir, &seeds, &derived_order, SlotWriter::Definition, &mut cursor);
        let derived_previous = Self::slots(ir, &seeds, &derived_order.iter().filter(|n| previous_read(n)).copied().collect::<Vec<_>>(), SlotWriter::Definition, &mut cursor);
        let derived_pin_size = cursor.size();
        let changed = reads.nets.iter().filter(|(net, aspects)| aspects.changed && boundary.is_internal(net)).map(|(net, _)| StateByte { about: *net, offset: cursor.place(1, 1) }).collect();
        let triggers = Self::member_reactions(inputs, domain).into_iter().map(|about| StateByte { about, offset: cursor.place(1, 1) }).collect();
        FusedState { registers, register_previous, mask, registers_size, derived, derived_previous, derived_pin_size, changed, triggers, derived_size: cursor.size() }
    }

    /// The nets of `nets` in the order each is first given, each once.
    fn first_seen(nets: impl Iterator<Item = FusedNet>) -> Vec<FusedNet> {
        let mut seen = BTreeSet::new();
        nets.filter(|net| seen.insert(*net)).collect()
    }

    /// A slot per net of `nets`, laid by `cursor`.
    fn slots(ir: &Ir, seeds: &BTreeMap<FusedNet, Option<TypeConstant>>, nets: &[FusedNet], writer: SlotWriter, cursor: &mut SlotCursor) -> Vec<FusedSlot> {
        nets.iter()
            .map(|net| {
                let (value_type, initial) = Self::type_and_initial(ir, seeds, net);
                let layout = PinLayout::in_ir(ir, &value_type);
                let (length, align) = layout.map_or((0, 1), |layout| (layout.size(), layout.align()));
                let initial = initial.and_then(|value| PinLayout::bytes_in(ir, &value_type, value));
                FusedSlot { net: *net, name: net.path(ir), offset: cursor.place(length, align), length, align, initial, writer }
            })
            .collect()
    }

    /// The value type of `net` and its initial value: what `seeds` says of a design net, the private carrier's own.
    pub(crate) fn type_and_initial(ir: &Ir, seeds: &BTreeMap<FusedNet, Option<TypeConstant>>, net: &FusedNet) -> (ValueType, Option<TypeConstant>) {
        match net {
            FusedNet::Design(id) => {
                let held = ir.net(*id);
                (held.value_type().clone(), seeds.get(net).copied().unwrap_or(held.initial_value()))
            }
            FusedNet::Private { instance, carrier } => {
                let body = ir.instance(*instance).body();
                body.carriers().get(*carrier as usize).map_or((ValueType::Bool, None), |c| (c.value_type.clone(), c.initial_value))
            }
        }
    }

    /// The initial value each design net starts with: that of the first carrier bound to it, in instance and carrier
    /// order, that holds one (the bind's rule: the first pin with `HAS_INIT` seeds the net); `None` for a net that starts at a
    /// param, which no pin seeds.
    pub(crate) fn seeds(inputs: &FusionInputs<'_>) -> BTreeMap<FusedNet, Option<TypeConstant>> {
        let mut seeds = BTreeMap::new();
        for instance in inputs.ir.instances().filter(|i| inputs.plan_of(i.id()).is_some()) {
            for (c, carrier) in instance.body().carriers().iter().enumerate() {
                let net = FusedNet::of(instance, c as u32);
                if matches!(net, FusedNet::Design(_)) && instance.body().has_initial_value(StartItem::Carrier(c as u32)) {
                    seeds.entry(net).or_insert(carrier.initial_value);
                }
            }
        }
        seeds
    }

    /// Every reaction of every member, in member and reaction order.
    fn member_reactions(inputs: &FusionInputs<'_>, domain: &FusedDomain) -> Vec<MemberReaction> {
        domain
            .members
            .iter()
            .flat_map(|member| {
                let count = inputs.plan_of(*member).map_or(0, |plan| plan.reactions().len());
                (0..count as u32).map(move |reaction| MemberReaction { instance: *member, reaction })
            })
            .collect()
    }

    /// The bytes of `registers` at the start: each slot's initial value (a previous slot's too: before the first change
    /// the previous value is the initial one), the mask clear.
    pub fn initial_registers(&self) -> Vec<u8> {
        let mut bytes = vec![0u8; self.registers_size as usize];
        for slot in self.registers.iter().chain(&self.register_previous) {
            if let Some(initial) = &slot.initial {
                bytes[slot.offset as usize..(slot.offset + slot.length) as usize].copy_from_slice(initial);
            }
        }
        bytes
    }

    /// The slot of `net`, in `registers` or `derived`.
    pub fn slot(&self, net: &FusedNet) -> Option<&FusedSlot> {
        self.registers.iter().chain(&self.derived).find(|slot| slot.net == *net)
    }
}
