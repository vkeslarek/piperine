//! The nets of a design as fusion reads them: a net is a design net or a carrier private to its instance, and each
//! placed instance reads, defines, commits and watches some of them, through the digital functions and the reactions
//! of its plan.

use piperine_ir::{CarrierRole, EventSource, InstanceHandle, InstanceId, Ir, IrNetId};

use crate::fusion::exclusion::FusionExclusion;
use crate::plan::{BodyPlan, PlanSource, PlanTarget};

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
    /// What `instance`, planned as `plan`, does with the nets.
    fn of(instance: InstanceHandle<'_>, plan: &BodyPlan) -> InstanceNets {
        let body = instance.body();
        let net = |carrier: u32| FusedNet::of(instance, carrier);
        let mut nets = InstanceNets { reacts: !plan.reactions().is_empty(), ..InstanceNets::default() };
        for (index, function) in plan.functions().iter().enumerate().filter(|(_, function)| FusionExclusion::is_digital(function.mode)) {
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
        for function in plan.functions().iter().filter(|function| !FusionExclusion::is_digital(function.mode)) {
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

    /// Whether it writes `net`, by a definition or a commit.
    pub fn writes(&self, net: &FusedNet) -> bool {
        self.defines.binary_search(net).is_ok() || self.commits.binary_search(net).is_ok()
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

/// What every step of the fusion plan reads: the design, the plan of each body (by body index; `None` for a body with
/// nothing to run), and what each instance does with the nets.
#[derive(Clone, Copy, Debug)]
pub struct FusionInputs<'a> {
    /// The design.
    pub ir: &'a Ir,
    /// The plan of each body.
    pub plans: &'a [Option<BodyPlan>],
    /// What each instance does with the nets.
    pub usage: &'a NetUsage,
}
