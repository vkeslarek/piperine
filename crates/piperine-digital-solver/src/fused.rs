//! The engine's table of a fused unit (`digital-performance` DP-P5, design.md §8.5): a fused domain runs as one device,
//! and the engine keeps beside it what the unit stands for. Its state nets (`registers`, `derived`, `fault`,
//! `trigger`), each member net as a `NetSlice` of a state net, the site of each record the unit commits, and its members'
//! paths. A member net stays a net of the plan, bound to no pin: its name, its rank and its id are the ones an
//! observation, a probe and a host read go by, and its bytes are the slice's.
//!
//! `DigitalPlan::bind_fused` checks each table against the instance's shape and refuses, by name, one that does not fit.

use std::collections::BTreeMap;
use std::sync::Arc;

use piperine_abi::shape::specification::LinkageKind;

use crate::error::DigitalError;
use crate::net::{DigitalNetId, DigitalNetKind, DigitalNetSpec};
use crate::observe::{ObservationBuffer, ObservationNames, RecordOrigin};
use crate::queue::Instant;
use crate::call_plan::{CallCell, WritePlace};
use crate::dag::Dag;
use crate::pin_tables::{PinPlace, PinTables};
use crate::plan::{DigitalBinding, DigitalInstancePlan, FnNode};
use crate::reading::{InstanceReading, PinKind};

/// A member net as a range of a state net of its unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetSlice {
    /// The member net: a net of the plan no pin is bound to, read through this slice.
    pub net: DigitalNetId,
    /// The state net (`registers` or `derived`) that holds its bytes.
    pub state: DigitalNetId,
    /// Its first byte in the state net.
    pub offset: u32,
    /// Its length in bytes.
    pub length: u32,
    /// Its bit of the commit mask of `registers`, counted from the mask's first byte; `None` for a slot of `derived`.
    pub mask_bit: Option<u32>,
    /// The first byte of its previous slot in the state net, when a member reads its `PREVIOUS`.
    pub previous: Option<u32>,
    /// The bytes of the member net's initial value, when it has one.
    pub initial: Option<Vec<u8>>,
}

/// Where a record the unit commits came from: the statement of the unit's reaction, and the member reaction and
/// statement that made it, which the record is observed under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FusedRecordSite {
    /// The statement of the unit's reaction that commits the record.
    pub statement: u32,
    /// The member's reaction that holds the `emit`.
    pub reaction: u32,
    /// The statement of that reaction.
    pub member_statement: u32,
}

/// Where a member of a unit stands among the instances when nothing is fused: the order the reactions of a microstep
/// are called in, which a unit standing at its first member's place does not keep for its later members. The engine
/// reads it only when a call of the unit fails, to report the failure the per-instance run reports first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FusedMemberPlace {
    /// How many instances placed after the unit stand before the member when nothing is fused.
    pub passed: u32,
    /// The member's ordinal among the members of every unit of the plan, in instance order.
    pub order: u32,
}

/// A definition of a member of a unit, in the order the unit's `evaluate` runs them: the function it is in the member's
/// shape and the nets it reads and writes, which order it among the functions outside the unit when nothing is fused.
/// The engine reads it only when a call of the unit fails.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FusedDefinition {
    /// The member's ordinal.
    pub member: u32,
    /// The definition's function index in the member's shape.
    pub function: u32,
    /// The nets it reads that a function outside the unit may write.
    pub reads: Vec<DigitalNetId>,
    /// The nets it writes.
    pub writes: Vec<DigitalNetId>,
}

