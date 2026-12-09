//! `FusedOrder`, `FusedSchedule` and `FusedSites` (design.md §8.3, §8.5): the definitions of a domain in the static
//! topological order of `Dag::build` (every definition after the writers of what it reads, ties by the smallest
//! `(instance, function)`), the schedule as runs of one kernel over consecutive members, and the site of each `emit`
//! among the statements of the unit's reaction.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use piperine_ir::{BodyId, InstanceId};

use crate::fusion::grouping::FusedDomain;
use crate::fusion::nets::{FusedNet, FusionInputs, NetUsage};
use crate::fusion::state::{FusedBoundary, SlotWriter};
use crate::plan::{BodyPlan, PlanMode, PlanTarget};

/// The definitions of a domain as a graph: node `i` is the `i`-th `(member, function)` in member and function order,
/// with an edge from a definition to each definition that reads a net it writes.
pub(crate) struct DefinitionGraph {
    /// The definitions, in member and function order.
    pub(crate) nodes: Vec<(InstanceId, u32)>,
    /// Per node, the nodes that read what it writes, in increasing order.
    pub(crate) successors: Vec<Vec<usize>>,
    /// Per node, the nets it reads.
    pub(crate) reads: Vec<Vec<FusedNet>>,
}

impl DefinitionGraph {
    /// The graph of the definitions of `domain`.
    pub(crate) fn of(usage: &NetUsage, domain: &FusedDomain) -> DefinitionGraph {
        let functions: Vec<(InstanceId, &crate::fusion::nets::FunctionNets)> = domain.members.iter().flat_map(|m| usage.instance(*m).functions.iter().filter(|f| f.definition).map(move |f| (*m, f))).collect();
        let mut readers: BTreeMap<FusedNet, Vec<usize>> = BTreeMap::new();
        for (node, (_, function)) in functions.iter().enumerate() {
            function.reads.iter().for_each(|net| readers.entry(*net).or_default().push(node));
        }
        let successors = functions
            .iter()
            .map(|(_, function)| {
                let mut to: Vec<usize> = function.writes.iter().flat_map(|net| readers.get(net).into_iter().flatten().copied()).collect();
                to.sort_unstable();
                to.dedup();
                to
            })
            .collect();
        let reads = functions.iter().map(|(_, function)| function.reads.clone()).collect();
        DefinitionGraph { nodes: functions.iter().map(|(m, f)| (*m, f.function)).collect(), successors, reads }
    }
}

/// The static order of a domain's definitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedOrder {
    /// Each definition as `(member, function)`, in the order `evaluate` runs them.
    pub definitions: Vec<(InstanceId, u32)>,
}

impl FusedOrder {
    /// The order of `domain`'s definitions: Kahn's walk, the ready definition with the smallest `(instance, function)`
    /// first, the rule `Dag::build` orders the engine's functions by. The grouping left out every member of a cycle,
    /// so each definition is placed.
    pub fn of(usage: &NetUsage, domain: &FusedDomain) -> FusedOrder {
        let graph = DefinitionGraph::of(usage, domain);
        let mut indegree = vec![0usize; graph.nodes.len()];
        graph.successors.iter().flatten().for_each(|to| indegree[*to] += 1);
        let mut ready: BinaryHeap<Reverse<usize>> = (0..graph.nodes.len()).filter(|n| indegree[*n] == 0).map(Reverse).collect();
        let mut definitions = Vec::with_capacity(graph.nodes.len());
        while let Some(Reverse(node)) = ready.pop() {
            definitions.push(graph.nodes[node]);
            for to in &graph.successors[node] {
                indegree[*to] -= 1;
                if indegree[*to] == 0 {
                    ready.push(Reverse(*to));
                }
            }
        }
        FusedOrder { definitions }
    }
}

/// One run of a schedule: one kernel (a function or a reaction of one body) applied to consecutive members.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleRun {
    /// The body whose kernel runs.
    pub body: BodyId,
    /// The kernel: the function's or the reaction's index in the body's plan.
    pub kernel: u32,
    /// The members it runs over, in order: one row of slot offsets each.
    pub rows: Vec<InstanceId>,
}

/// The schedule of a domain: the definitions in static order, then the event heads, then the reactions, each as runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedSchedule {
    /// The definition runs, in `FusedOrder`.
    pub definitions: Vec<ScheduleRun>,
    /// The event-head runs, in member and function order.
    pub events: Vec<ScheduleRun>,
    /// The reaction runs, in `(instance, reaction)` order.
    pub reactions: Vec<ScheduleRun>,
}

