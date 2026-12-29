//! `PortPath`: what the path of a port of a placed instance reads. A port has no node and no net of its own: it stands for
//! what its placement connects, which the host reads by the port's path too (Part VI §21: every node and carrier of the
//! elaborated netlist).

use piperine_ir::{CarrierRole, InstanceHandle, Ir, NetHandle, NetWindows, NodeRef};

use crate::probe::Probe;

/// What a port stands for.
pub(crate) enum PortTarget {
    /// The node of the design it is connected to, by its id.
    Node(usize),
    /// The reference node, or a node merged with it.
    Ground,
    /// The path of the net, of the element of an array net, or of the leaf of it: a path `Probe::resolve` reads.
    Net(String),
    /// A part of an array net of more than one element: the subscripts of each, as the port names them.
    Elements(Vec<String>),
    /// The element or the leaf the path names is not there.
    Absent(String),
}

/// A port of an instance named by a path, and what the path writes after the name of the port.
pub(crate) struct PortPath<'ir> {
    /// The instance that has the port.
    instance: InstanceHandle<'ir>,
    /// What follows the instance in the path: the name of the port, and the leaf of it.
    named: &'ir str,
}

impl<'ir> PortPath<'ir> {
    /// What `path`, a full one, reads when it names a port, or a leaf of one, of an instance of `ir`; `None` when it names none. The
    /// longest path of an instance wins.
    pub(crate) fn target(ir: &'ir Ir, path: &'ir str) -> Option<PortTarget> {
        path.rmatch_indices('.').find_map(|(dot, _)| {
            let port = PortPath { instance: ir.instance_at(&path[..dot])?, named: &path[dot + 1..] };
            port.node().or_else(|| port.carrier())
        })
    }

    /// What the port of nodes of this name is connected to.
    fn node(&self) -> Option<PortTarget> {
        let at = self.instance.body().nodes().iter().position(|node| node.name == self.named)?;
        Some(match self.instance.binding(at)? {
            NodeRef::Node(id) => PortTarget::Node(id.index()),
            NodeRef::Ground => PortTarget::Ground,
        })
    }

    /// What the carrier port of this name, or the leaf of it, is connected to.
    fn carrier(&self) -> Option<PortTarget> {
        let (at, leaf) = self.carrier_and_leaf()?;
        let net = self.instance.net(at)?;
        let windows = NetWindows::of(self.instance.body().ir());
        let Some(window) = windows.window(self.instance, at) else { return Some(PortTarget::Net(format!("{}{leaf}", net.path()))) };
        if window.length.is_none() {
            return Some(PortTarget::Net(format!("{}{}{leaf}", net.path(), Self::subscripts(&net, window.first)?)));
        }
        if leaf.is_empty() {
            return Some(PortTarget::Elements(self.elements(at)));
        }
        let Some((element, inside)) = self.element(at, leaf) else {
            // a row of a port that is a part of a nested array
            let row: Vec<String> = self.elements(at).iter().filter_map(|element| element.strip_prefix(leaf)).filter(|rest| !rest.is_empty()).map(str::to_string).collect();
            if !row.is_empty() {
                return Some(PortTarget::Elements(row));
            }
            return Some(PortTarget::Absent(format!("the port has the elements {}", self.elements(at).join(", "))));
        };
        let place = windows.element(self.instance, at, element).first;
        Some(PortTarget::Net(format!("{}{}{inside}", net.path(), Self::subscripts(&net, place)?)))
    }

    /// The carrier port the path names, by its index in the body, and the leaf written after its name: the port with the longest
    /// name, for a field of a bundle (`tx.data`) holds a dot of its own.
    fn carrier_and_leaf(&self) -> Option<(usize, &'ir str)> {
        let carriers = self.instance.body().carriers();
        let ports = carriers.iter().enumerate().filter(|(_, carrier)| matches!(carrier.role, CarrierRole::In | CarrierRole::Out | CarrierRole::Resolved { port: true, .. }));
        let named = ports.filter_map(|(at, carrier)| Some((at, self.named.strip_prefix(carrier.name.as_str())?)));
        named.filter(|(_, leaf)| leaf.is_empty() || leaf.starts_with(['[', '.'])).min_by_key(|(_, leaf)| leaf.len())
    }

    /// The place, in the array port `at`, of the element the subscripts at the start of `leaf` name, and what follows them.
    fn element(&self, at: usize, leaf: &'ir str) -> Option<(u64, &'ir str)> {
        let body = self.instance.body();
        let carrier = &body.carriers()[at];
        let names = body.element_names(&carrier.name);
        let levels = names.map_or(1, |names| names.lengths.len());
        let mut rest = leaf;
        let mut indexes = Vec::with_capacity(levels);
        while indexes.len() < levels {
            let (index, after) = rest.strip_prefix('[')?.split_once(']')?;
            indexes.push(index.trim().parse::<u64>().ok()?);
            rest = after;
        }
        let place = match names {
            Some(names) => names.stored(&indexes)?,
            None => indexes[0],
        };
        (place < carrier.count?).then_some((place, rest))
    }

    /// The subscripts of every element of the array port `at`, in order.
    fn elements(&self, at: usize) -> Vec<String> {
        let body = self.instance.body();
        let carrier = &body.carriers()[at];
        (0..carrier.count.unwrap_or(0)).map(|element| Self::written(body.element_names(&carrier.name).and_then(|names| names.indexes(element)).unwrap_or_else(|| vec![element]))).collect()
    }

    /// The subscripts the element at the place `place` of the array net `net` is named by.
    fn subscripts(net: &NetHandle<'_>, place: u64) -> Option<String> {
        let (declared, carrier) = Probe::declaration(net)?;
        let indexes = match declared.body().element_names(&carrier.name) {
            Some(names) => names.indexes(place)?,
            None => vec![place],
        };
        Some(Self::written(indexes))
    }

    /// `indexes` as a path writes them: `[1][0]`.
    fn written(indexes: Vec<u64>) -> String {
        indexes.iter().map(|index| format!("[{index}]")).collect()
    }
}
