//! The nets of a design as fusion reads them: a net is a design net or a carrier private to its instance, and each
//! placed instance reads, defines, commits and watches some of them, through the digital functions and the reactions
//! of its plan.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{CarrierRole, EventSource, InstanceHandle, InstanceId, Ir, IrNetId, TypeConstant};

use crate::fusion::grouping::{FusedDomain, Partition};
use crate::fusion::stability::LiteralDelay;
use crate::plan::{BodyPlan, PlanMode, PlanSource, PlanTarget};

/// A net of the design as fusion names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FusedNet {
    /// A net of the design, which carriers of several instances may be bound to.
    Design(IrNetId),
    /// A carrier bound to no design net: private to its instance.
    Private {
        /// The instance that holds the carrier.
        instance: InstanceId,
        /// The carrier's index in the instance's body.
        carrier: u32,
    },
}

impl FusedNet {
    /// The net carrier `carrier` of `instance` is bound to.
    pub fn of(instance: InstanceHandle<'_>, carrier: u32) -> FusedNet {
        match instance.net(carrier as usize) {
            Some(net) => FusedNet::Design(net.id()),
            None => FusedNet::Private { instance: instance.id(), carrier },
        }
    }

    /// The net's name: the design net's path, or the instance's path and the carrier's name.
    pub fn path(&self, ir: &Ir) -> String {
        match self {
            FusedNet::Design(net) => ir.net(*net).path().to_string(),
            FusedNet::Private { instance, carrier } => {
                let instance = ir.instance(*instance);
                let name = instance.body().carriers().get(*carrier as usize).map_or("?", |c| c.name.as_str());
                format!("{}.{name}", instance.path())
            }
        }
    }
}

/// The nets one digital function of an instance reads and writes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FunctionNets {
    /// The function's index in its body's plan.
    pub function: u32,
    /// Whether it is a definition (a drive with no `after`); otherwise an event head or another digital function.
    pub definition: bool,
    /// The nets it reads, sorted, each once.
    pub reads: Vec<FusedNet>,
    /// The nets it writes, sorted, each once.
    pub writes: Vec<FusedNet>,
}

/// What one placed instance does with the nets of the design.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstanceNets {
    /// Each digital function of its plan, in plan order.
    pub functions: Vec<FunctionNets>,
    /// The nets its definitions write.
    pub defines: Vec<FusedNet>,
    /// The nets its reactions commit.
    pub commits: Vec<FusedNet>,
    /// The nets its event heads watch (`c.changed()`, `.rise()`, `.fall()`).
    pub watches: Vec<FusedNet>,
    /// Every net a digital function or a reaction of it reads.
    pub reads: Vec<FusedNet>,
    /// The nets a digital function or a reaction of it reads the `PREVIOUS` of (`prev()`, `rise()`, `fall()`).
    pub previous: Vec<FusedNet>,
    /// The nets an analog function of it reads: the analog side reads a carrier through the solver's copy of the net, which a
    /// unit must keep as a net of the design.
    pub analog_reads: Vec<FusedNet>,
    /// The nets of the carriers it owns: its `out` ports and its own `signal`s.
    pub owned: Vec<FusedNet>,
    /// Whether it has a reaction.
    pub reacts: bool,
}

impl InstanceNets {
    /// The nets of the function `index` of the body's plan; `None` for one that is not digital.
    pub fn function(&self, index: u32) -> Option<&FunctionNets> {
        self.functions.binary_search_by_key(&index, |held| held.function).ok().and_then(|at| self.functions.get(at))
    }

    /// What `instance`, planned as `plan`, does with the nets.
    fn of(instance: InstanceHandle<'_>, plan: &BodyPlan) -> InstanceNets {
        let body = instance.body();
        let net = |carrier: u32| FusedNet::of(instance, carrier);
        let mut nets = InstanceNets { reacts: !plan.reactions().is_empty(), ..InstanceNets::default() };
        for (index, function) in plan.functions().iter().enumerate().filter(|(_, function)| function.mode.is_digital()) {
            let definition = matches!(function.mode, crate::plan::PlanMode::Drive(k) if body.drives().get(k as usize).is_some_and(|drive| drive.after.is_none()));
            let reads = Self::sorted(function.reads.iter().filter_map(|read| Self::read_carrier(*read)).map(net));
            let writes = Self::sorted(function.writes.iter().filter_map(|write| Self::written_carrier(body, *write)).map(net));
            if definition {
                nets.defines.extend(writes.iter().copied());
            }
            nets.reads.extend(reads.iter().copied());
            nets.previous.extend(Self::previous_reads(&function.reads).map(net));
            nets.functions.push(FunctionNets { function: index as u32, definition, reads, writes });
        }
        for function in plan.functions().iter().filter(|function| !function.mode.is_digital()) {
            nets.analog_reads.extend(function.reads.iter().filter_map(|read| Self::read_carrier(*read)).map(net));
        }
        nets.analog_reads = Self::sorted(nets.analog_reads);
        for reaction in plan.reactions() {
            nets.reads.extend(reaction.reads.iter().filter_map(|read| Self::read_carrier(*read)).map(net));
            nets.previous.extend(Self::previous_reads(&reaction.reads).map(net));
            nets.commits.extend(reaction.statements.iter().filter_map(|statement| Self::written_carrier(body, statement.target)).map(net));
        }
        nets.watches = Self::sorted(body.events().iter().filter_map(|event| match event.source {
            EventSource::Changed(carrier) => Some(net(carrier)),
            _ => None,
        }));
        nets.owned = Self::sorted(body.carriers().iter().enumerate().filter(|(_, carrier)| matches!(carrier.role, CarrierRole::Out | CarrierRole::Signal)).map(|(carrier, _)| net(carrier as u32)));
        nets.defines = Self::sorted(nets.defines);
        nets.commits = Self::sorted(nets.commits);
        nets.reads = Self::sorted(nets.reads);
        nets.previous = Self::sorted(nets.previous);
        nets
    }

