//! What a fused unit stands for, as the builder takes it beside the unit's module and ports (design.md §8.5):
//! `FusedDevice`. Each slot is a member net of the domain held in the unit's state; bind declares it as a net of the
//! digital plan that no pin is bound to, so a host read, a host write and a probe find it by its own name, and hands
//! the engine the unit's `FusedUnit`. A param of a member is a port of the unit: bind marks the port's net a param net
//! and files it under the member's path and the param's name, so a host sets it as it sets the member's.

use std::collections::HashMap;

use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str};
use piperine_digital_solver::fused::{FusedDefinition, FusedMemberPlace, FusedRecordSite, FusedUnit, NetSlice};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};

/// Which state pin of the unit holds a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FusedStatePin {
    /// `registers`: a net a member reaction commits.
    Registers,
    /// `derived`: a net a member definition writes.
    Derived,
}

/// One leaf of a slot's layout, owned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SliceField {
    /// The leaf's name.
    pub name: String,
    /// A `leaf::*` constant.
    pub leaf: u32,
    /// Its byte offset in the value.
    pub offset: u32,
    /// Its array length.
    pub count: u32,
}

/// The layout of a member net, owned: what a host value is encoded in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SliceLayout {
    /// The value's size in bytes.
    pub size: u32,
    /// Its alignment.
    pub align: u32,
    /// Its leaves.
    pub fields: Vec<SliceField>,
}

impl SliceLayout {
    /// Runs `with` over this layout as the ABI describes bytes.
    pub fn with_shape_layout<T>(&self, with: impl FnOnce(&ShapeLayout<'_>) -> T) -> T {
        let fields: Vec<ShapeField<'_>> =
            self.fields.iter().map(|field| ShapeField { name: Str::from_str(&field.name), leaf: field.leaf, offset: field.offset, count: field.count }).collect();
        with(&ShapeLayout { size: self.size, align: self.align, fields: List::from_slice(&fields) })
    }
}

/// A member net held in the unit's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedMemberNet {
    /// The member net's path: the name a host and a probe read it by.
    pub name: String,
    /// The state pin that holds it.
    pub pin: FusedStatePin,
    /// Its first byte in the pin.
    pub offset: u32,
    /// Its layout.
    pub layout: SliceLayout,
    /// The bytes of its initial value, if it has one.
    pub initial: Option<Vec<u8>>,
    /// Its bit of the commit mask (a register slot).
    pub mask_bit: Option<u32>,
    /// The first byte of its previous slot, when a member reads its `PREVIOUS`.
    pub previous: Option<u32>,
}

/// A param of a member, a port of the unit: the member's path, the param's name and the name of the net the port is
/// bound to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedParam {
    /// The member's path.
    pub member: String,
    /// The param's name in the member's body.
    pub param: String,
    /// The net the unit's port is bound to.
    pub net: String,
    /// The bytes the param holds from the start: the value given, or the param's default.
    pub seed: Vec<u8>,
}

/// A definition of a member, in the unit's static order, by the names of the nets it reads and writes: what the
/// engine orders it by among the functions outside the unit when nothing is fused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FusedDefinitionNets {
    /// The member's ordinal.
    pub member: u32,
    /// The definition's function index in the member's shape.
    pub function: u32,
    /// The names of the nets it reads that a function outside the unit may write: a slot or a port's net.
    pub reads: Vec<String>,
    /// The names of the nets it writes: a slot or a port's net.
    pub writes: Vec<String>,
}

impl FusedDefinitionNets {
    /// The definition with its nets as the engine's, each found by `net`; a name `net` does not know is refused.
    fn resolved(&self, net: &impl Fn(&str) -> Option<DigitalNetId>) -> Result<FusedDefinition, String> {
        let find = |names: &[String]| -> Result<Vec<DigitalNetId>, String> {
            names.iter().map(|name| net(name).ok_or_else(|| format!("a definition of member {} names net `{name}`, which the unit has no slot or port on", self.member))).collect()
        };
        Ok(FusedDefinition { member: self.member, function: self.function, reads: find(&self.reads)?, writes: find(&self.writes)? })
    }
}

