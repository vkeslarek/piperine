//! The faults of a circuit that no value can cure, read from the `Ir` alone (Part V §16, `E0503`): a set of nodes that no
//! branch ties to `gnd`, and a loop of potential contributions that leaves its currents or its voltages undetermined.
//!
//! Both are certificates, not guesses. The current balances of the nodes of an island add up to `0 = 0`. Around a loop of
//! potential branches whose currents no equation reads, the current that circulates appears in no equation; around one
//! whose equations read no unknown, the equations add up to a constant. Whatever a proof does not cover is left to the run.
//! No module is named here: only what the `analog` block of each body declares decides. The cost is linear in the design.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use piperine_ir::{Body, BodyId, BranchKind, DependencyTarget, ExpressionId, HistoryOperator, HistoryRole, InstanceHandle, InstanceId, Ir, IrContribution, NodeId, NodeRef, NodeRole, QuantityRole, Terminal};

/// How `ddt` is read when a loop is judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DerivativeReading {
    /// A `ddt` reads what its argument reads: what is found holds in every analysis.
    AnySolve,
    /// A `ddt` is 0, as in an equilibrium solve (§16.2): an inductor beside a source is a loop there.
    Equilibrium,
}

/// What a host ties to `gnd` at a node, beside what the design declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieKind {
    /// A potential source: a host source on a top port, a forced node, a held node. It is a branch of a loop too.
    Source,
    /// A path with an impedance, such as the reference impedance of an S-parameter port. It closes no loop.
    Load,
}

/// One tie of a node to `gnd` that the design does not declare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostTie {
    /// The node tied.
    pub node: NodeId,
    /// What ties it.
    pub kind: TieKind,
}

/// The kind of a circuit fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CircuitFaultKind {
    /// Nodes joined to one another that no branch ties to `gnd`.
    NoPathToGround,
    /// Potential contributions in a loop that no equation resolves.
    PotentialLoop,
}

/// One fault of a circuit, by the names of the design.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitFault {
    /// What is wrong.
    pub kind: CircuitFaultKind,
    /// The paths of the instances of the island or the loop.
    pub instances: Vec<String>,
    /// The paths of the nodes of the island or the loop; `gnd` for the reference.
    pub nets: Vec<String>,
    /// The ports of those instances on those nodes, as `instance.port`.
    pub terminals: Vec<String>,
    /// The paths of the nodes a host or an initial value ties to `gnd` in the loop.
    pub tied: Vec<String>,
    /// Whether the loop is one only where every `ddt` is 0.
    pub at_equilibrium: bool,
}

/// What the loop and island rules read of one branch of a body.
#[derive(Debug, Clone, Copy, Default)]
struct BranchFacts {
    /// The branch has a contribution or measures an `inflow()`: it joins its ends.
    conducts: bool,
    /// Every solve gives the branch a potential contribution.
    always_potential: bool,
    /// Its equation reads an unknown outside a `ddt`.
    reads: bool,
    /// Its equation reads an unknown inside a `ddt`.
    reads_derivative: bool,
    /// Some equation reads its current outside a `ddt`.
    current_read: bool,
    /// Some equation reads its current inside a `ddt`.
    current_read_derivative: bool,
}

impl BranchFacts {
    /// The facts of every branch of `body`.
    fn of_body(body: Body<'_>) -> Vec<BranchFacts> {
        let mut facts = vec![BranchFacts::default(); body.branches().len()];
        let contributions = body.contributions();
        for contribution in &contributions {
            facts[contribution.branch as usize].conducts = true;
        }
        for inflow in body.inflows() {
            facts[inflow.branch as usize].conducts = true;
        }
        let potential = |b: u32| body.branches()[b as usize].kind != BranchKind::Flow;
        for b in (0..facts.len() as u32).filter(|b| potential(*b)) {
            facts[b as usize].always_potential = Self::covered(contributions.iter().filter(|c| c.branch == b && c.quantity == QuantityRole::Potential));
            facts[b as usize].reads = Self::reads_unknown(body, DependencyTarget::Flow(b));
            facts[b as usize].reads_derivative = Self::reads_unknown(body, DependencyTarget::Charge(b));
        }
        let branches = facts.len() as u32;
        let mut equations: Vec<DependencyTarget> = (0..branches).map(DependencyTarget::Flow).collect();
        equations.extend((0..body.limits().len() as u32).map(DependencyTarget::Limit));
        let mut derivatives: Vec<DependencyTarget> = (0..branches).map(DependencyTarget::Charge).collect();
        for (site, data) in body.history_sites().iter() {
            let into = if data.operator == HistoryOperator::Derivative { &mut derivatives } else { &mut equations };
            into.extend(data.operator.roles().iter().map(|(role, _): &(HistoryRole, _)| DependencyTarget::History(site, *role)));
        }
        for target in equations {
            for b in body.flow_reads(target) {
                facts[b as usize].current_read = true;
            }
        }
        for target in derivatives {
            for b in body.flow_reads(target) {
                facts[b as usize].current_read_derivative = true;
            }
        }
        facts
    }