    /// The carriers of `reads` read through their `PREVIOUS`.
    fn previous_reads(reads: &[PlanSource]) -> impl Iterator<Item = u32> + '_ {
        reads.iter().filter_map(|read| if let PlanSource::CarrierPrevious(c) = read { Some(*c) } else { None })
    }

    /// The carrier a read names, if it names one.
    fn read_carrier(read: PlanSource) -> Option<u32> {
        match read {
            PlanSource::Carrier(c) | PlanSource::CarrierPrevious(c) | PlanSource::CarrierChanged(c) | PlanSource::Others(c) | PlanSource::Whole(c) | PlanSource::Element(c, _, _) => Some(c),
            _ => None,
        }
    }

    /// The carrier a write or a commit names, if it names one (a drive of one element names its array carrier).
    fn written_carrier(body: piperine_ir::Body<'_>, write: PlanTarget) -> Option<u32> {
        match write {
            PlanTarget::Carrier(c) | PlanTarget::ResolvedDrive(c) => Some(c),
            PlanTarget::ElementDrive(k) => body.drives().get(k as usize).map(|drive| drive.carrier),
            _ => None,
        }
    }

    /// The nets of `nets`, sorted, each once.
    fn sorted(nets: impl IntoIterator<Item = FusedNet>) -> Vec<FusedNet> {
        let mut nets: Vec<FusedNet> = nets.into_iter().collect();
        nets.sort();
        nets.dedup();
        nets
    }
}

/// What every placed instance of a design does with its nets, by instance index; an instance with no plan does nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetUsage {
    instances: Vec<InstanceNets>,
}

impl NetUsage {
    /// The usage of every instance of `ir`, its body planned by `plans`.
    pub fn of(ir: &Ir, plans: &[Option<BodyPlan>]) -> NetUsage {
        let instances = ir
            .instances()
            .map(|instance| plans.get(instance.body().id().index()).and_then(Option::as_ref).map_or_else(InstanceNets::default, |plan| InstanceNets::of(instance, plan)))
            .collect();
        NetUsage { instances }
    }

    /// What `instance` does with the nets.
    pub fn instance(&self, instance: InstanceId) -> &InstanceNets {
        &self.instances[instance.index()]
    }

    /// The number of instances.
    pub fn len(&self) -> usize {
        self.instances.len()
    }

    /// Whether the design has no instance.
    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }
}

/// What the steps of the plan ask about a net over the whole design, found once: a step that asked every instance
/// again for each domain would grow with their product.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesignNets {
    /// The initial value each design net starts with: that of the first carrier bound to it, in instance and carrier
    /// order, that holds one (the bind's rule: the first pin with `HAS_INIT` seeds the net).
    seeds: BTreeMap<FusedNet, TypeConstant>,
    /// The instances that read, watch in an analog function, define or commit each net, in instance order.
    users: BTreeMap<FusedNet, Vec<InstanceId>>,
    /// The ports of the design (an `in` or `out` carrier of the top), which the host reaches.
    ports: BTreeSet<FusedNet>,
    /// The nets some writer of which may land after an instant's first microstep.
    unstable: BTreeSet<FusedNet>,
    /// The shortest literal delay, in seconds, of a commit to each net committed with one.
    delays: BTreeMap<FusedNet, LiteralDelay>,
    /// Per instance, the first instance, in order, of those a chain of shared nets joins it to.
    components: Vec<usize>,
}