/// What a fused unit stands for: its slots, the site of each record it commits, its members' paths, its commit mask
/// and its members' params.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FusedDevice {
    /// The member nets the unit holds.
    pub slots: Vec<FusedMemberNet>,
    /// The site of each record the unit commits.
    pub sites: Vec<FusedRecordSite>,
    /// The members' paths, by ordinal.
    pub members: Vec<String>,
    /// Where each member stands among the devices when nothing is fused, by ordinal.
    pub places: Vec<FusedMemberPlace>,
    /// The members' definitions, in the order `evaluate` runs them: `evaluate_fault` names the one that faulted by
    /// one more than its position here.
    pub definitions: Vec<FusedDefinitionNets>,
    /// The commit mask of `registers`: its first byte and length.
    pub mask: (u32, u32),
    /// The members' params the unit has ports for.
    pub params: Vec<FusedParam>,
    /// The shortest literal delay, in seconds, of a commit to an input of the unit from outside it, when the unit runs
    /// its later passes inside one call because every such commit lands at an instant's first microstep. A delay that
    /// is no tick of the session lands at the next microstep instead, and the unit is then held to one pass a call.
    pub least_delay: Option<f64>,
}

/// The nets of a unit's state pins once bound.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FusedStateNets {
    /// `registers`.
    pub(crate) registers: Option<DigitalNetId>,
    /// `derived`.
    pub(crate) derived: Option<DigitalNetId>,
    /// `fault`.
    pub(crate) fault: Option<DigitalNetId>,
    /// `trigger`.
    pub(crate) trigger: Option<DigitalNetId>,
    /// `evaluate_fault`.
    pub(crate) evaluate_fault: Option<DigitalNetId>,
    /// `replay`.
    pub(crate) replay: Option<DigitalNetId>,
}

impl FusedDevice {
    /// The name of the state pin of the registers.
    pub const REGISTERS: &'static str = "registers";
    /// The name of the state pin of the definitions.
    pub const DERIVED: &'static str = "derived";
    /// The name of the pin of the faulting member's ordinal.
    pub const FAULT: &'static str = "fault";
    /// The name of the unit's event pin.
    pub const TRIGGER: &'static str = "trigger";
    /// The name of the pin of the member whose definition faulted.
    pub const EVALUATE_FAULT: &'static str = "evaluate_fault";
    /// The name of the pin that marks the definitions the unit's `evaluate` runs alone in a replay.
    pub const REPLAY: &'static str = "replay";

    /// The member nets of the unit, appended to `nets`, and the engine's table of the unit whose state pins are on
    /// `state`; each new net's layout goes into `layouts`. A slot whose state pin the unit lacks is refused by name.
    pub(crate) fn declare(&self, path: &str, state: FusedStateNets, nets: &mut Vec<DigitalNetSpec>, layouts: &mut HashMap<DigitalNetId, SliceLayout>) -> Result<FusedUnit, String> {
        let mut slots = Vec::with_capacity(self.slots.len());
        for slot in &self.slots {
            let held = match slot.pin {
                FusedStatePin::Registers => state.registers,
                FusedStatePin::Derived => state.derived,
            };
            let Some(held) = held else { return Err(format!("unit `{path}`: the slot of `{}` lies in a state pin the unit has not", slot.name)) };
            let net = DigitalNetId(nets.len() as u32);
            nets.push(DigitalNetSpec::discrete(&slot.name, slot.layout.size, slot.layout.align));
            layouts.insert(net, slot.layout.clone());
            slots.push(NetSlice {
                net,
                state: held,
                offset: slot.offset,
                length: slot.layout.size,
                mask_bit: slot.mask_bit,
                previous: slot.previous,
                initial: slot.initial.clone(),
            });
        }
        Ok(FusedUnit {
            registers: state.registers,
            derived: state.derived,
            fault: state.fault,
            trigger: state.trigger,
            evaluate_fault: state.evaluate_fault,
            replay: state.replay,
            mask: self.mask,
            slots,
            sites: self.sites.clone(),
            members: self.members.clone(),
            places: self.places.clone(),
            definitions: Vec::new(),
        })
    }

    /// The unit's definitions with their nets as the engine's, each found by `net` once the unit's slots are declared;
    /// a name `net` does not know is refused.
    pub(crate) fn definitions(&self, net: impl Fn(&str) -> Option<DigitalNetId>) -> Result<Vec<FusedDefinition>, String> {
        self.definitions.iter().map(|definition| definition.resolved(&net)).collect()
    }
}