/// The engine's table of one fused unit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FusedUnit {
    /// The net of the unit's `registers` pin, when the domain reacts.
    pub registers: Option<DigitalNetId>,
    /// The net of the unit's `derived` pin, when the domain has definition slots.
    pub derived: Option<DigitalNetId>,
    /// The net of the unit's `fault` pin: the ordinal of the member whose code faulted.
    pub fault: Option<DigitalNetId>,
    /// The net of the unit's `trigger` event pin.
    pub trigger: Option<DigitalNetId>,
    /// The net of the unit's `evaluate_fault` pin, which a function of the unit writes one more than the position in
    /// `definitions` of the definition that faulted into, when the domain has definitions.
    pub evaluate_fault: Option<DigitalNetId>,
    /// The net of the unit's `replay` pin, which its `evaluate` reads, when the domain has definitions: zero in every
    /// call of a run; the engine sets it on a copy of its store when a call of the unit fails, to run definitions alone
    /// (`FusedUnit::replay_marks`).
    pub replay: Option<DigitalNetId>,
    /// The commit mask of `registers`: its first byte and its length.
    pub mask: (u32, u32),
    /// Every member net, as a slice of a state net.
    pub slots: Vec<NetSlice>,
    /// The site of each record the unit commits.
    pub sites: Vec<FusedRecordSite>,
    /// The members' paths, by ordinal.
    pub members: Vec<String>,
    /// Where each member stands when nothing is fused, by ordinal.
    pub places: Vec<FusedMemberPlace>,
    /// The members' definitions, in the order `evaluate` runs them: `evaluate_fault` names the one that faulted by
    /// one more than its position here.
    pub definitions: Vec<FusedDefinition>,
}

impl FusedUnit {
    /// The statement of the unit's reaction that commits `registers` and opens each pass's group.
    pub const REGISTERS: u32 = 0;
    /// The statement that commits the ordinal of the member that faulted.
    pub const FAULT: u32 = 1;

    /// The site of the record the unit commits through `statement`.
    pub fn site(&self, statement: u32) -> Option<&FusedRecordSite> {
        self.sites.iter().find(|site| site.statement == statement)
    }

    /// The `size` bytes of `replay` that ask `evaluate` to run alone each definition `marked` holds, by its position
    /// in `definitions`: `asked` (the first four bytes) 1, and bit `p % 8` of byte `4 + p / 8` set for each position
    /// `p` marked. Every other definition's write is then zero, and the call is pure in what it reads (ABI §8.4).
    pub(crate) fn replay_marks(&self, size: usize, marked: impl Fn(usize) -> bool) -> Vec<u8> {
        let mut bytes = vec![0u8; size.max(4)];
        bytes[..4].copy_from_slice(&1u32.to_le_bytes());
        for position in (0..self.definitions.len()).filter(|position| marked(*position)) {
            if let Some(byte) = bytes.get_mut(4 + position / 8) {
                *byte |= 1 << (position % 8);
            }
        }
        bytes
    }

    /// The bytes `replay` needs to mark every definition: `asked` and one bit per definition.
    fn replay_size(&self) -> usize {
        4 + self.definitions.len().div_ceil(8)
    }
}

/// Where a member net is: its unit (by instance position) and its slot there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SlicePlace {
    /// The unit's instance position.
    pub(crate) instance: u32,
    /// The slot's position in the unit's `slots`.
    pub(crate) slot: u32,
}

/// The fused units of a plan, by instance, and the member net each slice stands for.
#[derive(Clone, Debug, Default)]
pub(crate) struct FusedTable {
    /// Per instance, its unit's table; `None` for an instance that is no unit.
    units: Vec<Option<FusedUnit>>,
    /// Per net id, the slice it is read through; `None` for a net that is no member net.
    slice_places: Vec<Option<SlicePlace>>,
    /// Per net id, the instance position of the unit whose `registers` or `derived` it is; `None` for any other net.
    state_units: Vec<Option<u32>>,
    /// Whether some instance is a unit: what every write of a net asks first.
    holds: bool,
}

/// One unit's table being checked against its instance.
struct UnitCheck<'a> {
    /// The unit's instance.
    instance: &'a DigitalInstancePlan,
    /// What the view says of its shape.
    reading: &'a InstanceReading,
    /// The plan's nets.
    nets: &'a [DigitalNetSpec],
    /// Per net id, whether some pin of some instance is bound to it.
    bound: &'a [bool],
}

