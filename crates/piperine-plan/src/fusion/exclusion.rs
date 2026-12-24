//! `FusionExclusion` and `FusionCandidates` (design.md §8.1 step 1): per placed instance, fusable, or the first
//! exclusion of the table that holds for its body. A reaction that emits a record is no exclusion (OQ4).

use std::collections::BTreeSet;

use piperine_abi::raw::aspect;
use piperine_ir::{Body, CarrierRole, EventSource, Expression, ExpressionId, InstanceHandle, InstanceId, Ir, IrNetId, Statement};

use crate::plan::{BodyPlan, PlanMode, PlanSource};

/// Why an instance stays on the event engine, with the text the fusion report prints. The order of the
/// variants is the order of design.md §8.1: an instance is left out for the first that holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FusionExclusion {
    /// Its body is external: a foreign device runs it, and its code is not the design's to fuse (Part III §8.5.11).
    External,
    /// Its body has a node, a branch, an `analog` block, a `cross` event, or digital code that reads a continuous pin.
    AnalogPart,
    /// The host reads a named `let` of its body and nothing of it is analog: the value is a function of the body's own device
    /// (`operating_point`), which a unit does not hold. The values and the time points of the run are those of the fused design.
    ObservedLet,
    /// A commit or a definition with `after`.
    DelayedCommit,
    /// A reaction reads the `HORIZON` of its call (no MSL code does; a foreign or hand-written shape may).
    ReadsHorizon,
    /// A carrier of a resolved nature, its drive or `others()`.
    ResolvedNet,
    /// No MSL body: a device the IR does not hold, named for the report of a mixed netlist.
    Foreign,
    /// An `at`, `settle` or `start` event.
    TimerOrSettle,
    /// An array of carriers or a drive of one element.
    ArrayCarrier,
    /// Reads a `simparam`.
    SessionParameter,
    /// A param with a `where`: its check is a function of the member's shape, which a host write of the param runs and a
    /// unit does not hold.
    ParamCondition,
    /// A carrier it owns (an `out` port or a `signal`) that nothing in the design writes: the unit keeps a slot for a net a
    /// member writes only, so the net would have no name and no initial value for a host to read (the net's path).
    UnwrittenCarrier(String),
    /// A carrier it commits is also written from outside its domain (the net's path).
    SharedWriter(String),
    /// Fusing it would close a loop through a definition that is not fused (the net the loop re-enters by).
    FalseLoop(String),
    /// A combinational instance between two domains.
    JoinsTwoDomains,
    /// A form the kernel printer refuses, by name.
    UnprintedForm(String),
}

impl FusionExclusion {
    /// The reason the fusion report prints for an instance left out for this exclusion.
    pub fn text(&self) -> String {
        match self {
            FusionExclusion::External => "an external device".to_string(),
            FusionExclusion::AnalogPart => "an analog part".to_string(),
            FusionExclusion::ObservedLet => "a `let` the host reads".to_string(),
            FusionExclusion::DelayedCommit => "a definition with `after`, or a commit with a nonzero `after`".to_string(),
            FusionExclusion::ReadsHorizon => "reads `HORIZON`".to_string(),
            FusionExclusion::ResolvedNet => "a resolved net".to_string(),
            FusionExclusion::Foreign => "a foreign device".to_string(),
            FusionExclusion::TimerOrSettle => "an `at`, `settle` or `start` event".to_string(),
            FusionExclusion::ArrayCarrier => "an array of carriers".to_string(),
            FusionExclusion::SessionParameter => "reads a `simparam`".to_string(),
            FusionExclusion::ParamCondition => "a param with a `where`".to_string(),
            FusionExclusion::UnwrittenCarrier(net) => format!("`{net}` is a carrier nothing writes"),
            FusionExclusion::SharedWriter(net) => format!("`{net}` is also written outside its domain"),
            FusionExclusion::FalseLoop(net) => format!("fusing it closes a loop through `{net}`"),
            FusionExclusion::JoinsTwoDomains => "a combinational instance between two domains".to_string(),
            FusionExclusion::UnprintedForm(form) => format!("a form the fused printer does not print: {form}"),
        }
    }

