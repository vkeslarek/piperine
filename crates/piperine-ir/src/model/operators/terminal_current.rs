//! The terminal current of an operator (`terminal_current.rs`).

use crate::model::{OperatorHandle, Terminal};
use crate::model::terminal_current::*;

impl<'a> OperatorHandle<'a> {
    /// [`InstanceHandle::first_terminal_current`] of an operator, whose branches are those its own code and the placements
    /// below it opened in the body of its placer, and those of the instances it places there.
    pub fn first_terminal_current(&self) -> Option<TerminalCurrent<'a>> {
        let record = self.record();
        let [first, second] = record.ports[..] else { return None };
        let (placer, body) = (self.placer(), self.placer().body());
        let below = |name: &str| name == record.name || record.holds(name);
        let owned = body.hoisted().iter().filter(|other| below(&other.name)).flat_map(|other| other.branches.iter().chain(&other.inflows));
        let mut subtree = InstanceTree::new();
        let base = subtree.nodes.add(body.nodes().len());
        // a merge of the placer's own nodes is outside the operator
        let own = |terminal| matches!(terminal, Terminal::Node(node) if record.holds(&body.nodes()[node as usize].name));
        for merge in body.merges().iter().filter(|merge| own(merge.plus) || own(merge.minus)) {
            subtree.join(base, merge.plus, merge.minus);
        }
        subtree.connect(placer, base, |name| record.holds(name));
        subtree.descend(0);
        let inside = subtree.nodes.class(Nodes::of(base, first)?);
        let shared = inside == subtree.nodes.class(Nodes::of(base, second)?);
        let mut shares = subtree.shares(inside, placer, base, owned.map(|index| *index as usize));
        shares.extend(subtree.shares_from(inside, 0));
        // ground, or one node for both terminals, does not tell the branches of the first apart from the others
        if (shared || first == Terminal::Ground) && shares.len() > 1 {
            return Some(TerminalCurrent::Unknown("its first terminal is connected to `gnd` or to its second, so its branches there are not told apart"));
        }
        Some(TerminalCurrent::sum(shares))
    }
}
