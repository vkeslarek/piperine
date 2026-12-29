//! `DomainGrouping` (design.md §8.1 step 2): the candidates grouped into fused domains. Instances with reactions are
//! keyed by the nets their event heads watch; a watched net a candidate writes joins its writer; a combinational
//! instance joins the one domain it touches. Then the rules of the quotient graph: an instance that shares a commit
//! with a writer outside its domain, or whose fusion would close a loop through a definition left unfused, leaves its
//! domain, and the grouping is taken again until it holds. Each round leaves at least one instance out, so it ends.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{InstanceId, Ir};

use crate::fusion::exclusion::{FusionCandidates, FusionExclusion};
use crate::fusion::nets::{FusedNet, NetUsage};
use crate::fusion::order::DefinitionGraph;

/// One fused domain: its members in instance order and the nets outside it whose changes trigger it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedDomain {
    /// The members, in instance order.
    pub members: Vec<InstanceId>,
    /// The nets a member's event head watches that no member writes, sorted.
    pub triggers: Vec<FusedNet>,
}

impl FusedDomain {
    /// Every definition of the members, as `(member, function)`, in member and function order.
    pub fn definitions(&self, usage: &NetUsage) -> Vec<(InstanceId, u32)> {
        self.members.iter().flat_map(|m| usage.instance(*m).functions.iter().filter(|f| f.definition).map(move |f| (*m, f.function))).collect()
    }

    /// Whether `instance` is a member.
    pub fn holds(&self, instance: InstanceId) -> bool {
        self.members.binary_search(&instance).is_ok()
    }
}

/// A partition of `0..n` by union, each class named by its root; a class is marked when one of its elements is.
#[derive(Clone, Debug)]
pub(crate) struct Partition {
    parent: Vec<usize>,
    marked: Vec<bool>,
}

impl Partition {
    /// Every element alone.
    pub(crate) fn new(n: usize) -> Partition {
        Partition { parent: (0..n).collect(), marked: vec![false; n] }
    }

    /// Marks the class of `x`.
    fn mark(&mut self, x: usize) {
        let root = self.find(x);
        self.marked[root] = true;
    }

    /// Whether the class of `x` is marked.
    fn is_marked(&mut self, x: usize) -> bool {
        let root = self.find(x);
        self.marked[root]
    }

    /// The root of `x`'s class.
    pub(crate) fn find(&mut self, x: usize) -> usize {
        let mut root = x;
        while self.parent[root] != root {
            root = self.parent[root];
        }
        let mut at = x;
        while self.parent[at] != root {
            let next = self.parent[at];
            self.parent[at] = root;
            at = next;
        }
        root
    }

    /// Joins the classes of `a` and `b`; the smaller root names the class.
    pub(crate) fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            let (low, high) = (a.min(b), a.max(b));
            self.parent[high] = low;
            self.marked[low] |= self.marked[high];
        }
    }
}

/// The readers and writers among some instances, by net.
#[derive(Clone, Debug, Default)]
struct NetIndex {
    writers: BTreeMap<FusedNet, Vec<usize>>,
    readers: BTreeMap<FusedNet, Vec<usize>>,
}

impl NetIndex {
    /// The writers and readers among `instances`.
    fn of(usage: &NetUsage, instances: impl Iterator<Item = usize>) -> NetIndex {
        let mut index = NetIndex::default();
        for i in instances {
            let nets = usage.instance(InstanceId(i as u32));
            for net in nets.defines.iter().chain(&nets.commits) {
                index.writers.entry(*net).or_default().push(i);
            }
            for net in &nets.reads {
                index.readers.entry(*net).or_default().push(i);
            }
        }
        index
    }

    /// The writers of `net`.
    fn writers(&self, net: &FusedNet) -> &[usize] {
        self.writers.get(net).map_or(&[], Vec::as_slice)
    }