impl UnitCheck<'_> {
    /// The refusal of the unit at `path` for `why`.
    fn refused(&self, why: String) -> DigitalError {
        DigitalError::Bind { rule: "fused", what: vec![format!("{}: {why}", self.instance.path)] }
    }

    /// Whether `net` is the net a private pin of `kind` of the instance is bound to.
    fn pin_net(&self, net: DigitalNetId, kind: PinKind) -> bool {
        self.instance.pins.iter().any(|(place, binding)| {
            let of_kind = matches!((place, kind), (PinPlace::Discrete(_), PinKind::Discrete) | (PinPlace::Event(_), PinKind::Event));
            let private = self.reading.pins.get(place).is_some_and(|pin| pin.linkage.kind() == LinkageKind::Private);
            of_kind && private && *binding == DigitalBinding::Net(net)
        })
    }

    /// Checks that each state net of `unit` is the net of a pin of the instance of the right kind.
    fn state_nets(&self, unit: &FusedUnit) -> Result<(), DigitalError> {
        let discrete = [("registers", unit.registers), ("derived", unit.derived), ("fault", unit.fault), ("evaluate_fault", unit.evaluate_fault), ("replay", unit.replay)];
        for (role, net) in discrete {
            if let Some(net) = net
                && !self.pin_net(net, PinKind::Discrete)
            {
                return Err(self.refused(format!("its `{role}` is net {}, which no private discrete pin of the unit is bound to", net.0)));
            }
        }
        if let Some(net) = unit.trigger
            && !self.pin_net(net, PinKind::Event)
        {
            return Err(self.refused(format!("its `trigger` is net {}, which no private event pin of the unit is bound to", net.0)));
        }
        let size = unit.registers.map_or(0, |net| self.nets[net.0 as usize].size);
        if unit.mask.0 as u64 + unit.mask.1 as u64 > size as u64 {
            return Err(self.refused(format!("its commit mask {}..+{} lies past the {size} bytes of `registers`", unit.mask.0, unit.mask.1)));
        }
        let replay = unit.replay.map_or(usize::MAX, |net| self.nets[net.0 as usize].size as usize);
        if !unit.definitions.is_empty() && replay < unit.replay_size() {
            let held = if replay == usize::MAX { "no `replay` pin".to_string() } else { format!("a `replay` of {replay} bytes") };
            return Err(self.refused(format!("it has {} definitions and {held}, which cannot mark each of them", unit.definitions.len())));
        }
        Ok(())
    }

    /// Checks one slot: on a state net of the unit, inside it, and standing for a member net of its length that no pin
    /// is bound to.
    fn slot(&self, unit: &FusedUnit, slot: &NetSlice) -> Result<(), DigitalError> {
        let Some(member) = self.nets.get(slot.net.0 as usize) else {
            return Err(self.refused(format!("a slot stands for net {}, which does not exist", slot.net.0)));
        };
        if Some(slot.state) != unit.registers && Some(slot.state) != unit.derived {
            return Err(self.refused(format!("the slot of `{}` lies in net {}, which is neither `registers` nor `derived`", member.name, slot.state.0)));
        }
        let state = &self.nets[slot.state.0 as usize];
        if slot.offset as u64 + slot.length as u64 > state.size as u64 {
            return Err(self.refused(format!("the slot of `{}` ({}..+{}) lies past the {} bytes of `{}`", member.name, slot.offset, slot.length, state.size, state.name)));
        }
        if member.kind != DigitalNetKind::Discrete || member.count > 0 || member.size != slot.length || self.bound[slot.net.0 as usize] {
            return Err(self.refused(format!("`{}` is no member net of {} bytes bound to no pin", member.name, slot.length)));
        }
        if let Some(previous) = slot.previous
            && (Some(slot.state) != unit.registers || previous as u64 + slot.length as u64 > state.size as u64)
        {
            return Err(self.refused(format!("the previous slot of `{}` at {previous} lies outside `registers`", member.name)));
        }
        if let Some(bit) = slot.mask_bit
            && (Some(slot.state) != unit.registers || bit >= unit.mask.1 * 8)
        {
            return Err(self.refused(format!("the mask bit {bit} of `{}` is no bit of the commit mask of `registers`", member.name)));
        }
        Ok(())
    }

    /// Checks each site's statement against the statements of the unit's reaction.
    fn sites(&self, unit: &FusedUnit) -> Result<(), DigitalError> {
        let statements = self.reading.reactions.first().map_or(0, |reaction| reaction.statements.len());
        match unit.sites.iter().find(|site| site.statement as usize >= statements) {
            Some(site) => Err(self.refused(format!("a record site names statement {} of a reaction of {statements}", site.statement))),
            None => Ok(()),
        }
    }

    /// Checks the whole table of `unit`.
    fn check(&self, unit: &FusedUnit) -> Result<(), DigitalError> {
        if unit.members.is_empty() {
            return Err(self.refused("the unit has no member".to_string()));
        }
        if unit.places.len() != unit.members.len() {
            return Err(self.refused(format!("the unit has {} members and the places of {}", unit.members.len(), unit.places.len())));
        }
        self.state_nets(unit)?;
        for slot in &unit.slots {
            self.slot(unit, slot)?;
        }
        self.definitions(unit)?;
        self.sites(unit)
    }

    /// Checks each definition: of a member of the unit, over nets of the plan.
    fn definitions(&self, unit: &FusedUnit) -> Result<(), DigitalError> {
        for definition in &unit.definitions {
            if definition.member as usize >= unit.members.len() {
                return Err(self.refused(format!("a definition names member {} of {}", definition.member, unit.members.len())));
            }
            if let Some(net) = definition.reads.iter().chain(&definition.writes).find(|net| net.0 as usize >= self.nets.len()) {
                return Err(self.refused(format!("a definition of `{}` names net {}, which does not exist", unit.members[definition.member as usize], net.0)));
            }
        }
        Ok(())
    }
}