    /// Whether `target` reads a node, a current or the output of a `limit` or of an operator with a state that is no `ddt`.
    fn reads_unknown(body: Body<'_>, target: DependencyTarget) -> bool {
        let read = body.dependencies(target);
        let is_state = |site| body.history_sites().get(site).is_none_or(|data| data.operator != HistoryOperator::Derivative);
        !read.nodes.is_empty() || !body.flow_reads(target).is_empty() || !read.limits.is_empty() || read.histories.iter().any(|site| is_state(*site))
    }

    /// Whether the conditions of `contributions` cover every case: one is unconditional, or both arms of some `if` are
    /// covered, arm by arm from the innermost.
    fn covered<'a, 'b: 'a>(contributions: impl Iterator<Item = &'a IrContribution<'b>>) -> bool {
        let mut arms: BTreeSet<(usize, Vec<(ExpressionId, bool)>)> =
            contributions.map(|c| c.conditions.iter().map(|condition| (condition.expression, condition.holds)).collect::<Vec<_>>()).map(|arm| (arm.len(), arm)).collect();
        while let Some((length, arm)) = arms.pop_last() {
            let Some((condition, holds)) = arm.last().copied() else { return true };
            let mut other = arm.clone();
            other[length - 1] = (condition, !holds);
            if arms.remove(&(length, other)) {
                let mut both = arm;
                both.pop();
                arms.insert((length - 1, both));
            }
        }
        false
    }
}

/// A union of points, by the smallest number of steps to a representative.
struct PointSets {
    /// The parent of each point; a representative is its own.
    parent: Vec<usize>,
}

impl PointSets {
    /// `count` points, each alone.
    fn new(count: usize) -> PointSets {
        PointSets { parent: (0..count).collect() }
    }

    /// The representative of the set of `point`.
    fn find(&mut self, mut point: usize) -> usize {
        while self.parent[point] != point {
            self.parent[point] = self.parent[self.parent[point]];
            point = self.parent[point];
        }
        point
    }

    /// Joins the sets of `a` and `b`; `false` when they were one already.
    fn join(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        self.parent[a.max(b)] = a.min(b);
        a != b
    }
}

/// One potential branch of the design, or one potential source of a host.
#[derive(Debug, Clone, Copy)]
struct LoopEdge {
    /// The two points it joins.
    ends: [usize; 2],
    /// The instance whose branch it is; `None` for a tie of a host.
    instance: Option<InstanceId>,
}

/// One cycle of potential branches.
#[derive(Debug, Default)]
struct Cycle {
    /// The instances whose branches it holds.
    instances: BTreeSet<InstanceId>,
    /// The points it passes.
    points: BTreeSet<usize>,
    /// The points a tie of a host in it holds.
    tied: BTreeSet<usize>,
}

impl Cycle {
    /// Takes `edge` into the cycle.
    fn take(&mut self, edge: &LoopEdge) {
        self.points.extend(edge.ends);
        match edge.instance {
            Some(instance) => {
                self.instances.insert(instance);
            }
            None => {
                self.tied.insert(edge.ends[0]);
            }
        }
    }
}

/// The circuit of a design as its faults are judged: the points (every node, then `gnd`) and the branches on them.
pub struct CircuitFaults<'a> {
    /// The design.
    ir: &'a Ir,
    /// The ties of the host.
    ties: Vec<HostTie>,
    /// Whether the host's sources on the top's ports are left out of the loops.
    ports_open: bool,
    /// The facts of the branches of each body placed.
    bodies: BTreeMap<BodyId, Vec<BranchFacts>>,
}

