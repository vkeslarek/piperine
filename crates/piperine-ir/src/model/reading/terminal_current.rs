//! The terminals of an instance and their currents (`terminal_current.rs`).

use crate::model::reading::InstanceHandle;
use crate::model::NodeRole;
use crate::model::terminal_current::*;

impl<'a> InstanceHandle<'a> {
    /// The nodes of the body that are terminals of the instance, in declaration order.
    pub fn terminals(&self) -> Vec<u32> {
        let ir = self.body().ir();
        let nodes = self.body().nodes().iter().zip(0u32..);
        nodes.filter(|(node, _)| node.role == NodeRole::Port && ir.nature(node.nature).flow().is_some()).map(|(_, index)| index).collect()
    }

    /// The current that enters the first terminal; `None` for an instance of any other number of terminals than two.
    pub fn first_terminal_current(&self) -> Option<TerminalCurrent<'a>> {
        let [first, second] = self.terminals()[..] else { return None };
        let mut subtree = InstanceTree::new();
        let own = subtree.place(*self);
        subtree.descend(0);
        let inside = subtree.nodes.class(own + first as usize);
        if inside == subtree.nodes.class(own + second as usize) {
            return Some(TerminalCurrent::Unknown("its two terminals are one node inside it, so no branch says what enters"));
        }
        if inside == subtree.nodes.class(0) {
            return Some(TerminalCurrent::Unknown("its first terminal is shorted to `gnd` inside it, so no branch says what enters"));
        }
        Some(TerminalCurrent::sum(subtree.shares_from(inside, 0)))
    }
}