impl FusedTable {
    /// The table of `units`, each the unit of the instance at its position, checked against the instance's shape: a
    /// state net that is no pin's of the right kind, a slot past its state net or standing for a net a pin is bound to,
    /// a site past the unit's statements, or two tables for one instance are refused by name.
    pub(crate) fn bind(nets: &[DigitalNetSpec], instances: &[DigitalInstancePlan], readings: &[Arc<InstanceReading>], units: Vec<(usize, FusedUnit)>) -> Result<FusedTable, DigitalError> {
        let mut bound = vec![false; nets.len()];
        for instance in instances {
            for net in instance.pins.iter().filter_map(|(_, binding)| binding.net()) {
                bound[net.0 as usize] = true;
            }
        }
        let mut table = FusedTable { units: vec![None; instances.len()], slice_places: vec![None; nets.len()], state_units: vec![None; nets.len()], holds: false };
        for (position, unit) in units {
            let (Some(instance), Some(reading)) = (instances.get(position), readings.get(position)) else {
                return Err(DigitalError::Bind { rule: "fused", what: vec![format!("a unit's table names instance {position} of {}", instances.len())] });
            };
            let check = UnitCheck { instance, reading, nets, bound: &bound };
            if table.units[position].is_some() {
                return Err(check.refused("the instance has two unit tables".to_string()));
            }
            check.check(&unit)?;
            for (slot, slice) in unit.slots.iter().enumerate() {
                if table.slice_places[slice.net.0 as usize].is_some() {
                    return Err(check.refused(format!("`{}` is the member net of two slots", nets[slice.net.0 as usize].name)));
                }
                table.slice_places[slice.net.0 as usize] = Some(SlicePlace { instance: position as u32, slot: slot as u32 });
            }
            for state in [unit.registers, unit.derived].into_iter().flatten() {
                table.state_units[state.0 as usize] = Some(position as u32);
            }
            table.units[position] = Some(unit);
            table.holds = true;
        }
        Ok(table)
    }