    /// The first exclusion of step 1 that holds for `body` planned as `plan`; `None` when the body may be fused.
    pub fn of_body(body: Body<'_>, plan: &BodyPlan) -> Option<FusionExclusion> {
        let checks: [(fn(Body<'_>, &BodyPlan) -> bool, FusionExclusion); 9] = [
            (Self::has_analog_part, FusionExclusion::AnalogPart),
            (Self::has_observed_let, FusionExclusion::ObservedLet),
            (Self::has_delayed_commit, FusionExclusion::DelayedCommit),
            (Self::reads_horizon, FusionExclusion::ReadsHorizon),
            (Self::has_resolved_net, FusionExclusion::ResolvedNet),
            (Self::has_timer_or_settle, FusionExclusion::TimerOrSettle),
            (Self::has_array_carrier, FusionExclusion::ArrayCarrier),
            (Self::reads_session_parameter, FusionExclusion::SessionParameter),
            (Self::has_param_condition, FusionExclusion::ParamCondition),
        ];
        checks.into_iter().find(|(holds, _)| holds(body, plan)).map(|(_, exclusion)| exclusion)
    }

    /// A node, a branch, an `analog` block, a `cross` event, or a discrete function or reaction that reads a continuous pin.
    fn has_analog_part(body: Body<'_>, plan: &BodyPlan) -> bool {
        let crosses = body.events().iter().any(|event| matches!(event.source, EventSource::Cross { .. }));
        let reaction_reads = plan.reactions().iter().flat_map(|reaction| reaction.reads.iter());
        let reads_pin = plan.digital_reads().chain(reaction_reads).any(|read: &PlanSource| read.is_pin());
        !body.nodes().is_empty() || !body.branches().is_empty() || body.analog().is_some() || crosses || reads_pin
    }

    /// An operating-point variable: what the host reads adds a function to the body, and no analog part.
    fn has_observed_let(_: Body<'_>, plan: &BodyPlan) -> bool {
        plan.functions().iter().any(|function| function.mode == PlanMode::OperatingPoint)
    }

    /// A definition with `after` (any delay: a delayed definition is a pin, an event and a reaction of its own), or a
    /// commit whose `after` is not the literal 0. `after 0` is the next microstep (part III §12.1.4), the plain
    /// commit's; a delay that is an expression is not known to be 0 before the run, so it counts as nonzero.
    fn has_delayed_commit(body: Body<'_>, _: &BodyPlan) -> bool {
        let ir = body.ir();
        let nonzero = |after: ExpressionId| !matches!(ir.expression(after), Expression::Real(r) if r.get() == 0.0);
        let delayed_commit = (0..body.reactions().len() as u32)
            .flat_map(|k| body.reaction_statements(k))
            .any(|id| matches!(ir.statement(id), Statement::Commit { after: Some(after), .. } if nonzero(*after)));
        body.drives().iter().any(|drive| drive.after.is_some()) || delayed_commit
    }

    /// A reaction of the shape that reads the `HORIZON` of its call.
    fn reads_horizon(_: Body<'_>, plan: &BodyPlan) -> bool {
        plan.shape().reactions.iter().any(|reaction| reaction.reads.iter().any(|read| read.aspect == aspect::HORIZON))
    }

    /// A carrier of a resolved nature (its drive and `others()` come with it).
    fn has_resolved_net(body: Body<'_>, _: &BodyPlan) -> bool {
        body.carriers().iter().any(|carrier| matches!(carrier.role, CarrierRole::Resolved { .. }))
    }

    /// An `at` or a `settle` event (an `at` brings the `START` pin with it).
    fn has_timer_or_settle(body: Body<'_>, _: &BodyPlan) -> bool {
        body.events().iter().any(|event| matches!(event.source, EventSource::At(_) | EventSource::Settle))
    }

    /// A param with a `where`: a check function of the plan.
    fn has_param_condition(_: Body<'_>, plan: &BodyPlan) -> bool {
        plan.functions().iter().any(|function| matches!(function.mode, PlanMode::Check(_)))
    }

    /// An array of carriers, or a drive of one element.
    fn has_array_carrier(body: Body<'_>, _: &BodyPlan) -> bool {
        body.carriers().iter().any(|carrier| carrier.count.is_some()) || body.drives().iter().any(|drive| drive.element.is_some())
    }

    /// A read of a session parameter.
    fn reads_session_parameter(body: Body<'_>, _: &BodyPlan) -> bool {
        !body.session_parameters().is_empty()
    }
}

/// Where a placed instance stands for fusion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstanceStanding {
    /// It may be fused: it has a discrete function or a reaction, and no exclusion holds.
    Candidate,
    /// It stays on the event engine, for this reason.
    Left(FusionExclusion),
    /// It runs nothing of its own (no plan, or no function and no reaction: a body that only declares the
    /// carriers its children meet on), so there is nothing to fuse and nothing to leave out.
    Inert,
}

/// The standing of every instance of a design, by instance index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionCandidates {
    standings: Vec<InstanceStanding>,
}

