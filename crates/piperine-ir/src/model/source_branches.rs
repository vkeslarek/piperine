//! The branches the current of an instance is sought among (§8.3): those the `analog` blocks of its own module write that have an
//! end on a port of the module, or all of them when none has.

use std::collections::HashSet;

use crate::model::reading::Body;
use crate::model::{Branch, Hoisted, NodeRole, OperatorHandle, Terminal};

/// A module whose items a body holds: the body's own, or an operator placed in it.
struct SourceBranches<'a> {
    /// The body.
    body: Body<'a>,
    /// The operator; `None` for the module of the body.
    operator: Option<&'a Hoisted>,
}

impl<'a> SourceBranches<'a> {
    /// The branches the module writes, those with an end on a port alone where there is one, each with its index in the body.
    fn candidate_branches(&self) -> Vec<(usize, &'a Branch)> {
        let ports = self.port_nodes();
        let written = self.written();
        let is_port = |terminal: &Terminal| matches!(terminal, Terminal::Node(node) if ports.contains(node));
        let at_ports: Vec<(usize, &'a Branch)> = written.iter().filter(|(_, branch)| is_port(&branch.plus) || is_port(&branch.minus)).copied().collect();
        if at_ports.is_empty() { written } else { at_ports }
    }

    /// The branches the module writes.
    fn written(&self) -> Vec<(usize, &'a Branch)> {
        match self.operator {
            Some(operator) => operator.branches.iter().filter_map(|index| self.body.branches().get(*index as usize).map(|branch| (*index as usize, branch))).collect(),
            None => self.body.own_branches(),
        }
    }

    /// The nodes that are a port of the module: the port itself, the node inside the measuring branch of its `inflow()`, which is what
    /// the module's code names there, and a node a branch held at zero makes one with either (§11 rule 3).
    fn port_nodes(&self) -> HashSet<u32> {
        let mut ports: HashSet<u32> = (0..self.body.nodes().len() as u32).filter(|node| self.is_port(*node)).collect();
        ports.extend(self.inflow_branches().filter_map(|index| self.body.branches().get(index as usize)).filter_map(|branch| SourceBranches::node(branch.minus)));
        loop {
            let ends = self.body.merges().iter().filter_map(|merge| Some((SourceBranches::node(merge.plus)?, SourceBranches::node(merge.minus)?)));
            let joined: Vec<u32> = ends.filter(|(plus, minus)| ports.contains(plus) != ports.contains(minus)).flat_map(|(plus, minus)| [plus, minus]).collect();
            if joined.is_empty() {
                return ports;
            }
            ports.extend(joined);
        }
    }

    /// Whether the node `node` is a port. The port of an operator is the node its placer connects there, so every node a branch of an
    /// operator ends on that is not one of the operator's own is a port.
    fn is_port(&self, node: u32) -> bool {
        let node = &self.body.nodes()[node as usize];
        match self.operator {
            Some(operator) => !operator.holds(&node.name),
            None => node.role == NodeRole::Port,
        }
    }

    /// The branches that measure an `inflow()` of the module's ports.
    fn inflow_branches(&self) -> impl Iterator<Item = u32> + use<'a> {
        let (operator, body) = (self.operator, self.body);
        let of_the_body = body.inflows().iter().filter(move |_| operator.is_none()).map(|inflow| inflow.branch);
        operator.into_iter().flat_map(|operator| operator.inflows.iter().copied()).chain(of_the_body)
    }

    /// The node `terminal` is; `None` for ground.
    fn node(terminal: Terminal) -> Option<u32> {
        match terminal {
            Terminal::Node(node) => Some(node),
            Terminal::Ground | Terminal::Own(_) => None,
        }
    }
}

impl<'a> Body<'a> {
    /// The branches the current of an instance of this body is sought among (§8.3), each with its index.
    pub fn source_branches(&self) -> Vec<(usize, &'a Branch)> {
        SourceBranches { body: *self, operator: None }.candidate_branches()
    }
}

impl<'a> OperatorHandle<'a> {
    /// The branches the current of the operator is sought among (§8.3), each with its index in the body of its placer.
    pub fn source_branches(&self) -> Vec<(usize, &'a Branch)> {
        SourceBranches { body: self.placer().body(), operator: Some(self.record()) }.candidate_branches()
    }

    /// Every branch the module of the operator writes, each with its index in the body of its placer.
    pub fn written_branches(&self) -> Vec<(usize, &'a Branch)> {
        SourceBranches { body: self.placer().body(), operator: Some(self.record()) }.written()
    }
}
