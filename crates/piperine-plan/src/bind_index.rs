//! `BindIndex`: what `PlanNetlist::circuit` asks of the design per instance, per carrier and per net, built in one
//! pass over the instances: the nets whose initial value a carrier of their declarer holds, the first instances each
//! net is wired to through a port carrier, each instance's position among its parent's children and each body's
//! port slot of each carrier. A checked design gives each net one path (`Ir::check`), so a net is keyed by its id.

use std::collections::{HashMap, HashSet};

use piperine_ir::{BodyId, CarrierRole, InstanceId, Ir, IrNetId, StartItem};

/// The tables of one design the bind reads in place of a scan per instance.
#[derive(Debug)]
pub(crate) struct BindIndex {
    /// The nets with an initial value that a carrier of the instance that declares them holds, bound to them: its constant, or a
    /// param it starts at.
    carried: HashSet<IrNetId>,
    /// Per net, the first two instances (in pre-order) wired to it through an `in` or `out` carrier of their body.
    wired: Vec<[Option<InstanceId>; 2]>,
    /// Per instance, its position among its parent's children; `None` for the top.
    child_positions: Vec<Option<usize>>,
    /// Per body that places a carrier port, the port slot of each carrier: how many `in` or `out` carriers come before it.
    slots: HashMap<BodyId, Vec<usize>>,
}

impl BindIndex {
    /// The tables of `ir`, in one pass over its instances and one over each body's carriers.
    pub(crate) fn of(ir: &Ir) -> BindIndex {
        let mut index = BindIndex { carried: HashSet::new(), wired: vec![[None; 2]; ir.nets().count()], child_positions: vec![None; ir.instances().count()], slots: HashMap::new() };
        for instance in ir.instances() {
            for (position, child) in instance.children().enumerate() {
                index.child_positions[child.id().0 as usize].get_or_insert(position);
            }
            let body = instance.body();
            for (c, carrier) in body.carriers().iter().enumerate() {
                let Some(net) = instance.net(c) else { continue };
                let started = carrier.initial_value.is_some() && carrier.initial_value == net.initial_value() || body.start_param(StartItem::Carrier(c as u32)).is_some();
                if net.declared_by().id() == instance.id() && started {
                    index.carried.insert(net.id());
                }
                if matches!(carrier.role, CarrierRole::In | CarrierRole::Out) {
                    index.wire(net.id(), instance.id());
                }
            }
            index.slots.entry(body.id()).or_insert_with(|| BindIndex::port_slots(body.carriers().iter().map(|carrier| &carrier.role)));
        }
        index
    }

    /// Records that `instance` is wired to `net`, keeping the first two in pre-order.
    fn wire(&mut self, net: IrNetId, instance: InstanceId) {
        let held = &mut self.wired[net.0 as usize];
        if held.contains(&Some(instance)) {
            return;
        }
        if let Some(free) = held.iter_mut().find(|slot| slot.is_none()) {
            *free = Some(instance);
        }
    }

    /// The port slot of each carrier of `roles`: the count of `in` and `out` carriers before it.
    fn port_slots<'r>(roles: impl Iterator<Item = &'r CarrierRole>) -> Vec<usize> {
        let mut before = 0;
        roles
            .map(|role| {
                let slot = before;
                before += usize::from(matches!(role, CarrierRole::In | CarrierRole::Out));
                slot
            })
            .collect()
    }

    /// Whether a carrier of the instance that declares `net`, bound to it, holds the net's initial value.
    pub(crate) fn carries_initial_value(&self, net: IrNetId) -> bool {
        self.carried.contains(&net)
    }

    /// The first instance, in pre-order, other than `instance` that `net` is wired to through a port carrier.
    pub(crate) fn other_instance(&self, net: IrNetId, instance: InstanceId) -> Option<InstanceId> {
        self.wired.get(net.0 as usize)?.iter().flatten().copied().find(|other| *other != instance)
    }

    /// The position of `instance` among its parent's children; `None` for the top.
    pub(crate) fn child_position(&self, instance: InstanceId) -> Option<usize> {
        self.child_positions.get(instance.0 as usize).copied().flatten()
    }

    /// The port slot of carrier `c` of `body`: how many `in` or `out` carriers come before it.
    pub(crate) fn port_slot(&self, body: BodyId, c: usize) -> Option<usize> {
        self.slots.get(&body)?.get(c).copied()
    }
}