    /// The unit of the instance at `instance`, if it is one.
    pub(crate) fn unit(&self, instance: usize) -> Option<&FusedUnit> {
        self.units.get(instance).and_then(Option::as_ref)
    }

    /// The slice the member net `net` is read through, if it is one.
    pub(crate) fn slice(&self, net: DigitalNetId) -> Option<&NetSlice> {
        let place = self.slice_places.get(net.0 as usize).copied().flatten()?;
        self.unit(place.instance as usize)?.slots.get(place.slot as usize)
    }

    /// Where a host write of `length` bytes at `offset` of `net` lands: the net itself, or, for a member net, its
    /// state net at the slot's offset. Refused by name: a write past the slot, a write of a slot of `derived` (a
    /// function of the unit writes it, and its next evaluation would overwrite the write unseen), and a write of a
    /// register slot whose previous slot the unit keeps (the write would leave its `PREVIOUS` behind).
    pub(crate) fn host_target(&self, nets: &[DigitalNetSpec], net: DigitalNetId, offset: u32, length: usize) -> Result<(DigitalNetId, u32), DigitalError> {
        let Some(slice) = self.slice(net) else { return Ok((net, offset)) };
        let refused = |reason: &'static str| DigitalError::HostWrite { net: nets[net.0 as usize].name.clone(), reason };
        if offset as u64 + length as u64 > slice.length as u64 {
            return Err(refused("the bytes lie outside the net"));
        }
        if slice.mask_bit.is_none() {
            return Err(refused("a function of its fused unit writes it, so a host write would be overwritten unseen; to write it, run the design unfused (the host's `RequestOptions::fusion` set to members)"));
        }
        if slice.previous.is_some() {
            return Err(refused("its fused unit keeps its PREVIOUS, which a host write would leave behind; to write it, run the design unfused (the host's `RequestOptions::fusion` set to members)"));
        }
        Ok((slice.state, slice.offset + offset))
    }

    /// The slices held in the state net `state`; none for a net that is no `registers` or `derived` of a unit.
    pub(crate) fn slices_in(&self, state: DigitalNetId) -> impl Iterator<Item = &NetSlice> {
        let unit = self.state_units.get(state.0 as usize).copied().flatten().and_then(|instance| self.unit(instance as usize));
        unit.into_iter().flat_map(move |unit| unit.slots.iter().filter(move |slice| slice.state == state))
    }

    /// Each unit with its instance position.
    pub(crate) fn units(&self) -> impl Iterator<Item = (usize, &FusedUnit)> {
        self.units.iter().enumerate().filter_map(|(position, unit)| unit.as_ref().map(|unit| (position, unit)))
    }