    /// The readers of `net`.
    fn readers(&self, net: &FusedNet) -> &[usize] {
        self.readers.get(net).map_or(&[], Vec::as_slice)
    }
}

/// The grouping of one design's candidates into domains.
pub struct DomainGrouping<'a> {
    ir: &'a Ir,
    usage: &'a NetUsage,
    /// The writers and the readers of every net, over every instance of the design.
    all: NetIndex,
}

/// One rule of step 2 over the domains of a grouping: the members that break it, each with its reason.
type GroupingRule<'a> = fn(&DomainGrouping<'a>, &[FusedDomain]) -> Vec<(InstanceId, FusionExclusion)>;

impl<'a> DomainGrouping<'a> {
    /// The domains of `ir`, whose nets are used as `usage` says; a candidate that breaks a rule of step 2 is left out of
    /// `candidates` with its reason.
    pub fn of(ir: &'a Ir, usage: &'a NetUsage, candidates: &mut FusionCandidates) -> Vec<FusedDomain> {
        let grouping = DomainGrouping { ir, usage, all: NetIndex::of(usage, 0..usage.len()) };
        let rules: [GroupingRule<'a>; 5] = [Self::unwritten_carriers, Self::shared_writers, Self::false_loops, Self::definition_cycles, Self::previous_of_definitions];
        loop {
            let (domains, mut offenders) = grouping.group(candidates);
            for rule in rules {
                if offenders.is_empty() {
                    offenders = rule(&grouping, &domains);
                }
            }
            if offenders.is_empty() {
                return domains;
            }
            for (instance, exclusion) in offenders {
                candidates.leave(instance, exclusion);
            }
        }
    }

    /// The domains of the candidates, and the combinational instances that touch two of them.
    fn group(&self, candidates: &FusionCandidates) -> (Vec<FusedDomain>, Vec<(InstanceId, FusionExclusion)>) {
        let members: Vec<usize> = candidates.candidates().into_iter().map(InstanceId::index).collect();
        let index = NetIndex::of(self.usage, members.iter().copied());
        let mut partition = Partition::new(self.usage.len());
        self.key_reactions(&members, &index, &mut partition);
        let offenders = self.join_combinational(&members, &index, &mut partition);
        let offending: BTreeSet<usize> = offenders.iter().map(|(offender, _)| offender.index()).collect();
        let mut classes: BTreeMap<usize, Vec<InstanceId>> = BTreeMap::new();
        for m in members.iter().filter(|m| !offending.contains(*m)) {
            classes.entry(partition.find(*m)).or_default().push(InstanceId(*m as u32));
        }
        let domains = classes.into_values().map(|members| self.domain(members)).collect();
        (domains, offenders)
    }

    /// Step 2.1: an instance with reactions joins the candidate that writes a net it watches; two that watch one net no
    /// candidate writes join on it.
    fn key_reactions(&self, members: &[usize], index: &NetIndex, partition: &mut Partition) {
        let mut keys: BTreeMap<FusedNet, usize> = BTreeMap::new();
        for r in members.iter().copied().filter(|r| self.usage.instance(InstanceId(*r as u32)).reacts) {
            for watched in &self.usage.instance(InstanceId(r as u32)).watches {
                match index.writers(watched) {
                    [] => {
                        let first = *keys.entry(*watched).or_insert(r);
                        partition.union(first, r);
                    }
                    writers => writers.iter().for_each(|w| partition.union(r, *w)),
                }
            }
        }
    }

    /// Step 2.2: each connected set of combinational instances joins the one domain it touches, forms a domain of its
    /// own when it touches none, and leaves with `JoinsTwoDomains` when it touches two.
    fn join_combinational(&self, members: &[usize], index: &NetIndex, partition: &mut Partition) -> Vec<(InstanceId, FusionExclusion)> {
        let reacts = |i: usize| self.usage.instance(InstanceId(i as u32)).reacts;
        let combinational: Vec<usize> = members.iter().copied().filter(|m| !reacts(*m)).collect();
        let mut chains = Partition::new(self.usage.len());
        for c in &combinational {
            for net in &self.usage.instance(InstanceId(*c as u32)).defines {
                index.readers(net).iter().filter(|r| !reacts(**r)).for_each(|r| chains.union(*c, *r));
            }
        }
        let mut sets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        combinational.iter().for_each(|c| sets.entry(chains.find(*c)).or_default().push(*c));
        members.iter().copied().filter(|m| reacts(*m)).for_each(|m| partition.mark(m));
        let mut offenders = Vec::new();
        for set in sets.into_values() {
            let touched = self.touched(&set, index, partition);
            match touched.len() {
                0 | 1 => touched.iter().chain(set.iter()).for_each(|m| partition.union(set[0], *m)),
                _ => offenders.extend(set.iter().map(|m| (InstanceId(*m as u32), FusionExclusion::JoinsTwoDomains))),
            }
        }
        offenders
    }

    /// The roots of the domains with reactions that a set of combinational instances touches: one it is joined to
    /// already, one whose member reads a net the set defines, one whose member writes a net the set reads.
    fn touched(&self, set: &[usize], index: &NetIndex, partition: &mut Partition) -> BTreeSet<usize> {
        let reacts = |i: usize| self.usage.instance(InstanceId(i as u32)).reacts;
        let mut touched = BTreeSet::new();
        for m in set {
            let nets = self.usage.instance(InstanceId(*m as u32));
            let neighbours: Vec<usize> = nets.defines.iter().flat_map(|net| index.readers(net)).chain(nets.reads.iter().flat_map(|net| index.writers(net))).copied().filter(|n| reacts(*n)).collect();
            touched.extend(neighbours.into_iter().map(|n| partition.find(n)));
            if partition.is_marked(*m) {
                touched.insert(partition.find(*m));
            }
        }
        touched
    }

    /// The domain of `members`: its triggers are the watched nets no member writes.
    fn domain(&self, members: Vec<InstanceId>) -> FusedDomain {
        let written: BTreeSet<FusedNet> = members.iter().flat_map(|m| self.written_by(*m)).collect();
        let triggers: BTreeSet<FusedNet> = members.iter().flat_map(|m| self.usage.instance(*m).watches.iter().copied()).filter(|net| !written.contains(net)).collect();
        FusedDomain { members, triggers: triggers.into_iter().collect() }
    }

    /// The nets `instance` writes, by a definition or a commit.
    fn written_by(&self, instance: InstanceId) -> Vec<FusedNet> {
        let nets = self.usage.instance(instance);
        nets.defines.iter().chain(&nets.commits).copied().collect()
    }

    /// A member that owns a carrier no instance of the design writes: the unit has a slot for the nets its members
    /// write, so that net would be missing from the circuit, its initial value with it. The member leaves.
    fn unwritten_carriers(&self, domains: &[FusedDomain]) -> Vec<(InstanceId, FusionExclusion)> {
        let mut offenders = Vec::new();
        for member in domains.iter().flat_map(|domain| domain.members.iter()) {
            if let Some(net) = self.usage.instance(*member).owned.iter().find(|net| self.all.writers(net).is_empty()) {
                offenders.push((*member, FusionExclusion::UnwrittenCarrier(net.path(self.ir))));
            }
        }
        offenders
    }

    /// Step 2.3, `SharedWriter`: a member that commits a net an instance outside its domain writes.
    fn shared_writers(&self, domains: &[FusedDomain]) -> Vec<(InstanceId, FusionExclusion)> {
        let mut offenders = Vec::new();
        for domain in domains {
            for m in &domain.members {
                let shared = self.usage.instance(*m).commits.iter().find(|net| self.all.writers(net).iter().any(|w| !domain.holds(InstanceId(*w as u32))));
                if let Some(net) = shared {
                    offenders.push((*m, FusionExclusion::SharedWriter(net.path(self.ir))));
                }
            }
        }
        offenders
    }

    /// Step 2.3, `FalseLoop`: in the graph whose nodes are the domains (one function each) and the digital functions
    /// left unfused, a cycle through a domain re-enters it by a net another node of the cycle writes; the members whose
    /// functions read that net leave.
    fn false_loops(&self, domains: &[FusedDomain]) -> Vec<(InstanceId, FusionExclusion)> {
        let graph = QuotientGraph::of(self.usage, domains);
        let mut offenders = Vec::new();
        for component in graph.cycles() {
            // per net the component writes: one of its writers, and whether it has another
            let mut writers: BTreeMap<FusedNet, (usize, bool)> = BTreeMap::new();
            for node in &component {
                for net in &graph.writes[*node] {
                    let held = writers.entry(*net).or_insert((*node, false));
                    held.1 |= held.0 != *node;
                }
            }
            for node in component.iter().filter(|node| **node < domains.len()) {
                let entering: BTreeSet<FusedNet> = graph.reads[*node].iter().filter(|net| writers.get(net).is_some_and(|(writer, more)| *more || writer != node)).copied().collect();
                for m in &domains[*node].members {
                    let reads_entering = self.usage.instance(*m).functions.iter().flat_map(|f| f.reads.iter()).find(|net| entering.contains(net));
                    if let Some(net) = reads_entering {
                        offenders.push((*m, FusionExclusion::FalseLoop(net.path(self.ir))));
                    }
                }
            }
        }
        offenders
    }
}

impl DomainGrouping<'_> {
    /// A member that reads the `PREVIOUS` of a net a definition of its own domain writes: the unit's function
    /// `evaluate` writes that net and may not read it (a function that reads what it writes is a loop, ABI §9.1), so it
    /// cannot keep the net's value before its latest change; the engine keeps it for each net. The member leaves,
    /// named by the form (design.md §8.8).
    fn previous_of_definitions(&self, domains: &[FusedDomain]) -> Vec<(InstanceId, FusionExclusion)> {
        let mut offenders = Vec::new();
        for domain in domains {
            let defined: BTreeSet<FusedNet> = domain.members.iter().flat_map(|m| self.usage.instance(*m).defines.iter().copied()).collect();
            for member in &domain.members {
                if let Some(net) = self.usage.instance(*member).previous.iter().find(|net| defined.contains(net)) {
                    offenders.push((*member, FusionExclusion::UnprintedForm(format!("the previous value of `{}`, which a definition of its domain writes", net.path(self.ir)))));
                }
            }
        }
        offenders
    }

