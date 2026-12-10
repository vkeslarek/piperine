//! `WorkLayout` (design.md §8.3): where each value a fused unit's kernels read and write is in its flat state `work_`,
//! one contiguous block of bytes. Every call loads the cells of its frame into it, so no byte outlives the call that
//! wrote it: `registers` (its `VALUE`, its `PREVIOUS`, two flag bytes), the layout of `derived` (the pin, then the
//! `changed` and trigger bytes of the unit's scratch; its `PREVIOUS` and flags), an edge slot per boundary input and
//! output (its value, `PREVIOUS` and `CHANGED`), a slot per ambient value and global pin, a fired byte per member
//! event head, `next` (the copy of `registers` a pass commits), the copies of `derived` and of each output a later pass
//! keeps, and `pass_limit`.
//!
//! `MemberPlaces` resolves one member's reads and writes to offsets of the layout: the columns of its rows.

use std::collections::BTreeMap;

use piperine_abi::raw::{RawRead, aspect};
use piperine_ir::{InstanceHandle, InstanceId, Ir};
use piperine_plan::{BodyPlan, BoundarySource, ReactionMode, FusedDomainPlan, FusedNet, FusedSites, FusedUnitPlan, PlanMode, PlanSource, PlanTarget, SlotWriter};

/// A state pin in the flat state: its `VALUE` (and the scratch after it), its `PREVIOUS`, and two flag bytes: its
/// `CHANGED` byte and whether this is its initial write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockRegion {
    /// The first byte of its value.
    pub value: u32,
    /// The first byte of its `PREVIOUS`.
    pub previous: u32,
    /// The pin's length (its scratch past it is not compared).
    pub length: u32,
    /// Its `CHANGED` byte; the next byte says whether this is its initial write.
    pub flags: u32,
}

/// A boundary pin in the flat state: its value, its `PREVIOUS` and its `CHANGED` byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeRegion {
    /// The first byte of its value.
    pub value: u32,
    /// The first byte of its `PREVIOUS`.
    pub previous: u32,
    /// Its `CHANGED` byte.
    pub changed: u32,
    /// Its length.
    pub length: u32,
}

/// Where a net of a member is in a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NetPlace {
    /// Register slot `k` of `registers`.
    Register(usize),
    /// Definition slot `k` of `derived`.
    Derived(usize),
    /// Boundary input `k`.
    Input(usize),
    /// Boundary output `k`.
    Output(usize),
}

/// The flat state of a unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkLayout {
    /// `registers`.
    pub registers: BlockRegion,
    /// The layout of `derived`, scratch included (`length` is the pin's).
    pub derived: BlockRegion,
    /// One per boundary input, in `FusedBoundary::inputs` order.
    pub inputs: Vec<EdgeRegion>,
    /// One per boundary output, in `FusedBoundary::outputs` order.
    pub outputs: Vec<EdgeRegion>,
    /// The slot of each ambient aspect (`aspect::TIME` and the others), eight bytes each.
    pub ambient: Vec<(u32, u32)>,
    /// The slot of each global pin, by the pin's index.
    pub globals: Vec<(u32, u32)>,
    /// The fired byte of each member event head, by `(member, function)`.
    pub fired: BTreeMap<(InstanceId, u32), u32>,
    /// The first byte of `next`, the copy of `registers` a pass commits.
    pub next: u32,
    /// The first byte of the copy of `derived` a later pass keeps before its definitions run.
    pub derived_before: u32,
    /// The first byte of the copy of each boundary output a later pass keeps, in output order.
    pub output_before: Vec<u32>,
    /// The slot of `pass_limit`.
    pub pass_limit: u32,
    /// The size of the whole flat state.
    pub size: u32,
}

/// Lays regions one after the other.
#[derive(Debug, Default)]
struct WorkCursor {
    end: u32,
}

impl WorkCursor {
    /// The first byte of the next `length` bytes.
    fn take(&mut self, length: u32) -> u32 {
        let at = self.end;
        self.end += length;
        at
    }

    /// A state pin of `length` bytes whose value region holds `whole` bytes.
    fn block(&mut self, whole: u32, length: u32) -> BlockRegion {
        BlockRegion { value: self.take(whole), previous: self.take(length), length, flags: self.take(2) }
    }

    /// A boundary pin of `length` bytes.
    fn edge(&mut self, length: u32) -> EdgeRegion {
        EdgeRegion { value: self.take(length), previous: self.take(length), changed: self.take(1), length }
    }
}