    /// The member nets a commit of `bytes` at `offset` of `net` is due to change, when `net` is the `registers` of a
    /// unit: those of the slots whose bits of the commit mask it sets, in slot order. `None` for any other net, or a
    /// commit that sets no bit of a slot.
    pub(crate) fn members_due<'a>(&'a self, nets: &'a [DigitalNetSpec], net: DigitalNetId, offset: u32, bytes: &'a [u8]) -> Option<Vec<&'a str>> {
        let unit = self.state_units.get(net.0 as usize).copied().flatten().and_then(|instance| self.unit(instance as usize))?;
        if unit.registers != Some(net) {
            return None;
        }
        let bit_set = |bit: u32| {
            let at = (unit.mask.0 + bit / 8).checked_sub(offset)? as usize;
            bytes.get(at).map(|byte| byte & (1 << (bit % 8)) != 0)
        };
        let named: Vec<&str> =
            unit.slots.iter().filter(|slot| slot.mask_bit.is_some_and(|bit| bit_set(bit) == Some(true))).map(|slot| nets[slot.net.0 as usize].name.as_str()).collect();
        (!named.is_empty()).then_some(named)
    }

    /// The path and the place of the member whose code faulted, when the last commit of a failed call of the unit at
    /// `instance` went through its `fault` statement with the member's ordinal.
    pub(crate) fn faulting_member(&self, instance: usize, statement: u32, bytes: &[u8]) -> Option<(&str, FusedMemberPlace)> {
        let unit = self.unit(instance)?;
        let ordinal = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
        if statement != FusedUnit::FAULT {
            return None;
        }
        Some((unit.members.get(ordinal)?.as_str(), *unit.places.get(ordinal)?))
    }

    /// The definition that faulted in a failed call of a function of the unit at `instance`, by its position in the
    /// unit's `definitions`, and its member's path: the function wrote one more than that position into the cell of
    /// `cells` that is bound, by `pins`, to the unit's `evaluate_fault`, whose bytes are in `written`. `None` for an
    /// instance that is no unit, and for a call that failed before any definition ran.
    pub(crate) fn defining(&self, instance: usize, cells: &[CallCell<WritePlace>], pins: &PinTables<DigitalBinding>, written: &[u8]) -> Option<(usize, &str)> {
        let unit = self.unit(instance)?;
        let net = unit.evaluate_fault?;
        let cell = cells.iter().find(|cell| matches!(cell.place, WritePlace::Pin(pin) if pins[pin] == DigitalBinding::Net(net)))?;
        let named = u32::from_le_bytes(written.get(cell.range())?.get(..4)?.try_into().ok()?);
        let definition = named.checked_sub(1)? as usize;
        let member = unit.definitions.get(definition)?.member;
        Some((definition, unit.members.get(member as usize)?.as_str()))
    }

    /// How many nets the table was bound over.
    pub(crate) fn net_count(&self) -> usize {
        self.state_units.len()
    }

    /// Whether the plan holds a unit.
    pub(crate) fn holds_units(&self) -> bool {
        self.holds
    }

    /// The paths of the instances that are units, in instance order.
    pub(crate) fn unit_paths<'a>(&'a self, instances: &'a [DigitalInstancePlan]) -> impl Iterator<Item = &'a str> + 'a {
        self.units.iter().zip(instances).filter(|(unit, _)| unit.is_some()).map(|(_, instance)| instance.path.as_str())
    }
}

/// A function of the order unfused: a function of an instance that is no unit, or a definition of a member of a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnfusedFunction {
    /// A function of an instance that is no unit, by its index in the plan's dag.
    Outside(usize),
    /// A definition of a member of a unit.
    Definition {
        /// The unit's instance position.
        unit: usize,
        /// The definition's position in the unit's `definitions`.
        definition: usize,
    },
}

/// The order the functions of a plan with units run in when nothing is fused: the `Dag` of the functions of every
/// instance that is no unit and of every definition of a member, each instance where it stands unfused (a member by
/// its `FusedMemberPlace`), by the rule `Dag::build` orders every plan by (ABI §9.1). The engine builds it only when a
/// call of a unit's function fails, to replay the evaluation in that order (`UnfusedReplay`).
pub(crate) struct UnfusedOrder {
    /// The functions in the order they run unfused.
    dag: Dag,
    /// Per function of `dag`: what it is.
    functions: Vec<UnfusedFunction>,
    /// Per function of the plan's dag: its index in `dag`; `None` for a function of a unit.
    outside: Vec<Option<usize>>,
    /// Per unit, by instance position: the index in `dag` of each of its definitions.
    definitions: BTreeMap<usize, Vec<usize>>,
}