    /// A cycle among the definitions of one domain: the engine refuses it at bind (ABI §9.1; a `RELAX` net is a
    /// resolved one, left out at step 1), and a unit would hide it, so each member of the cycle leaves for the engine to
    /// refuse, named by a net of the cycle it reads.
    fn definition_cycles(&self, domains: &[FusedDomain]) -> Vec<(InstanceId, FusionExclusion)> {
        let mut offenders = Vec::new();
        let mut offending = BTreeSet::new();
        for domain in domains {
            let graph = DefinitionGraph::of(self.usage, domain);
            for component in StrongComponents::cycles(&graph.successors) {
                let nodes = component.iter().map(|node| graph.nodes[*node]);
                let written: BTreeSet<FusedNet> = nodes.filter_map(|(member, function)| self.usage.instance(member).function(function)).flat_map(|f| f.writes.iter().copied()).collect();
                for node in &component {
                    let (member, _) = graph.nodes[*node];
                    let net = graph.reads[*node].iter().find(|net| written.contains(net)).map_or_else(String::new, |net| net.path(self.ir));
                    if offending.insert(member) {
                        offenders.push((member, FusionExclusion::FalseLoop(net)));
                    }
                }
            }
        }
        offenders
    }
}

/// The graph of evaluation once the domains are fused: node `d < domains` is domain `d`'s one function, every other
/// node one digital function of an instance no domain holds; an edge goes from a writer of a net to its readers.
struct QuotientGraph {
    reads: Vec<BTreeSet<FusedNet>>,
    writes: Vec<BTreeSet<FusedNet>>,
    successors: Vec<Vec<usize>>,
}