impl DesignNets {
    /// The tables of `ir`, its bodies planned by `plans`, whose nets are used as `usage` says.
    pub fn of(ir: &Ir, plans: &[Option<BodyPlan>], usage: &NetUsage) -> DesignNets {
        let mut nets = DesignNets { seeds: BTreeMap::new(), users: BTreeMap::new(), ports: BTreeSet::new(), unstable: BTreeSet::new(), delays: BTreeMap::new(), components: Vec::new() };
        let mut partition = Partition::new(usage.len());
        let mut first_user: BTreeMap<FusedNet, usize> = BTreeMap::new();
        for instance in ir.instances() {
            let Some(plan) = plans.get(instance.body().id().index()).and_then(Option::as_ref) else { continue };
            let held = usage.instance(instance.id());
            for net in held.reads.iter().chain(&held.analog_reads).chain(&held.defines).chain(&held.commits) {
                let users = nets.users.entry(*net).or_default();
                if users.last() != Some(&instance.id()) {
                    users.push(instance.id());
                }
            }
            let written = held.functions.iter().flat_map(|function| function.writes.iter());
            for net in held.reads.iter().chain(&held.analog_reads).chain(&held.commits).chain(&held.watches).chain(written) {
                partition.union(*first_user.entry(*net).or_insert(instance.id().index()), instance.id().index());
            }
            nets.seed(instance);
            nets.note_writes(instance, plan, held);
        }
        let top = ir.top();
        let ports = top.body().carriers().iter().enumerate().filter(|(_, c)| matches!(c.role, CarrierRole::In | CarrierRole::Out));
        nets.ports = ports.map(|(c, _)| FusedNet::of(top, c as u32)).collect();
        nets.components = (0..usage.len()).map(|i| partition.find(i)).collect();
        nets
    }

    /// Seeds each design net a carrier of `instance` starts, unless an earlier one did.
    fn seed(&mut self, instance: InstanceHandle<'_>) {
        for (c, carrier) in instance.body().carriers().iter().enumerate() {
            if let (net @ FusedNet::Design(_), Some(value)) = (FusedNet::of(instance, c as u32), carrier.initial_value) {
                self.seeds.entry(net).or_insert(value);
            }
        }
    }

    /// Notes when the writes of `instance` land: a definition or another function at any microstep (a `cross` watch
    /// writes its own event, at a first one), a commit at a first one when every statement of it has a literal delay.
    fn note_writes(&mut self, instance: InstanceHandle<'_>, plan: &BodyPlan, held: &InstanceNets) {
        for function in held.functions.iter().filter(|f| !matches!(plan.functions()[f.function as usize].mode, PlanMode::Cross(_))) {
            self.unstable.extend(function.writes.iter().copied());
        }
        // per net it commits by a statement: whether every such statement has a literal delay
        let mut later: BTreeMap<FusedNet, bool> = BTreeMap::new();
        for statement in plan.reactions().iter().flat_map(|reaction| reaction.statements.iter()) {
            let PlanTarget::Carrier(carrier) = statement.target else { continue };
            let net = FusedNet::of(instance, carrier);
            *later.entry(net).or_insert(true) &= statement.min_after.is_some();
            if let Some(after) = statement.min_after {
                let least = self.delays.entry(net).or_insert(LiteralDelay(after));
                if after.total_cmp(&least.0).is_lt() {
                    *least = LiteralDelay(after);
                }
            }
        }
        self.unstable.extend(held.commits.iter().filter(|net| later.get(net) != Some(&true)).copied());
    }

    /// The initial value of each design net that has one.
    pub(crate) fn seeds(&self) -> &BTreeMap<FusedNet, TypeConstant> {
        &self.seeds
    }

    /// Whether something outside `domain` reads or writes `net`, or the host reaches it as a port of the design.
    pub(crate) fn is_used_outside(&self, domain: &FusedDomain, net: &FusedNet) -> bool {
        self.ports.contains(net) || self.users.get(net).is_some_and(|users| users.iter().any(|user| !domain.holds(*user)))
    }

    /// Whether every writer of `net` lands at an instant's first microstep. A boundary input of a domain has no writer
    /// among its members, so this says it of the writers outside.
    pub(crate) fn is_stable(&self, net: &FusedNet) -> bool {
        !self.unstable.contains(net)
    }

    /// The shortest literal delay of a commit to `net`.
    pub(crate) fn least_delay(&self, net: &FusedNet) -> Option<LiteralDelay> {
        self.delays.get(net).copied()
    }

    /// The set of instances a chain of shared nets joins `instance` to, named by its first one.
    pub(crate) fn component(&self, instance: InstanceId) -> usize {
        self.components[instance.index()]
    }
}

/// What every step of the fusion plan reads: the design, the plan of each body (by body index; `None` for a body with
/// nothing to run), what each instance does with the nets and what the design does with each net.
#[derive(Clone, Copy, Debug)]
pub struct FusionInputs<'a> {
    /// The design.
    pub ir: &'a Ir,
    /// The plan of each body.
    pub plans: &'a [Option<BodyPlan>],
    /// What each instance does with the nets.
    pub usage: &'a NetUsage,
    /// What the design does with each net.
    pub nets: &'a DesignNets,
}

impl<'a> FusionInputs<'a> {
    /// The plan of the body of `instance`; `None` for a body with nothing to run.
    pub fn plan_of(&self, instance: InstanceId) -> Option<&'a BodyPlan> {
        self.plans.get(self.ir.instance(instance).body().id().index()).and_then(Option::as_ref)
    }
}
