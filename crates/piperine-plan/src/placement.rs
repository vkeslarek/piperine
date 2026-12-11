//! `FusedPlacement`: one fused domain as the netlist places it (design.md §8.5): the net of each port of its unit, and
//! the `FusedDevice` that says what the unit stands for. Each port is bound to the net its member would be bound to
//! unfused, by that net's name, so the nets outside the domain are the same nets; each internal net of the domain is a
//! slot of the unit's state, named by its own path; each param a member reads is a port whose net the bind seeds
//! with the param's value and files under the member's path.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{InstanceId, Ir};
use piperine_solver::device_authoring::{AnalogError, FusedDefinitionNets, FusedDevice, FusedMemberNet, FusedMemberPlace, FusedParam, FusedRecordSite, FusedStatePin, SliceField, SliceLayout, SolverDomain};
use piperine_solver::prelude::{BindPort, Result};

use crate::fusion::{FusedDomainPlan, FusedNet, FusedSlot, FusedState, FusedUnitPlan, LiteralDelay, NetUsage, UnitPinBinding};
use crate::pin::PinLayout;

/// One fused domain of a design and its unit, ready to be placed.
pub(crate) struct FusedPlacement<'a> {
    /// The design.
    ir: &'a Ir,
    /// The domain's tables.
    domain: &'a FusedDomainPlan,
    /// The domain's unit.
    unit: &'a FusedUnitPlan,
    /// What each instance of the design does with the nets.
    usage: &'a NetUsage,
}