impl FusionCandidates {
    /// The standing of each instance of `ir`, its body planned by `plans` (one entry per body, by body index;
    /// `None` for a body with nothing to run). The exclusion of a body is found once and holds for each of its
    /// instances.
    pub fn of(ir: &Ir, plans: &[Option<BodyPlan>]) -> FusionCandidates {
        let by_body: Vec<Option<InstanceStanding>> = ir.bodies().map(|body| Self::body_standing(body, plans.get(body.id().index()).and_then(Option::as_ref))).collect();
        let array_nets = Self::array_nets(ir);
        let standings = ir
            .instances()
            .map(|instance| match by_body[instance.body().id().index()].clone() {
                // a carrier on an element or a window of an array net is an array carrier of the placement
                Some(InstanceStanding::Candidate) if Self::binds_an_array_net(instance, &array_nets) => InstanceStanding::Left(FusionExclusion::ArrayCarrier),
                standing => standing.unwrap_or(InstanceStanding::Inert),
            })
            .collect();
        FusionCandidates { standings }
    }

    /// The array nets of `ir`: each net an array carrier of the instance that declares it is bound to, found in one pass
    /// over the instances' array carriers.
    fn array_nets(ir: &Ir) -> BTreeSet<IrNetId> {
        let mut nets = BTreeSet::new();
        for instance in ir.instances() {
            for (c, _) in instance.body().carriers().iter().enumerate().filter(|(_, carrier)| carrier.count.is_some()) {
                let Some(net) = instance.net(c) else { continue };
                if net.declared_by().id() == instance.id() {
                    nets.insert(net.id());
                }
            }
        }
        nets
    }

    /// Whether a carrier of `instance` is bound to an array net (an element or a window of it), one of `array_nets`: the
    /// unit's port of that net would be the whole array.
    fn binds_an_array_net(instance: InstanceHandle<'_>, array_nets: &BTreeSet<IrNetId>) -> bool {
        (0..instance.body().carriers().len()).filter_map(|c| instance.net(c)).any(|net| array_nets.contains(&net.id()))
    }

    /// The standing of every instance of `body`, planned as `plan`: an external body is left out whether or not it has a
    /// plan; `None` for any other body with no plan.
    fn body_standing(body: Body<'_>, plan: Option<&BodyPlan>) -> Option<InstanceStanding> {
        if body.external().is_some() {
            return Some(InstanceStanding::Left(FusionExclusion::External));
        }
        plan.map(|plan| Self::standing_of(body, plan))
    }

    /// The standing of an instance of body `body`, planned as `plan`.
    fn standing_of(body: Body<'_>, plan: &BodyPlan) -> InstanceStanding {
        let discrete = plan.functions().iter().any(|function| function.mode.is_digital());
        match FusionExclusion::of_body(body, plan) {
            Some(exclusion) => InstanceStanding::Left(exclusion),
            None if discrete || !plan.reactions().is_empty() => InstanceStanding::Candidate,
            None => InstanceStanding::Inert,
        }
    }

    /// The standing of `instance`; `Inert` for an id out of range.
    pub fn standing(&self, instance: InstanceId) -> &InstanceStanding {
        self.standings.get(instance.index()).unwrap_or(&InstanceStanding::Inert)
    }

    /// The instances that may be fused, in instance order.
    pub fn candidates(&self) -> Vec<InstanceId> {
        self.standings.iter().enumerate().filter(|(_, standing)| **standing == InstanceStanding::Candidate).map(|(index, _)| InstanceId(index as u32)).collect()
    }

    /// The instances left out, with their reasons, in instance order.
    pub fn left(&self) -> Vec<(InstanceId, &FusionExclusion)> {
        self.standings
            .iter()
            .enumerate()
            .filter_map(|(index, standing)| match standing {
                InstanceStanding::Left(exclusion) => Some((InstanceId(index as u32), exclusion)),
                _ => None,
            })
            .collect()
    }

    /// Leaves `instance` out for `exclusion` (a rule of the grouping, step 2, that the candidate breaks).
    pub(crate) fn leave(&mut self, instance: InstanceId, exclusion: FusionExclusion) {
        if let Some(standing) = self.standings.get_mut(instance.index()) {
            *standing = InstanceStanding::Left(exclusion);
        }
    }
}
