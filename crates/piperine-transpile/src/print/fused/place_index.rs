//! `PlaceIndex`: where a member's net, param, ordinal, statement and trigger are in one fused unit, by key, built once
//! from the unit's domain plan. The unit printer asks it once per read and write of every member: a scan of the unit's
//! slots, edges, members, sites or triggers per question is quadratic in the members. The index counts its lookups and
//! the entries they scanned (each lookup scans one entry, whatever the unit's size).

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};

use piperine_ir::InstanceId;
use piperine_plan::{BoundarySource, FusedDomainPlan, FusedNet, MemberReaction, SlotWriter};

/// Where a net of a member is in a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetPlace {
    /// Register slot `k` of `registers`.
    Register(usize),
    /// Definition slot `k` of `derived`.
    Derived(usize),
    /// Boundary input `k`.
    Input(usize),
    /// Boundary output `k`.
    Output(usize),
}

/// The places of a unit's nets, params, members, record sites and triggers, each by its key.
#[derive(Debug, Default)]
pub struct PlaceIndex {
    /// Each net to its place: a register slot first, then a definition slot, a boundary input, a boundary output.
    nets: HashMap<FusedNet, NetPlace>,
    /// The offset of the `PREVIOUS` of each register net that keeps one.
    previous: HashMap<FusedNet, u32>,
    /// The offset of the `changed` byte of each internal net that has one.
    changed: HashMap<FusedNet, u32>,
    /// The boundary input of each param of a member.
    params: HashMap<(InstanceId, u32), usize>,
    /// Each member's position among the domain's members.
    ordinals: HashMap<InstanceId, u32>,
    /// The statement of the unit's reaction of each member record: `(member, reaction, member statement)`.
    sites: HashMap<(InstanceId, u32, u32), u32>,
    /// The offset of the trigger byte of each member reaction.
    triggers: BTreeMap<MemberReaction, u32>,
    /// How many boundary outputs before output `k` a register commits, by `k`.
    committed_before: Vec<u32>,
    /// The lookups asked of the index.
    lookups: Cell<u64>,
    /// The entries the lookups scanned.
    scanned: Cell<u64>,
}

impl PlaceIndex {
    /// The index of the unit of `domain`: one pass over its slots, edges, members, sites and triggers. Where a key is
    /// held twice the first entry is kept, as a scan from the first finds it.
    pub fn of(domain: &FusedDomainPlan) -> PlaceIndex {
        let state = &domain.state;
        let boundary = &domain.boundary;
        let mut index = PlaceIndex::default();
        for (k, slot) in state.registers.iter().enumerate() {
            index.nets.entry(slot.net).or_insert(NetPlace::Register(k));
        }
        for (k, slot) in state.derived.iter().enumerate() {
            index.nets.entry(slot.net).or_insert(NetPlace::Derived(k));
        }
        for (k, input) in boundary.inputs.iter().enumerate() {
            match input.source {
                BoundarySource::Net(net) => {
                    index.nets.entry(net).or_insert(NetPlace::Input(k));
                }
                BoundarySource::Param { instance, param } => {
                    index.params.entry((instance, param)).or_insert(k);
                }
            }
        }
        for (k, output) in boundary.outputs.iter().enumerate() {
            index.nets.entry(output.net).or_insert(NetPlace::Output(k));
        }
        index.fill_bytes(domain);
        index
    }

    /// Fills the tables of the unit's state bytes, members, sites and committed outputs.
    fn fill_bytes(&mut self, domain: &FusedDomainPlan) {
        let state = &domain.state;
        for slot in &state.register_previous {
            self.previous.entry(slot.net).or_insert(slot.offset);
        }
        for byte in &state.changed {
            self.changed.entry(byte.about).or_insert(byte.offset);
        }
        for byte in &state.triggers {
            self.triggers.entry(byte.about).or_insert(byte.offset);
        }
        for (k, member) in domain.domain.members.iter().enumerate() {
            self.ordinals.entry(*member).or_insert(k as u32);
        }
        for site in &domain.sites.sites {
            self.sites.entry((site.member, site.reaction, site.member_statement)).or_insert(site.statement);
        }
        let mut committed = 0;
        for output in &domain.boundary.outputs {
            self.committed_before.push(committed);
            committed += u32::from(output.writer == SlotWriter::Register);
        }
    }

    /// Counts one lookup and the one entry it scanned.
    fn count(&self) {
        self.lookups.set(self.lookups.get() + 1);
        self.scanned.set(self.scanned.get() + 1);
    }

    /// Where `net` is in the unit; `None` for a net the unit does not hold.
    pub fn net_place(&self, net: &FusedNet) -> Option<NetPlace> {
        self.count();
        self.nets.get(net).copied()
    }

    /// The offset, in `registers`, of the `PREVIOUS` of the register net `net`; `None` when it keeps none.
    pub fn previous(&self, net: &FusedNet) -> Option<u32> {
        self.count();
        self.previous.get(net).copied()
    }

    /// The offset, in `derived`, of the `changed` byte of the internal net `net`; `None` when it has none.
    pub fn changed(&self, net: &FusedNet) -> Option<u32> {
        self.count();
        self.changed.get(net).copied()
    }

    /// The boundary input of param `param` of `instance`; `None` when the unit reads no such param.
    pub fn param(&self, instance: InstanceId, param: u32) -> Option<usize> {
        self.count();
        self.params.get(&(instance, param)).copied()
    }

    /// The position of `member` among the domain's members; `None` for an instance that is not one.
    pub fn ordinal(&self, member: InstanceId) -> Option<u32> {
        self.count();
        self.ordinals.get(&member).copied()
    }

    /// The statement of the unit's reaction of statement `statement` of reaction `reaction` of `member`, a record.
    pub fn site(&self, member: InstanceId, reaction: u32, statement: u32) -> Option<u32> {
        self.count();
        self.sites.get(&(member, reaction, statement)).copied()
    }

    /// The offset, in `derived`, of the trigger byte of `reaction`.
    pub fn trigger(&self, reaction: MemberReaction) -> Option<u32> {
        self.count();
        self.triggers.get(&reaction).copied()
    }

    /// How many boundary outputs before output `k` a register commits.
    pub fn committed_before(&self, k: usize) -> Option<u32> {
        self.count();
        self.committed_before.get(k).copied()
    }

    /// The lookups asked of the index since it was built.
    pub fn lookups(&self) -> u64 {
        self.lookups.get()
    }

    /// The entries the lookups scanned since the index was built: one per lookup, whatever the unit's size.
    pub fn scanned(&self) -> u64 {
        self.scanned.get()
    }
}