impl QuotientGraph {
    /// The graph of `domains` and the unfused functions of `usage`.
    fn of(usage: &NetUsage, domains: &[FusedDomain]) -> QuotientGraph {
        let mut reads: Vec<BTreeSet<FusedNet>> = Vec::new();
        let mut writes: Vec<BTreeSet<FusedNet>> = Vec::new();
        for domain in domains {
            let functions: Vec<_> = domain.members.iter().flat_map(|m| usage.instance(*m).functions.iter()).collect();
            reads.push(functions.iter().flat_map(|f| f.reads.iter().copied()).collect());
            writes.push(functions.iter().flat_map(|f| f.writes.iter().copied()).collect());
        }
        let mut fused = vec![false; usage.len()];
        domains.iter().flat_map(|d| d.members.iter()).for_each(|m| fused[m.index()] = true);
        for i in (0..usage.len()).filter(|i| !fused[*i]).map(|i| InstanceId(i as u32)) {
            for function in &usage.instance(i).functions {
                reads.push(function.reads.iter().copied().collect());
                writes.push(function.writes.iter().copied().collect());
            }
        }
        let mut readers: BTreeMap<FusedNet, Vec<usize>> = BTreeMap::new();
        for (node, nets) in reads.iter().enumerate() {
            nets.iter().for_each(|net| readers.entry(*net).or_default().push(node));
        }
        let successors = writes
            .iter()
            .enumerate()
            .map(|(node, nets)| {
                let mut to: Vec<usize> = nets.iter().flat_map(|net| readers.get(net).into_iter().flatten().copied()).filter(|r| *r != node).collect();
                to.sort_unstable();
                to.dedup();
                to
            })
            .collect();
        QuotientGraph { reads, writes, successors }
    }