impl UnfusedOrder {
    /// The unfused order of the functions of `plan`, whose units `table` holds, over the plan's `nets`; the error of
    /// `Dag::build` when the functions have an order no plan has (a cycle the fused dag did not have).
    pub(crate) fn of(plan: &Dag, nets: &[DigitalNetSpec], table: &FusedTable) -> Result<UnfusedOrder, DigitalError> {
        let outside = |node: &FnNode| table.unit(node.instance as usize).is_none();
        let fused: Vec<&FnNode> = (0..plan.len()).map(|f| plan.function(f)).collect();
        let mut standings: BTreeMap<(u64, u32), u32> = fused.iter().filter(|node| outside(node)).map(|node| (Self::outside(node.instance), 0)).collect();
        for (position, unit) in table.units() {
            standings.extend(unit.places.iter().map(|place| (Self::member(position, place), 0)));
        }
        standings.values_mut().enumerate().for_each(|(rank, standing)| *standing = rank as u32);
        let mut nodes: Vec<FnNode> = fused.iter().filter(|node| outside(node)).map(|node| FnNode { instance: standings[&Self::outside(node.instance)], ..(*node).clone() }).collect();
        for (position, unit) in table.units() {
            for definition in &unit.definitions {
                let instance = standings[&Self::member(position, &unit.places[definition.member as usize])];
                let name = format!("{}.definition {}", unit.members[definition.member as usize], definition.function);
                nodes.push(FnNode::over_whole_nets(&name, instance, definition.function, definition.reads.clone(), definition.writes.clone()));
            }
        }
        let dag = Dag::build(&nodes, nets)?;
        let index: BTreeMap<(u32, u32), usize> = (0..dag.len()).map(|i| ((dag.function(i).instance, dag.function(i).function_index), i)).collect();
        let mut functions = vec![UnfusedFunction::Outside(0); dag.len()];
        let outside: Vec<Option<usize>> = fused.iter().map(|node| outside(node).then(|| index[&(standings[&Self::outside(node.instance)], node.function_index)])).collect();
        for (f, i) in outside.iter().enumerate().filter_map(|(f, i)| i.map(|i| (f, i))) {
            functions[i] = UnfusedFunction::Outside(f);
        }
        let mut definitions = BTreeMap::new();
        for (position, unit) in table.units() {
            let of = |definition: &FusedDefinition| index[&(standings[&Self::member(position, &unit.places[definition.member as usize])], definition.function)];
            let held: Vec<usize> = unit.definitions.iter().map(of).collect();
            for (definition, i) in held.iter().enumerate() {
                functions[*i] = UnfusedFunction::Definition { unit: position, definition };
            }
            definitions.insert(position, held);
        }
        Ok(UnfusedOrder { dag, functions, outside, definitions })
    }

    /// Where the instance at position `instance`, no unit, stands unfused: at its own position.
    fn outside(instance: u32) -> (u64, u32) {
        (2 * instance as u64 + 1, 0)
    }

    /// Where a member of the unit at position `unit` stands unfused: before the instance its `place` says it precedes,
    /// after every member of an earlier ordinal.
    fn member(unit: usize, place: &FusedMemberPlace) -> (u64, u32) {
        (2 * (unit as u64 + 1 + place.passed as u64), place.order)
    }

    /// The functions unfused and their order.
    pub(crate) fn dag(&self) -> &Dag {
        &self.dag
    }

    /// What function `i` of `dag` is.
    pub(crate) fn function(&self, i: usize) -> UnfusedFunction {
        self.functions[i]
    }

    /// The position unfused of function `f` of the plan's dag; `None` for a function of a unit.
    pub(crate) fn outside_position(&self, f: usize) -> Option<usize> {
        self.outside.get(f).copied().flatten().map(|i| self.dag.position(i))
    }

    /// The position unfused of each definition of the unit at instance position `unit`, in the unit's order.
    pub(crate) fn definition_positions(&self, unit: usize) -> impl Iterator<Item = usize> + '_ {
        self.definitions.get(&unit).into_iter().flatten().map(|i| self.dag.position(*i))
    }
}

/// What a later pass of a unit's call made, held until the microstep its member would have made it in
/// (`HeldObservations`, design.md §8.4): a commit and the record it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HeldObservation {
    /// A commit of statement `statement` of `reaction` of the unit at `instance`, made at `made`, due at `due`.
    Commit {
        /// The unit's instance position.
        instance: u32,
        /// Its reaction.
        reaction: u32,
        /// The statement committed through.
        statement: u32,
        /// The pass's microstep: where it is observed.
        made: Instant,
        /// When it is due.
        due: Option<Instant>,
    },
    /// A record, made at `at` through `origin`.
    Record {
        /// Where the record came from.
        origin: RecordOrigin,
        /// The pass's microstep: where it is observed.
        at: Instant,
        /// Its bytes.
        bytes: Vec<u8>,
    },
}