impl FusedSchedule {
    /// The schedule of `domain`, its definitions in `order`.
    pub fn of(inputs: &FusionInputs<'_>, domain: &FusedDomain, order: &FusedOrder) -> FusedSchedule {
        let body_of = |m: InstanceId| inputs.ir.instance(m).body().id();
        let plan_of = |m: InstanceId| inputs.plans.get(body_of(m).index()).and_then(Option::as_ref);
        let events = domain.members.iter().flat_map(|m| plan_of(*m).map(Self::event_heads).unwrap_or_default().into_iter().map(move |f| (*m, f)));
        let reactions = domain.members.iter().flat_map(|m| (0..plan_of(*m).map_or(0, |p| p.reactions().len() as u32)).map(move |k| (*m, k)));
        FusedSchedule {
            definitions: Self::runs(order.definitions.iter().copied(), body_of),
            events: Self::runs(events, body_of),
            reactions: Self::runs(reactions, body_of),
        }
    }

    /// The event heads of a plan: the indices of its `event:*` functions.
    fn event_heads(plan: &BodyPlan) -> Vec<u32> {
        plan.functions().iter().enumerate().filter(|(_, f)| matches!(f.mode, PlanMode::Event(_))).map(|(i, _)| i as u32).collect()
    }

    /// `(member, kernel)` pairs grouped into runs: consecutive pairs of one body and one kernel are one run.
    fn runs(pairs: impl Iterator<Item = (InstanceId, u32)>, body_of: impl Fn(InstanceId) -> BodyId) -> Vec<ScheduleRun> {
        let mut runs: Vec<ScheduleRun> = Vec::new();
        for (member, kernel) in pairs {
            let body = body_of(member);
            match runs.last_mut() {
                Some(run) if run.body == body && run.kernel == kernel => run.rows.push(member),
                _ => runs.push(ScheduleRun { body, kernel, rows: vec![member] }),
            }
        }
        runs
    }
}

/// Where an `emit` of a member is among the statements of the unit's reaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedSite {
    /// The statement of the unit's reaction that commits the record.
    pub statement: u32,
    /// The member that emits.
    pub member: InstanceId,
    /// The member's path.
    pub path: String,
    /// The member's reaction that holds the `emit`.
    pub reaction: u32,
    /// The statement of that reaction.
    pub member_statement: u32,
    /// The member's record pin, `{path}.{stream}`: the net the record is observed on.
    pub record_pin: String,
}

/// The sites of a domain's records, in statement order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedSites {
    /// One per member `emit`, in `(instance, reaction, statement)` order.
    pub sites: Vec<FusedSite>,
}

impl FusedSites {
    /// The statement of the unit's reaction that commits `registers` (and opens each pass's group).
    pub const REGISTERS: u32 = 0;
    /// The statement that commits the ordinal of the member that faulted.
    pub const FAULT: u32 = 1;

    /// The sites of `domain`: statements 0 and 1 are `registers` and `fault`, then one per boundary output a member
    /// commits, in output order, then one per member `emit`.
    pub fn of(inputs: &FusionInputs<'_>, domain: &FusedDomain, boundary: &FusedBoundary) -> FusedSites {
        let committed = boundary.outputs.iter().filter(|o| o.writer == SlotWriter::Register).count() as u32;
        let mut next = Self::FAULT + 1 + committed;
        let mut sites = Vec::new();
        for member in &domain.members {
            let instance = inputs.ir.instance(*member);
            let Some(plan) = inputs.plans.get(instance.body().id().index()).and_then(Option::as_ref) else { continue };
            for (reaction, held) in plan.reactions().iter().enumerate() {
                for (member_statement, statement) in held.statements.iter().enumerate() {
                    let PlanTarget::Record(stream) = statement.target else { continue };
                    let name = instance.body().streams().get(stream as usize).map_or("?", |s| s.name.as_str());
                    sites.push(FusedSite { statement: next, member: *member, path: instance.path().to_string(), reaction: reaction as u32, member_statement: member_statement as u32, record_pin: format!("{}.{name}", instance.path()) });
                    next += 1;
                }
            }
        }
        FusedSites { sites }
    }
}