impl<'a> FusedPlacement<'a> {
    /// The placement of `domain`, whose unit is `unit`, of the design `ir`, whose instances use the nets as `usage` says.
    pub(crate) fn new(ir: &'a Ir, domain: &'a FusedDomainPlan, unit: &'a FusedUnitPlan, usage: &'a NetUsage) -> FusedPlacement<'a> {
        FusedPlacement { ir, domain, unit, usage }
    }

    /// The path the unit is placed at: `fused:<domain>`, the name of its module, which no instance path takes.
    pub(crate) fn path(index: usize) -> String {
        format!("fused:{index}")
    }

    /// The members of the domain.
    pub(crate) fn members(&self) -> &'a [InstanceId] {
        &self.domain.domain.members
    }

    /// The path of each design net internal to the domain: a slot of the unit, which no device outside it reads.
    pub(crate) fn internal_nets(&self) -> impl Iterator<Item = String> + '_ {
        self.domain.boundary.internal.iter().filter(|net| matches!(net, FusedNet::Design(_))).map(|net| net.path(self.ir))
    }

    /// The net of each port of the unit, in port order, by the name of the net its member is bound to unfused.
    pub(crate) fn ports(&self) -> Result<Vec<BindPort>> {
        self.unit.ports.iter().map(|binding| self.port_net(*binding).map(BindPort::Net)).collect()
    }

    /// What the unit stands for: its slots, record sites, members, definitions, commit mask and members' params;
    /// `places` says where each member stands among the devices when nothing is fused.
    pub(crate) fn device(&self, places: &BTreeMap<InstanceId, FusedMemberPlace>) -> Result<FusedDevice> {
        Ok(FusedDevice {
            slots: self.slots()?,
            sites: self.domain.sites.sites.iter().map(|site| FusedRecordSite { statement: site.statement, reaction: site.reaction, member_statement: site.member_statement }).collect(),
            members: self.members().iter().map(|member| self.ir.instance(*member).path().to_string()).collect(),
            places: self.members().iter().map(|member| places.get(member).copied().unwrap_or_default()).collect(),
            definitions: self.definitions()?,
            mask: self.domain.state.mask,
            params: self.params()?,
            least_delay: self.domain.stability.least_delay.filter(|_| self.domain.stability.is_closed()).map(LiteralDelay::seconds),
        })
    }

    /// Each definition of the domain in its static order (the order `evaluate` runs them), with the nets it reads and
    /// writes that the unit has a slot or a port's net on, by name: what the engine orders it by when nothing is fused.
    fn definitions(&self) -> Result<Vec<FusedDefinitionNets>> {
        let mut held: BTreeSet<String> = self.domain.state.registers.iter().chain(&self.domain.state.derived).map(|slot| slot.name.clone()).collect();
        held.extend(self.unit.ports.iter().filter_map(|binding| match binding {
            UnitPinBinding::Net(net) => Some(net.path(self.ir)),
            UnitPinBinding::Param { .. } | UnitPinBinding::Record { .. } => None,
        }));
        let names = |nets: &[FusedNet]| nets.iter().map(|net| net.path(self.ir)).filter(|name| held.contains(name)).collect();
        let ordinals = MemberOrdinals::of(self.members());
        let mut definitions = Vec::with_capacity(self.domain.order.definitions.len());
        for (member, function) in &self.domain.order.definitions {
            let ordinal = ordinals.of_member(*member);
            let nets = self.usage.instance(*member).functions.iter().find(|nets| nets.function == *function);
            let (Some(ordinal), Some(nets)) = (ordinal, nets) else {
                return Err(self.error(format!("the definition {function} of `{}` is no function of a member", self.ir.instance(*member).path())));
            };
            definitions.push(FusedDefinitionNets { member: ordinal as u32, function: *function, reads: names(&nets.reads), writes: names(&nets.writes) });
        }
        Ok(definitions)
    }

    /// The name of the net `binding` is: a net's path, `{member}.{param}` for a param, `{member}.{stream}` for a
    /// record stream (the name the member's own record pin gives its net).
    fn port_net(&self, binding: UnitPinBinding) -> Result<String> {
        match binding {
            UnitPinBinding::Net(net) => Ok(net.path(self.ir)),
            UnitPinBinding::Param { instance, param } => Ok(format!("{}.{}", self.ir.instance(instance).path(), self.param_name(instance, param)?)),
            UnitPinBinding::Record { instance, stream } => {
                let held = self.ir.instance(instance);
                let name = held.body().streams().get(stream as usize).map(|s| s.name.clone());
                let name = name.ok_or_else(|| self.error(format!("stream {stream} of `{}` is out of range", held.path())))?;
                Ok(format!("{}.{name}", held.path()))
            }
        }
    }

    /// The name of param `param` of `instance`'s body.
    fn param_name(&self, instance: InstanceId, param: u32) -> Result<String> {
        let held = self.ir.instance(instance);
        let name = held.body().params().get(param as usize).map(|p| p.name.clone());
        name.ok_or_else(|| self.error(format!("param {param} of `{}` is out of range", held.path())))
    }

    /// Each param port: the member, the param, the port's net and the value the instance gives the param.
    fn params(&self) -> Result<Vec<FusedParam>> {
        let mut params = Vec::new();
        for binding in &self.unit.ports {
            let UnitPinBinding::Param { instance, param } = *binding else { continue };
            let held = self.ir.instance(instance);
            let declared = held.body().params().get(param as usize).map(|p| p.value_type.clone());
            let given = held.params().get(param as usize).copied();
            let (Some(value_type), Some(given)) = (declared, given) else {
                return Err(self.error(format!("param {param} of `{}` is out of range", held.path())));
            };
            let seed = PinLayout::bytes_in(self.ir, &value_type, given).ok_or_else(|| self.error(format!("param {param} of `{}` holds a value no pin holds", held.path())))?;
            let name = self.param_name(instance, param)?;
            params.push(FusedParam { member: held.path().to_string(), net: format!("{}.{name}", held.path()), param: name, seed });
        }
        Ok(params)
    }

    /// The slot of every internal net: the registers (each with its mask bit, in register order) and the definitions.
    fn slots(&self) -> Result<Vec<FusedMemberNet>> {
        let state = &self.domain.state;
        let mut slots = Vec::with_capacity(state.registers.len() + state.derived.len());
        for (bit, slot) in state.registers.iter().enumerate() {
            slots.push(self.slot(slot, FusedStatePin::Registers, Some(bit as u32), &state.register_previous)?);
        }
        for slot in &state.derived {
            slots.push(self.slot(slot, FusedStatePin::Derived, None, &state.derived_previous)?);
        }
        Ok(slots)
    }

    /// The member net of `slot` in `pin`, its previous slot found in `previous`.
    fn slot(&self, slot: &FusedSlot, pin: FusedStatePin, mask_bit: Option<u32>, previous: &[FusedSlot]) -> Result<FusedMemberNet> {
        Ok(FusedMemberNet {
            name: slot.name.clone(),
            pin,
            offset: slot.offset,
            layout: self.layout(&slot.net, slot)?,
            initial: slot.initial.clone(),
            mask_bit,
            previous: previous.iter().find(|held| held.net == slot.net).map(|held| held.offset),
        })
    }

    /// The layout of `net`, whose slot is `slot`: its value type's leaves.
    fn layout(&self, net: &FusedNet, slot: &FusedSlot) -> Result<SliceLayout> {
        let (value_type, _) = FusedState::type_and_initial(self.ir, &BTreeMap::new(), net);
        let layout = PinLayout::in_ir(self.ir, &value_type).ok_or_else(|| self.error(format!("the net `{}` holds a type no pin holds", slot.name)))?;
        let fields = layout.fields().iter().map(|field| SliceField { name: field.name.as_str().to_string(), leaf: field.leaf, offset: field.offset, count: field.count }).collect();
        Ok(SliceLayout { size: slot.length, align: slot.align, fields })
    }

    /// An error of placing the unit, naming its first member.
    fn error(&self, what: String) -> AnalogError {
        let first = self.members().first().map_or_else(String::new, |member| format!(" of `{}`", self.ir.instance(*member).path()));
        AnalogError::simple(SolverDomain::Digital, format!("the fused unit{first}: {what}"))
    }
}

