//! The paths of a design, looked up by name: a host resolves as many names as a design has nets, so a scan for each is
//! quadratic.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::model::Ir;

/// Where each path of a design stands in its arena, and which carrier declares each net.
#[derive(Debug, Default)]
pub(crate) struct PathIndex {
    /// The index of the instance at each path.
    pub(crate) instances: HashMap<String, u32>,
    /// The index of the node at each path.
    pub(crate) nodes: HashMap<String, u32>,
    /// The index of the net at each path.
    pub(crate) nets: HashMap<String, u32>,
    /// The index of each node a merge removed, among the aliases.
    pub(crate) aliases: HashMap<String, usize>,
    /// For each net, the place of the carrier it is of among those of the body that declares it.
    pub(crate) carriers: HashMap<u32, usize>,
}

impl PathIndex {
    /// The index of `ir`; of two entries with one path the first stands.
    fn of(ir: &Ir) -> PathIndex {
        let mut index = PathIndex::default();
        for (at, instance) in ir.instances.iter().enumerate() {
            index.instances.entry(instance.path.clone()).or_insert(at as u32);
            for (carrier, net) in instance.nets.iter().enumerate() {
                if ir.nets.get(net.index()).is_some_and(|data| data.declared_by.index() == at) {
                    index.carriers.entry(net.index() as u32).or_insert(carrier);
                }
            }
        }
        for (at, node) in ir.nodes.iter().enumerate() {
            index.nodes.entry(node.path.clone()).or_insert(at as u32);
        }
        for (at, net) in ir.nets.iter().enumerate() {
            index.nets.entry(net.path.clone()).or_insert(at as u32);
        }
        for (at, alias) in ir.aliases.iter().enumerate() {
            index.aliases.entry(alias.path.clone()).or_insert(at);
        }
        index
    }
}

/// The memo of [`PathIndex`]. It is derived data: it never takes part in equality, cloning or serialization.
#[derive(Debug, Default)]
pub(crate) struct PathIndexMemo {
    index: OnceLock<PathIndex>,
}

impl PathIndexMemo {
    /// The index of `ir`, built on the first call.
    pub(crate) fn of(&self, ir: &Ir) -> &PathIndex {
        self.index.get_or_init(|| PathIndex::of(ir))
    }
}

impl Clone for PathIndexMemo {
    fn clone(&self) -> Self {
        PathIndexMemo::default()
    }
}

impl PartialEq for PathIndexMemo {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
