//! The current of an instance of two terminals (§8.3): what enters its first one, whatever branches are inside it. A terminal is
//! a port element of a conservative nature; a discrete port and a port of a signal-flow node are none.
//!
//! The current is read from the branches of the instance and of everything below it: of the nodes that are the first terminal from
//! the inside (its port node, what a connection and a merge make one with it), each branch counts with `+1` for a `plus` end among
//! them and `-1` for a `minus` end. A connection to the outside is not followed, so a terminal tied to `gnd` or to the second
//! terminal by the placer reads the current of the instance and not that of the net.

use crate::model::reading::Body;
use crate::model::reading::InstanceHandle;
use crate::model::{NodeRole, OperatorHandle, ReachedItem, Terminal};

/// One branch of the current of an instance: the branch of an instance below it, or of its own, and the sign it enters with.
#[derive(Debug, Clone, Copy)]
pub struct BranchShare<'a> {
    /// The instance whose body holds the branch.
    pub holder: InstanceHandle<'a>,
    /// The index of the branch among the body's.
    pub branch: usize,
    /// Whether the current of the branch leaves through the first terminal, not enters.
    pub negated: bool,
}

/// What the current that enters the first terminal of an instance of two terminals is.
#[derive(Debug, Clone)]
pub enum TerminalCurrent<'a> {
    /// The sum of the branches, at least one.
    Sum(Vec<BranchShare<'a>>),
    /// The branches do not say it: why.
    Unknown(&'static str),
}

/// The nodes of a subtree that are one node inside it, ground the node 0.
struct Nodes {
    /// The node each is one with, itself when it stands for its class.
    above: Vec<usize>,
}

impl Nodes {
    /// Only ground.
    fn new() -> Nodes {
        Nodes { above: vec![0] }
    }

    /// Adds `count` nodes, each its own; returns the first.
    fn add(&mut self, count: usize) -> usize {
        let first = self.above.len();
        self.above.extend(first..first + count);
        first
    }

    /// The node that stands for the class of `node`.
    fn class(&mut self, mut node: usize) -> usize {
        while self.above[node] != node {
            self.above[node] = self.above[self.above[node]];
            node = self.above[node];
        }
        node
    }

    /// Makes `first` and `second` one node.
    fn join(&mut self, first: usize, second: usize) {
        let (first, second) = (self.class(first), self.class(second));
        self.above[first.max(second)] = first.min(second);
    }

    /// The node `terminal` is in the body whose first node is `first`; `None` for a child's own node.
    fn of(first: usize, terminal: Terminal) -> Option<usize> {
        match terminal {
            Terminal::Node(index) => Some(first + index as usize),
            Terminal::Ground => Some(0),
            Terminal::Own(_) => None,
        }
    }
}

/// The instances of a subtree, each with the place of its first node among `Nodes`.
struct InstanceTree<'a> {
    /// The nodes of every instance.
    nodes: Nodes,
    /// Each instance and its first node, the root first.
    instances: Vec<(InstanceHandle<'a>, usize)>,
}

impl<'a> InstanceTree<'a> {
    /// No instance yet, only ground.
    fn new() -> InstanceTree<'a> {
        InstanceTree { nodes: Nodes::new(), instances: Vec::new() }
    }

    /// Joins what the instances from `at` on make one, and adds everything below them.
    fn descend(&mut self, mut at: usize) {
        while let Some((instance, first)) = self.instances.get(at).copied() {
            self.join_below(instance, first);
            at += 1;
        }
    }

    /// Adds `instance`, with its own nodes; returns its first.
    fn place(&mut self, instance: InstanceHandle<'a>) -> usize {
        let first = self.nodes.add(instance.body().nodes().len());
        self.instances.push((instance, first));
        first
    }

    /// Joins what the body of `instance`, whose first node is `first`, makes one, and adds its children.
    fn join_below(&mut self, instance: InstanceHandle<'a>, first: usize) {
        let body: Body<'a> = instance.body();
        for merge in body.merges() {
            self.join(first, merge.plus, merge.minus);
        }
        self.connect(instance, first, |_| true);
    }

    /// Makes the two terminals of the body whose first node is `first` one node.
    fn join(&mut self, first: usize, plus: Terminal, minus: Terminal) {
        if let (Some(plus), Some(minus)) = (Nodes::of(first, plus), Nodes::of(first, minus)) {
            self.nodes.join(plus, minus);
        }
    }

    /// Adds the children of `instance`, whose first node is `first`, that `wanted` names, each joined to what its placement
    /// connects and to what the body reaches into it.
    fn connect(&mut self, instance: InstanceHandle<'a>, first: usize, wanted: impl Fn(&str) -> bool) {
        let body: Body<'a> = instance.body();
        let mut below = Vec::with_capacity(body.children().len());
        for (child, placed) in body.children().iter().zip(instance.children()) {
            let inner = wanted(&child.name).then(|| self.place(placed));
            below.push(inner);
            for (slot, terminal) in child.nodes.iter().enumerate() {
                if let (Some(inner), Some(outer)) = (inner, Nodes::of(first, *terminal)) {
                    self.nodes.join(outer, inner + slot);
                }
            }
        }
        for reach in body.reaches() {
            if let (ReachedItem::Node { node, child_node }, Some(Some(inner))) = (reach.item, below.get(reach.child as usize)) {
                self.nodes.join(first + node as usize, inner + child_node as usize);
            }
        }
    }

    /// The branches of `holder`, whose first node is `first`, among those `indices` names, that end on one of the nodes
    /// `inside` stands for and not on two, each with its sign.
    fn shares(&mut self, inside: usize, holder: InstanceHandle<'a>, first: usize, indices: impl Iterator<Item = usize>) -> Vec<BranchShare<'a>> {
        let branches = holder.body().branches();
        let mut shares = Vec::new();
        for index in indices {
            let Some(branch) = branches.get(index) else { continue };
            let mut at = |terminal| Nodes::of(first, terminal).is_some_and(|node| self.nodes.class(node) == inside);
            let (plus, minus) = (at(branch.plus), at(branch.minus));
            if plus != minus {
                shares.push(BranchShare { holder, branch: index, negated: minus });
            }
        }
        shares
    }

    /// The branches of every instance from `at` on that end on the nodes `inside` stands for.
    fn shares_from(&mut self, inside: usize, at: usize) -> Vec<BranchShare<'a>> {
        let instances = self.instances[at..].to_vec();
        instances.into_iter().flat_map(|(holder, first)| self.shares(inside, holder, first, 0..holder.body().branches().len())).collect()
    }
}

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

impl<'a> TerminalCurrent<'a> {
    /// The sum of `shares`, unknown when there is none.
    fn sum(shares: Vec<BranchShare<'a>>) -> TerminalCurrent<'a> {
        if shares.is_empty() {
            return TerminalCurrent::Unknown("no branch of it reaches its first terminal");
        }
        TerminalCurrent::Sum(shares)
    }
}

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