impl WorkLayout {
    /// The ambient aspects a unit may read, each with an eight-byte slot.
    const AMBIENT: [u32; 5] = [aspect::TIME, aspect::FREQUENCY, aspect::EQUILIBRIUM, aspect::MINIMUM_CONDUCTANCE, aspect::SOURCE_SCALE];

    /// The flat state of the domain `domain`, a unit of shape `unit`, in the design `ir` planned as `plans`.
    pub fn of(ir: &Ir, plans: &[Option<BodyPlan>], domain: &FusedDomainPlan, unit: &FusedUnitPlan) -> WorkLayout {
        let state = &domain.state;
        let pin_length = |index: u32| unit.shape.raw().discrete_pins.get(index as usize).map_or(0, |pin| pin.layout.size);
        let mut cursor = WorkCursor::default();
        let registers = cursor.block(state.registers_size, state.registers_size);
        let derived = cursor.block(state.derived_size, state.derived_pin_size);
        let inputs = unit.pins.inputs.iter().map(|pin| cursor.edge(pin_length(pin.index.position()))).collect();
        let outputs: Vec<EdgeRegion> = unit.pins.outputs.iter().map(|(pin, _)| cursor.edge(pin_length(pin.index.position()))).collect();
        let ambient = Self::AMBIENT.iter().map(|at| (*at, cursor.take(8))).collect();
        let globals = unit.pins.globals.iter().map(|(_, pin)| (pin.position(), cursor.take(pin_length(pin.position()).max(1)))).collect();
        let mut fired = BTreeMap::new();
        for member in &domain.domain.members {
            let Some(plan) = plans.get(ir.instance(*member).body().id().index()).and_then(Option::as_ref) else { continue };
            for (k, function) in plan.functions().iter().enumerate() {
                if matches!(function.mode, PlanMode::Event(_)) {
                    fired.insert((*member, k as u32), cursor.take(1));
                }
            }
        }
        let next = cursor.take(state.registers_size);
        let derived_before = cursor.take(state.derived_pin_size);
        let output_before = outputs.iter().map(|edge: &EdgeRegion| cursor.take(edge.length)).collect();
        let pass_limit = cursor.take(4);
        WorkLayout { registers, derived, inputs, outputs, ambient, globals, fired, next, derived_before, output_before, pass_limit, size: cursor.end.max(1) }
    }

    /// The place of a cell of a unit's frame, read `read` of its function or reaction: `None` for a read of a pin this
    /// layout does not hold.
    pub fn frame_read(&self, unit: &FusedUnitPlan, read: &RawRead) -> Option<u32> {
        if let Some((_, at)) = self.ambient.iter().find(|(held, _)| *held == read.aspect) {
            return Some(*at);
        }
        let aspect_of = |value: u32, previous: u32, changed: u32| match read.aspect {
            aspect::DISCRETE_PIN_VALUE => Some(value),
            aspect::DISCRETE_PIN_PREVIOUS => Some(previous),
            aspect::DISCRETE_PIN_CHANGED => Some(changed),
            _ => None,
        };
        let pins = &unit.pins;
        let index = read.index;
        let block = |pin: Option<piperine_abi::shape::index::DiscretePinIndex>, region: &BlockRegion| pin.filter(|p| p.position() == index).map(|_| *region);
        if let Some(region) = block(pins.registers, &self.registers).or_else(|| block(pins.derived, &self.derived)) {
            return aspect_of(region.value, region.previous, region.flags);
        }
        let edges = pins.inputs.iter().zip(&self.inputs).chain(pins.outputs.iter().map(|(pin, _)| pin).zip(&self.outputs));
        if let Some((_, edge)) = edges.into_iter().find(|(pin, _)| pin.index.position() == index) {
            return aspect_of(edge.value, edge.previous, edge.changed);
        }
        if let Some((_, at)) = self.globals.iter().find(|(pin, _)| *pin == index) {
            return aspect_of(*at, *at, *at);
        }
        pins.pass_limit.filter(|pin| pin.position() == index && read.aspect == aspect::DISCRETE_PIN_VALUE).map(|_| self.pass_limit)
    }
}