/// The ordinal of each member of a fused domain among its members, built once: what a definition names its member by.
#[derive(Debug)]
pub(crate) struct MemberOrdinals {
    /// Each member's first position among the members.
    ordinals: BTreeMap<InstanceId, usize>,
}

impl MemberOrdinals {
    /// The ordinals of `members`: each one's first position, what a search of `members` for it returns.
    pub(crate) fn of(members: &[InstanceId]) -> MemberOrdinals {
        let mut ordinals = BTreeMap::new();
        for (ordinal, member) in members.iter().enumerate() {
            ordinals.entry(*member).or_insert(ordinal);
        }
        MemberOrdinals { ordinals }
    }

    /// The ordinal of `member`, or `None` when it is no member.
    pub(crate) fn of_member(&self, member: InstanceId) -> Option<usize> {
        self.ordinals.get(&member).copied()
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::InstanceId;

    use super::MemberOrdinals;

    /// The search `FusedPlacement::definitions` ran before the map: the first position of `member` in `members`.
    struct MemberSearch;

    impl MemberSearch {
        /// The first position of `member` in `members`.
        fn position(members: &[InstanceId], member: InstanceId) -> Option<usize> {
            members.iter().position(|held| *held == member)
        }
    }

    #[test]
    fn the_ordinal_of_a_member_is_its_first_position_as_the_search_found_it() {
        let members: Vec<InstanceId> = [7, 3, 9, 3, 0, 12, 7, 5].into_iter().map(InstanceId).collect();
        let ordinals = MemberOrdinals::of(&members);
        for asked in (0..16).map(InstanceId) {
            assert_eq!(ordinals.of_member(asked), MemberSearch::position(&members, asked), "member {asked:?}");
        }
        assert_eq!(MemberOrdinals::of(&[]).of_member(InstanceId(0)), None);
    }
}
