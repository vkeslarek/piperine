//! The part of an array net each carrier of each instance stands for. A placement says which part of the parent's
//! array a port is given (`Body::child_windows`); the parent's array may itself be a part of the one above, or be handed
//! down whole through any number of modules, and a carrier read as `inst.name` stands for what the child's does. The part
//! of the net is the composition of the windows on the way to the carrier that declares it.

use std::collections::{HashMap, HashSet};

use crate::ids::{BodyId, IrNetId};
use crate::model::{CarrierRole, CarrierWindow, Ir, ReachedItem};

use super::{Body, InstanceHandle};

impl CarrierWindow {
    /// This window of an array that is itself the window `outer` of another, as a window of the other.
    pub fn within(self, outer: CarrierWindow) -> CarrierWindow {
        CarrierWindow { first: outer.first + self.first, length: self.length }
    }

    /// The first element of the window and the one after its last.
    pub fn bounds(self) -> (u64, u64) {
        (self.first, self.first + self.length.unwrap_or(1))
    }
}

/// The windows of every array net of one design: the tables are built in one pass, and a window is asked for per carrier of
/// an instance. A design with no array of carriers holds no table.
#[derive(Debug)]
pub struct NetWindows {
    /// The nets of arrays of carriers.
    arrays: HashSet<IrNetId>,
    /// Per instance, its position among its parent's children; `None` for the top.
    positions: Vec<Option<usize>>,
    /// Per body, the port slot of each carrier a parent binds: how many of them come before it. `None` for a carrier no
    /// parent binds.
    slots: Vec<Vec<Option<usize>>>,
    /// Per body and reached carrier of it, the child placement and the child's carrier it stands for.
    reached: HashMap<(BodyId, usize), (usize, usize)>,
}

/// One carrier of one instance, on the way from a reader to the carrier that declares the net.
#[derive(Clone, Copy)]
struct CarrierPlace<'ir> {
    /// The instance.
    instance: InstanceHandle<'ir>,
    /// The index of the carrier in the body of the instance.
    carrier: usize,
}

impl CarrierPlace<'_> {
    /// Whether this is the same carrier of the same instance as `other`.
    fn is(&self, other: &CarrierPlace<'_>) -> bool {
        self.instance.id() == other.instance.id() && self.carrier == other.carrier
    }
}

impl NetWindows {
    /// The windows of `ir`.
    pub fn of(ir: &Ir) -> NetWindows {
        let arrays = NetWindows::array_nets(ir);
        if arrays.is_empty() {
            return NetWindows { arrays, positions: Vec::new(), slots: Vec::new(), reached: HashMap::new() };
        }
        let slots = ir.bodies().map(NetWindows::port_slots).collect();
        NetWindows { arrays, positions: NetWindows::child_positions(ir), slots, reached: NetWindows::reached_carriers(ir) }
    }

    /// The nets that hold an array of carriers of the instance that declares them.
    fn array_nets(ir: &Ir) -> HashSet<IrNetId> {
        let mut arrays = HashSet::new();
        for instance in ir.instances() {
            for (c, carrier) in instance.body().carriers().iter().enumerate() {
                if carrier.count.is_some()
                    && let Some(net) = instance.net(c).filter(|net| net.declared_by().id() == instance.id())
                {
                    arrays.insert(net.id());
                }
            }
        }
        arrays
    }

    /// The position of each instance of `ir` among its parent's children.
    fn child_positions(ir: &Ir) -> Vec<Option<usize>> {
        let mut positions = vec![None; ir.instances().count()];
        for instance in ir.instances() {
            for (position, child) in instance.children().enumerate() {
                positions[child.id().index()].get_or_insert(position);
            }
        }
        positions
    }

    /// The port slot of each carrier of `body` a parent binds, as `Body::child_carriers` lists them.
    fn port_slots(body: Body<'_>) -> Vec<Option<usize>> {
        let mut before = 0..;
        body.carriers()
            .iter()
            .map(|carrier| matches!(carrier.role, CarrierRole::In | CarrierRole::Out | CarrierRole::Resolved { port: true, .. }).then(|| before.next()).flatten())
            .collect()
    }

    /// What each reached carrier of each body of `ir` stands for.
    fn reached_carriers(ir: &Ir) -> HashMap<(BodyId, usize), (usize, usize)> {
        let mut reached = HashMap::new();
        for body in ir.bodies() {
            for reach in body.reaches() {
                if let ReachedItem::Carrier { carrier, child_carrier } = reach.item {
                    reached.insert((body.id(), carrier as usize), (reach.child as usize, child_carrier as usize));
                }
            }
        }
        reached
    }

    /// Whether the design holds an array of carriers.
    pub fn has_arrays(&self) -> bool {
        !self.arrays.is_empty()
    }

    /// Whether `net` is the net of an array of carriers.
    pub fn is_array(&self, net: IrNetId) -> bool {
        self.arrays.contains(&net)
    }

    /// The part of its net carrier `carrier` of `instance` stands for: an element or a run of elements of an array net.
    /// `None` for the whole net.
    pub fn window(&self, instance: InstanceHandle<'_>, carrier: usize) -> Option<CarrierWindow> {
        if !instance.net(carrier).is_some_and(|net| self.is_array(net.id())) {
            return None;
        }
        let mut at = CarrierPlace { instance, carrier };
        let mut passed: Vec<CarrierPlace<'_>> = Vec::new();
        let mut found: Option<CarrierWindow> = None;
        // no elaborated design binds a carrier to itself; the walk of one that does ends where it meets it again
        while !passed.iter().any(|before| before.is(&at)) {
            passed.push(at);
            let Some((next, given)) = self.bound_to(at) else { break };
            found = match (found, given) {
                (Some(inner), Some(outer)) => Some(inner.within(outer)),
                (inner, outer) => inner.or(outer),
            };
            at = next;
        }
        found
    }

    /// The part of its net element `element` of carrier `carrier` of `instance` is.
    pub fn element(&self, instance: InstanceHandle<'_>, carrier: usize, element: u64) -> CarrierWindow {
        let named = CarrierWindow { first: element, length: None };
        self.window(instance, carrier).map_or(named, |outer| named.within(outer))
    }

    /// The carrier `at` is bound to, and the window of it that `at` is: for a port, the carrier of the parent its placement
    /// gives; for a carrier read as `inst.name`, the child's. `None` for the carrier that declares the net.
    fn bound_to<'ir>(&self, at: CarrierPlace<'ir>) -> Option<(CarrierPlace<'ir>, Option<CarrierWindow>)> {
        let body = at.instance.body().id();
        if let Some((child, carrier)) = self.reached.get(&(body, at.carrier)).copied() {
            let id = *at.instance.data().children.get(child)?;
            return Some((CarrierPlace { instance: InstanceHandle { ir: at.instance.ir, id }, carrier }, None));
        }
        let slot = self.slots.get(body.index())?.get(at.carrier).copied().flatten()?;
        let parent = at.instance.parent()?;
        let child = self.positions.get(at.instance.id().index()).copied().flatten()?;
        let carrier = parent.body().child_carriers(child).get(slot).copied().flatten()? as usize;
        let given = parent.body().child_windows(child).get(slot).copied().flatten();
        Some((CarrierPlace { instance: parent, carrier }, given))
    }
}