impl HeldObservation {
    /// The microstep it is observed at.
    fn microstep(&self) -> u32 {
        match self {
            HeldObservation::Commit { made, .. } => made.1,
            HeldObservation::Record { at, .. } => at.1,
        }
    }

    /// Observes it into `observer`, over the plan `names` belong to.
    fn observe(&self, observer: &mut ObservationBuffer, names: &Arc<ObservationNames>) {
        match self {
            HeldObservation::Commit { instance, reaction, statement, made, due } => observer.observe_commit(names, *instance, *reaction, *statement, *made, *due),
            HeldObservation::Record { origin, at, bytes } => observer.observe_record(names, *origin, *at, bytes),
        }
    }
}

/// What the calls of the fused units in the instant being run left for its later microsteps (what design.md calls pass stamps and
/// `HeldObservations`, design.md §8.4): through which microstep each unit's latest call covers it, the records its
/// later passes made, and the latest microstep a group is due at. Per instant: a new instant, a rewind and a restore
/// put it back as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FusedPasses {
    /// Per unit that took more than one pass, its instance position and the last microstep its latest call covers.
    covered: Vec<(usize, u32)>,
    /// The commits and records of later passes, waiting for their microsteps.
    held: Vec<HeldObservation>,
    /// The latest microstep a group of the instant is due at.
    latest_due: u32,
}

impl FusedPasses {
    /// Forgets what an earlier instant left: a new instant starts.
    pub(crate) fn begin_instant(&mut self) {
        self.covered.clear();
        self.held.clear();
        self.latest_due = 0;
    }

    /// Whether the unit at `instance` already ran its pass of `microstep` in an earlier call: its reaction is not called.
    pub(crate) fn covers(&self, instance: usize, microstep: u32) -> bool {
        self.covered.iter().any(|&(unit, through)| unit == instance && microstep <= through)
    }

    /// The call of the unit at `instance` at `microstep` returned `groups` groups: it covers the microsteps up to the
    /// one before its last group's, and its last group is due one later.
    pub(crate) fn called(&mut self, instance: usize, microstep: u32, groups: u32) {
        if groups <= 1 {
            return;
        }
        let through = microstep + groups - 1;
        match self.covered.iter_mut().find(|(unit, _)| *unit == instance) {
            Some(entry) => entry.1 = through,
            None => self.covered.push((instance, through)),
        }
        self.latest_due = self.latest_due.max(through + 1);
    }

    /// Whether a unit already ran its pass of `microstep`, or a later one, in an earlier call: what is committed there
    /// from outside is no longer read by it.
    pub(crate) fn reaches(&self, microstep: u32) -> bool {
        self.covered.iter().any(|&(_, through)| microstep <= through)
    }

    /// Holds `observation` until its microstep.
    pub(crate) fn hold(&mut self, observation: HeldObservation) {
        self.held.push(observation);
    }

    /// Observes what is held for `microstep` into `observer`, over the plan `names` belong to.
    pub(crate) fn release(&mut self, microstep: u32, observer: &mut ObservationBuffer, names: &Arc<ObservationNames>) {
        if self.held.is_empty() {
            return;
        }
        self.held.retain(|held| {
            if held.microstep() != microstep {
                return true;
            }
            held.observe(observer, names);
            false
        });
    }

    /// When the instant went quiet with `next` the first microstep it did not run, the latest microstep a group or a
    /// held record of a unit still waited for, if one lies past `next`: a group the engine would never land.
    pub(crate) fn left_behind(&self, next: u32) -> Option<u32> {
        let held = self.held.iter().map(HeldObservation::microstep).max();
        let latest = held.map_or(self.latest_due, |held| held.max(self.latest_due));
        (latest > next || held.is_some_and(|held| held >= next)).then_some(latest)
    }
}