/// The places of one member's reads, writes and statements in a unit's flat state.
#[derive(Debug)]
pub struct MemberPlaces<'a> {
    /// The domain.
    pub domain: &'a FusedDomainPlan,
    /// The unit's flat state.
    pub layout: &'a WorkLayout,
    /// The unit.
    pub unit: &'a FusedUnitPlan,
    /// The member.
    pub instance: InstanceHandle<'a>,
    /// The plan of the member's body.
    pub plan: &'a BodyPlan,
}

impl MemberPlaces<'_> {
    /// Where `net` is in the unit.
    fn net_place(&self, net: &FusedNet) -> Option<NetPlace> {
        let state = &self.domain.state;
        let boundary = &self.domain.boundary;
        if let Some(k) = state.registers.iter().position(|slot| slot.net == *net) {
            return Some(NetPlace::Register(k));
        }
        if let Some(k) = state.derived.iter().position(|slot| slot.net == *net) {
            return Some(NetPlace::Derived(k));
        }
        if let Some(k) = boundary.inputs.iter().position(|input| input.source == BoundarySource::Net(*net)) {
            return Some(NetPlace::Input(k));
        }
        boundary.outputs.iter().position(|output| output.net == *net).map(NetPlace::Output)
    }

    /// The net carrier `c` of the member is bound to.
    fn net(&self, c: u32) -> FusedNet {
        FusedNet::of(self.instance, c)
    }

    /// The place of the value of carrier `c`.
    fn value(&self, c: u32) -> Option<u32> {
        let layout = self.layout;
        let state = &self.domain.state;
        Some(match self.net_place(&self.net(c))? {
            NetPlace::Register(k) => layout.registers.value + state.registers[k].offset,
            NetPlace::Derived(k) => layout.derived.value + state.derived[k].offset,
            NetPlace::Input(k) => layout.inputs[k].value,
            NetPlace::Output(k) => layout.outputs[k].value,
        })
    }

    /// The place of the `PREVIOUS` of carrier `c`: a register's previous slot, an edge's own. A derived net has none
    /// (the fusion plan leaves its reader out).
    fn previous(&self, c: u32) -> Option<u32> {
        let net = self.net(c);
        let layout = self.layout;
        match self.net_place(&net)? {
            NetPlace::Register(_) => self.domain.state.register_previous.iter().find(|slot| slot.net == net).map(|slot| layout.registers.value + slot.offset),
            NetPlace::Derived(_) => None,
            NetPlace::Input(k) => Some(layout.inputs[k].previous),
            NetPlace::Output(k) => Some(layout.outputs[k].previous),
        }
    }

    /// The place of the `CHANGED` of carrier `c`: an internal net's `changed` byte, an edge's own.
    fn changed(&self, c: u32) -> Option<u32> {
        let net = self.net(c);
        let layout = self.layout;
        match self.net_place(&net)? {
            NetPlace::Register(_) | NetPlace::Derived(_) => self.domain.state.changed.iter().find(|byte| byte.about == net).map(|byte| layout.derived.value + byte.offset),
            NetPlace::Input(k) => Some(layout.inputs[k].changed),
            NetPlace::Output(k) => Some(layout.outputs[k].changed),
        }
    }

    /// The edge of param `p` of the member.
    fn param(&self, p: u32) -> Option<&EdgeRegion> {
        let source = BoundarySource::Param { instance: self.instance.id(), param: p };
        let k = self.domain.boundary.inputs.iter().position(|input| input.source == source)?;
        self.layout.inputs.get(k)
    }

    /// The slot of the global pin a body reads as `source`.
    fn global(&self, source: PlanSource) -> Option<u32> {
        let wanted = match source {
            PlanSource::Temperature => piperine_plan::GlobalPin::Temperature,
            PlanSource::TemperatureGiven => piperine_plan::GlobalPin::TemperatureGiven,
            PlanSource::Analysis(kind) => piperine_plan::GlobalPin::Analysis(kind),
            _ => return None,
        };
        let (_, pin) = self.unit.pins.globals.iter().find(|(global, _)| *global == wanted)?;
        self.layout.globals.iter().find(|(index, _)| *index == pin.position()).map(|(_, at)| *at)
    }

    /// The slot of an ambient aspect.
    fn ambient(&self, at: u32) -> Option<u32> {
        self.layout.ambient.iter().find(|(held, _)| *held == at).map(|(_, slot)| *slot)
    }

    /// The fired byte of the member's event head of event `e`.
    fn fired(&self, e: u32) -> Option<u32> {
        let k = self.plan.functions().iter().position(|f| matches!(f.mode, PlanMode::Event(held) if held == e))?;
        self.layout.fired.get(&(self.instance.id(), k as u32)).copied()
    }

    /// The place of a read of the member; `None` for a read the flat state does not hold.
    pub fn read(&self, source: PlanSource) -> Option<u32> {
        match source {
            PlanSource::Carrier(c) => self.value(c),
            PlanSource::CarrierPrevious(c) => self.previous(c),
            PlanSource::CarrierChanged(c) => self.changed(c),
            PlanSource::Param(p) => self.param(p).map(|edge| edge.value),
            PlanSource::ParamPrevious(p) => self.param(p).map(|edge| edge.previous),
            PlanSource::ParamChanged(p) => self.param(p).map(|edge| edge.changed),
            PlanSource::Time => self.ambient(aspect::TIME),
            PlanSource::Frequency => self.ambient(aspect::FREQUENCY),
            PlanSource::Static => self.ambient(aspect::EQUILIBRIUM),
            PlanSource::Gmin => self.ambient(aspect::MINIMUM_CONDUCTANCE),
            PlanSource::SourceScale => self.ambient(aspect::SOURCE_SCALE),
            PlanSource::Temperature | PlanSource::TemperatureGiven | PlanSource::Analysis(_) => self.global(source),
            PlanSource::Fired(e) => self.fired(e),
            _ => None,
        }
    }

    /// The place of the one write of the member's function `k`: a definition's slot (or its output's edge), an event
    /// head's fired byte.
    pub fn write(&self, k: u32) -> Option<u32> {
        let function = self.plan.functions().get(k as usize)?;
        match (function.mode, function.writes.first()) {
            (PlanMode::Event(_), _) => self.layout.fired.get(&(self.instance.id(), k)).copied(),
            (PlanMode::Drive(_), Some(PlanTarget::Carrier(c))) => match self.net_place(&self.net(*c))? {
                NetPlace::Derived(_) | NetPlace::Output(_) => self.value(*c),
                NetPlace::Register(_) | NetPlace::Input(_) => None,
            },
            _ => None,
        }
    }

    /// Where statement `s` of the member's reaction `r` goes: the index of a register slot, or
    /// `runtime::MemberCommits::UNIT` with a statement of the unit's reaction (a committed boundary output, a record).
    pub fn statement(&self, r: u32, s: u32) -> Option<u32> {
        let statement = self.plan.reactions().get(r as usize)?.statements.get(s as usize)?;
        let unit = |statement: u32| statement | (1 << 31);
        match statement.target {
            PlanTarget::Carrier(c) => match self.net_place(&self.net(c))? {
                NetPlace::Register(k) => Some(k as u32),
                NetPlace::Output(k) => {
                    let outputs = &self.domain.boundary.outputs;
                    let committed = outputs[..k].iter().filter(|output| output.writer == SlotWriter::Register).count() as u32;
                    Some(unit(FusedSites::FAULT + 1 + committed))
                }
                NetPlace::Derived(_) | NetPlace::Input(_) => None,
            },
            PlanTarget::Record(_) => {
                let site = self.domain.sites.sites.iter().find(|site| site.member == self.instance.id() && site.reaction == r && site.member_statement == s)?;
                Some(unit(site.statement))
            }
            _ => None,
        }
    }

    /// The byte of the trigger of the member's reaction `r`.
    pub fn trigger(&self, r: u32) -> Option<u32> {
        let byte = self.domain.state.triggers.iter().find(|byte| byte.about.instance == self.instance.id() && byte.about.reaction == r)?;
        Some(self.layout.derived.value + byte.offset)
    }

    /// The fired bytes of the event heads reaction `r` of the member listens to (its `on`): the head of each event.
    pub fn on(&self, r: u32) -> Option<Vec<u32>> {
        let ReactionMode::Reaction(own) = self.plan.reactions().get(r as usize)?.mode else { return None };
        let body = self.instance.body();
        body.reactions().get(own as usize)?.on.iter().map(|e| self.fired(*e)).collect()
    }

    /// The member's ordinal: its position among the domain's members, what the `fault` statement commits.
    pub fn ordinal(&self) -> u32 {
        self.domain.domain.members.iter().position(|m| *m == self.instance.id()).map_or(u32::MAX, |k| k as u32)
    }
}