impl<'a> CircuitFaults<'a> {
    /// The circuit of `ir`, with no tie of a host.
    pub fn of(ir: &'a Ir) -> CircuitFaults<'a> {
        let mut bodies = BTreeMap::new();
        for instance in ir.instances() {
            bodies.entry(instance.body().id()).or_insert_with(|| BranchFacts::of_body(instance.body()));
        }
        CircuitFaults { ir, ties: Vec::new(), ports_open: false, bodies }
    }

    /// This circuit with `ties` to `gnd` besides.
    pub fn with_ties(mut self, ties: Vec<HostTie>) -> CircuitFaults<'a> {
        self.ties = ties;
        self
    }

    /// This circuit with no host: the source the `Ir` places on each node port of the top (§8.1.14) still joins the port
    /// to `gnd`, but closes no loop, since what drives the port is not yet said.
    pub fn without_host(mut self) -> CircuitFaults<'a> {
        self.ports_open = true;
        self
    }

    /// Whether `instance` is the host's source on a node port of the top, at `<top>.<port>.source`.
    fn is_host_source(&self, instance: InstanceHandle<'a>) -> bool {
        let top = self.ir.top();
        let ports = top.body().nodes().iter().filter(|node| node.role == NodeRole::Port);
        instance.parent().is_some_and(|parent| parent.id() == top.id())
            && instance.name() == "source"
            && ports.map(|port| format!("{}.{}.source", top.path(), port.name)).any(|path| path == instance.path())
    }

    /// The point of `gnd`.
    fn ground(&self) -> usize {
        self.ir.nodes().count()
    }

    /// The point `terminal` of a branch of `instance` is.
    fn point(&self, instance: InstanceHandle<'a>, terminal: Terminal) -> Option<usize> {
        match terminal {
            Terminal::Ground => Some(self.ground()),
            Terminal::Node(node) => Some(match instance.binding(node as usize)? {
                NodeRef::Node(id) => id.index(),
                NodeRef::Ground => self.ground(),
            }),
            Terminal::Own(_) => None,
        }
    }

    /// Every branch that conducts, with its instance, its facts and its two points.
    fn branches(&self) -> impl Iterator<Item = (InstanceHandle<'a>, BranchFacts, [usize; 2])> + '_ {
        self.ir.instances().flat_map(move |instance| {
            let facts = &self.bodies[&instance.body().id()];
            instance.body().branches().iter().zip(facts).filter(|(_, facts)| facts.conducts).filter_map(move |(branch, facts)| {
                Some((instance, *facts, [self.point(instance, branch.plus)?, self.point(instance, branch.minus)?]))
            })
        })
    }

    /// The sets of nodes, joined by branches, that neither a branch nor a tie joins to `gnd`. A node of a nature with no
    /// flow has no current balance, and the ports of a foreign device may conduct, so a set that holds either is left out,
    /// as is one that holds a node of `spared`.
    pub fn islands(&self, spared: &[NodeId]) -> Vec<CircuitFault> {
        let ground = self.ground();
        let mut sets = PointSets::new(ground + 1);
        let mut joined = vec![false; ground + 1];
        for (_, _, [a, b]) in self.branches() {
            sets.join(a, b);
            joined[a] = true;
            joined[b] = true;
        }
        for tie in &self.ties {
            sets.join(tie.node.index(), ground);
        }
        for instance in self.ir.instances().filter(|instance| instance.body().external().is_some()) {
            for port in instance.bindings() {
                if let NodeRef::Node(id) = port {
                    sets.join(id.index(), ground);
                }
            }
        }
        for node in spared {
            sets.join(node.index(), ground);
        }
        for node in self.ir.nodes().filter(|node| node.nature().flow().is_none()) {
            sets.join(node.id().index(), ground);
        }
        let grounded = sets.find(ground);
        let mut islands: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for point in (0..ground).filter(|point| joined[*point]) {
            let set = sets.find(point);
            if set != grounded {
                islands.entry(set).or_default().insert(point);
            }
        }
        if islands.is_empty() {
            return Vec::new();
        }
        let mut members: BTreeMap<usize, BTreeSet<InstanceId>> = BTreeMap::new();
        for (instance, _, [a, _]) in self.branches() {
            let set = sets.find(a);
            if islands.contains_key(&set) {
                members.entry(set).or_default().insert(instance.id());
            }
        }
        islands.into_iter().map(|(set, points)| self.fault(CircuitFaultKind::NoPathToGround, &members[&set], &points)).collect()
    }

    /// The loops of potential branches that no equation resolves, `ddt` read as `reading` says: one for each connected
    /// group of loops, the currents rule first.
    pub fn loops(&self, reading: DerivativeReading) -> Vec<CircuitFault> {
        let ground = self.ground();
        let any = reading == DerivativeReading::AnySolve;
        let (mut free_currents, mut fixed_voltages) = (Vec::new(), Vec::new());
        let of_the_design = |instance| !(self.ports_open && self.is_host_source(instance));
        for (instance, facts, ends) in self.branches().filter(|(instance, facts, _)| facts.always_potential && of_the_design(*instance)) {
            let edge = LoopEdge { ends, instance: Some(instance.id()) };
            if !facts.current_read && !(any && facts.current_read_derivative) {
                free_currents.push(edge);
            }
            if !facts.reads && !(any && facts.reads_derivative) {
                fixed_voltages.push(edge);
            }
        }
        for tie in self.ties.iter().filter(|tie| tie.kind == TieKind::Source) {
            let edge = LoopEdge { ends: [tie.node.index(), ground], instance: None };
            free_currents.push(edge);
            fixed_voltages.push(edge);
        }
        let mut found: Vec<CircuitFault> = Vec::new();
        for edges in [free_currents, fixed_voltages] {
            for cycle in Self::cycles(ground + 1, &edges) {
                let mut fault = self.fault(CircuitFaultKind::PotentialLoop, &cycle.instances, &cycle.points);
                fault.tied = cycle.tied.iter().map(|&point| self.net_name(point)).collect();
                // two loops of one design that share a branch are one fault to the reader; a loop of ties alone is not the design's
                if !cycle.instances.is_empty() && !found.iter().any(|held| held.instances.iter().any(|path| fault.instances.contains(path))) {
                    found.push(fault);
                }
            }
        }
        if !any {
            let in_every_solve = self.loops(DerivativeReading::AnySolve);
            for fault in &mut found {
                fault.at_equilibrium = !in_every_solve.iter().any(|held| held.instances == fault.instances);
            }
        }
        found
    }

    /// One cycle of each connected group of `edges` that has one.
    fn cycles(points: usize, edges: &[LoopEdge]) -> Vec<Cycle> {
        let mut sets = PointSets::new(points);
        let mut forest: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        let mut closing = Vec::new();
        for (index, edge) in edges.iter().enumerate() {
            let [a, b] = edge.ends;
            if sets.join(a, b) {
                forest.entry(a).or_default().push((b, index));
                forest.entry(b).or_default().push((a, index));
            } else {
                closing.push(index);
            }
        }
        let mut told = BTreeSet::new();
        let mut cycles = Vec::new();
        for index in closing {
            let [from, to] = edges[index].ends;
            if !told.insert(sets.find(from)) {
                continue;
            }
            let mut before: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
            let mut queue = VecDeque::from([from]);
            while let Some(point) = queue.pop_front() {
                if point == to {
                    break;
                }
                for &(next, edge) in forest.get(&point).map_or(&[][..], Vec::as_slice) {
                    if next != from && !before.contains_key(&next) {
                        before.insert(next, (point, edge));
                        queue.push_back(next);
                    }
                }
            }
            let mut cycle = Cycle::default();
            cycle.take(&edges[index]);
            let mut point = to;
            while let Some(&(previous, edge)) = before.get(&point) {
                cycle.take(&edges[edge]);
                point = previous;
            }
            cycles.push(cycle);
        }
        cycles
    }

    /// The name of the point `point`.
    fn net_name(&self, point: usize) -> String {
        if point == self.ground() { "gnd".to_string() } else { self.ir.node(NodeId(point as u32)).path().to_string() }
    }

    /// The fault of `kind` over `instances` and `points`, by name.
    fn fault(&self, kind: CircuitFaultKind, instances: &BTreeSet<InstanceId>, points: &BTreeSet<usize>) -> CircuitFault {
        let ground = self.ground();
        let nets = points.iter().map(|&point| self.net_name(point)).collect();
        let mut terminals = Vec::new();
        for &id in instances {
            let instance = self.ir.instance(id);
            for (port, binding) in instance.body().nodes().iter().zip(instance.bindings()) {
                let point = match binding {
                    NodeRef::Node(node) => node.index(),
                    NodeRef::Ground => ground,
                };
                if port.role == NodeRole::Port && points.contains(&point) {
                    terminals.push(format!("{}.{}", instance.path(), port.name));
                }
            }
        }
        let instances = instances.iter().map(|&id| self.ir.instance(id).path().to_string()).collect();
        CircuitFault { kind, instances, nets, terminals, tied: Vec::new(), at_equilibrium: false }
    }
}