    /// The strongly connected components of more than one node.
    fn cycles(&self) -> Vec<Vec<usize>> {
        StrongComponents::cycles(&self.successors)
    }
}

/// The strongly connected components of a graph given by its successors.
pub(crate) struct StrongComponents;

impl StrongComponents {
    /// The strongly connected components of the graph `successors` that hold a cycle: more than one node, or one node
    /// with an edge to itself (Tarjan's, iterative).
    pub(crate) fn cycles(successors: &[Vec<usize>]) -> Vec<Vec<usize>> {
        let n = successors.len();
        let (mut order, mut low, mut on_stack) = (vec![usize::MAX; n], vec![0usize; n], vec![false; n]);
        let (mut stack, mut components, mut counter) = (Vec::new(), Vec::new(), 0usize);
        for start in 0..n {
            if order[start] != usize::MAX {
                continue;
            }
            let mut work: Vec<(usize, usize)> = vec![(start, 0)];
            while let Some((node, edge)) = work.pop() {
                if edge == 0 {
                    order[node] = counter;
                    low[node] = counter;
                    counter += 1;
                    stack.push(node);
                    on_stack[node] = true;
                }
                if let Some(next) = successors[node].get(edge).copied() {
                    work.push((node, edge + 1));
                    if order[next] == usize::MAX {
                        work.push((next, 0));
                    } else if on_stack[next] {
                        low[node] = low[node].min(order[next]);
                    }
                    continue;
                }
                if low[node] == order[node] {
                    let mut component = Vec::new();
                    while let Some(top) = stack.pop() {
                        on_stack[top] = false;
                        component.push(top);
                        if top == node {
                            break;
                        }
                    }
                    if component.len() > 1 || successors[node].contains(&node) {
                        components.push(component);
                    }
                }
                if let Some((parent, _)) = work.last() {
                    low[*parent] = low[*parent].min(low[node]);
                }
            }
        }
        components
    }
}
