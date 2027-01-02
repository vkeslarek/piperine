//! Reactions and the functions of the discrete half: what a reaction runs, its statements, and the `drive:*`, `event:*` and `at:*` functions.

use piperine_abi::layout::F64;
use piperine_abi::raw::{GROUND, aspect};
use piperine_abi::shape::index::{DiscretePinIndex, EventPinIndex};
use piperine_abi::shape::specification::{CommitSiteSpecification, ReactionSpecification};
use piperine_ir::{Body, EventSource, Expression, ExpressionId, Ir, IrOrigin, Projection, Statement, DependencyTarget as Query, ValueAnalysisKind, ValueType};

use crate::array::ArrayPin;
use crate::gradient::GradientPartials;
use crate::pin::PinLayout;
use crate::digital::{PlanDigital, RecordLayout};
use crate::plan::{BodyPlan, FunctionPlan, PlanMode, PlanPins, PlanShape, ReadSet, PlanSource, PlanTarget};

/// What a reaction of the shape runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactionMode {
    /// Reaction `k` of the body.
    Reaction(u32),
    /// The commit of drive `k`'s undelayed value after its delay.
    Delayed(u32),
    /// The arming of `at` event `k`: a commit to its pin due at its time (msl-digital A3).
    Arm(u32),
}

/// What one reaction of the shape does, parallel to the shape's reaction.
#[derive(Clone, Debug, PartialEq)]
pub struct ReactionPlan {
    /// What the reaction runs.
    pub mode: ReactionMode,
    /// The event pins it listens to, parallel to the reaction's `on`.
    pub on: Vec<u32>,
    /// Parallel to the reaction's reads, each a `VALUE` of a pin.
    pub reads: Vec<PlanSource>,
    /// Parallel to the reaction's statements.
    pub statements: Vec<StatementPlan>,
}

/// One statement of a reaction: the pin it commits to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatementPlan {
    /// `Target::Carrier` for a commit; `Target::EventPin` or `Target::Timer` for the statement
    /// of an arming reaction.
    pub target: PlanTarget,
    /// The delay of the commit when it is a literal greater than 0, in seconds: what fusion reads.
    pub min_after: Option<f64>,
    /// The `after` expression, when the site promises it as its least delay (ABI §7.5): a literal greater than 0, or a
    /// value of the params and the session temperature alone.
    pub promised: Option<ExpressionId>,
    /// The statement is `REPLACE` (ABI §9.2, ABI §7.5): a commit through it removes every pending one.
    pub replace: bool,
    /// The byte range `(offset, len)` the statement commits inside the pin, or inside one element of an array pin
    /// (`ArrayPin::range`); `None`: the whole pin, or the whole element.
    pub range: Option<(u32, u32)>,
}

impl StatementPlan {
    /// The statement of a commit to `carrier` delayed by `after`.
    pub fn commit(body: Body<'_>, carrier: u32, after: Option<ExpressionId>) -> StatementPlan {
        StatementPlan { target: PlanTarget::Carrier(carrier), min_after: after.and_then(|a| Self::min_after(body.ir(), a)), promised: after.filter(|a| Self::is_promised(body, *a)), replace: false, range: None }
    }

    /// The statement of a commit to `carrier` (an element of type `ty`, an array of `count` of them when `Some`) delayed
    /// by `after`, through the steps `path` into its value: over the whole element, or over the byte range of the field
    /// or value-array element the path names (ABI §4.2).
    pub fn commit_through(body: Body<'_>, carrier: u32, ty: &ValueType, count: Option<u64>, after: Option<ExpressionId>, path: &[Projection]) -> StatementPlan {
        let range = if count.is_some() || !path.is_empty() { ArrayPin::range(body.ir(), ty, path) } else { None };
        StatementPlan { range, ..Self::commit(body, carrier, after) }
    }

    /// The one statement of the reaction of drive `k` of `body`, a definition with `after`: a commit of what the
    /// definition names, a whole carrier or one element of an array of carriers.
    pub fn of_delayed(body: Body<'_>, k: u32) -> StatementPlan {
        let Some(drive) = body.drives().get(k as usize) else { return StatementPlan::commit(body, u32::MAX, None) };
        let Some(held) = body.carriers().get(drive.carrier as usize) else { return StatementPlan::commit(body, drive.carrier, drive.after) };
        let statement = StatementPlan::commit_through(body, drive.carrier, &held.value_type, held.count, drive.after, &[]);
        // a delayed definition of a resolved carrier commits its drive pin
        if PlanDigital::is_resolved(body, drive.carrier) { StatementPlan { target: PlanTarget::ResolvedDrive(drive.carrier), ..statement } } else { statement }
    }

    /// The statement of an emit site of stream `s`: the whole of its `RECORD` pin, due at the
    /// next microstep.
    pub fn record(s: u32) -> StatementPlan {
        StatementPlan { target: PlanTarget::Record(s), min_after: None, promised: None, replace: false, range: None }
    }

    /// The statements of reaction `k` of `body`, one per commit and per emit site, in ABI order.
    pub fn of_reaction(body: Body<'_>, k: u32) -> Vec<StatementPlan> {
        let ir = body.ir();
        body.reaction_statements(k)
            .into_iter()
            .filter_map(|id| match ir.statement(id) {
                Statement::Commit { carrier, after, target, .. } => {
                    let held = body.carriers().get(*carrier as usize)?;
                    let path = target.as_ref().map_or(&[][..], |t| t.path.as_slice());
                    let statement = StatementPlan::commit_through(body, *carrier, &held.value_type, held.count, *after, path);
                    // a commit of a resolved carrier writes its drive pin
                    Some(if PlanDigital::is_resolved(body, *carrier) { StatementPlan { target: PlanTarget::ResolvedDrive(*carrier), ..statement } } else { statement })
                }
                Statement::Emit { stream, .. } => Some(StatementPlan::record(*stream)),
                Statement::Let { .. } | Statement::Expression(_) | Statement::Assign { .. } | Statement::Contribute { .. } | Statement::BoundStep { .. } | Statement::Trace { .. } => None,
            })
            .collect()
    }

    /// The statements of the arming reaction of `at` event `k` of `body`, each `REPLACE`: the pin the timer fires, then, of
    /// one something re-arms, the pin of the time it fires for, which is due with the firing.
    pub fn arm(body: Body<'_>, k: u32) -> Vec<StatementPlan> {
        let guarded = body.events().get(k as usize).is_some_and(|e| e.guard.is_some());
        let fired = if guarded { PlanTarget::Timer(k) } else { PlanTarget::EventPin(k) };
        let reached = PlanDigital::is_rearmed(body, k).then_some(PlanTarget::Reached(k));
        [fired].into_iter().chain(reached).map(|target| StatementPlan { target, min_after: None, promised: None, replace: true, range: None }).collect()
    }

    /// Whether the delay `after` is promised: a literal greater than 0, or an expression that reads params and the session
    /// temperature alone and cannot fault, so a function of the parameter cone computes the value the reaction computes.
    pub fn is_promised(body: Body<'_>, after: ExpressionId) -> bool {
        match body.ir().expression(after) {
            Expression::Real(literal) => literal.get() > 0.0,
            _ => body.parameter_reads(after).is_some(),
        }
    }

    /// The `min_after` of a commit delayed by `after`: the delay itself when it is a real
    /// literal greater than 0, else none (ABI §8.6).
    pub fn min_after(ir: &Ir, after: ExpressionId) -> Option<f64> {
        match ir.expression(after) {
            Expression::Real(r) if r.get() > 0.0 => Some(r.get()),
            _ => None,
        }
    }
}

impl PlanDigital {
    /// Declares the discrete functions of `body`: `cross:*`, `ttol:*`, `etol:*`, `drive:*`,
    /// `event:*`, `drive:*.changed`, `at:*.*`.
    pub(crate) fn functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, gradient: &GradientPartials<'_>) -> Vec<FunctionPlan> {
        let mut functions = Vec::new();
        Self::cross_functions(s, pins, body, gradient, &mut functions);
        Self::tolerance_functions(s, pins, body, &mut functions);
        Self::drive_functions(s, pins, body, &mut functions);
        Self::event_functions(s, pins, body, &mut functions);
        Self::delayed_functions(s, pins, body, &mut functions);
        Self::rearm_functions(s, pins, body, &mut functions);
        Self::least_delay_functions(s, pins, body, &mut functions);
        functions
    }

    /// Declares `plan` as function `name` of `body` and appends it to `functions`.
    fn declare_function(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, functions: &mut Vec<FunctionPlan>, name: String, origin: &IrOrigin, plan: FunctionPlan) {
        BodyPlan::declare(s, pins, &[], body, &name, &Self::at(origin), &plan);
        functions.push(plan);
    }

    /// The `cross:*` functions, one per crossing event, each with the partials `gradient` asks of it.
    fn cross_functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, gradient: &GradientPartials<'_>, functions: &mut Vec<FunctionPlan>) {
        for (k, e) in body.events().iter().enumerate() {
            let EventSource::Cross { .. } = e.source else { continue };
            let k = k as u32;
            let set = ReadSet::target(body, Query::Cross(k));
            let mut plan = BodyPlan::function(PlanMode::Cross(k), &set, vec![(PlanTarget::Watch(k), Some(&set))]);
            gradient.declare(&mut plan);
            Self::declare_function(s, pins, body, functions, format!("cross:{k}"), &e.origin, plan);
        }
    }

    /// The `ttol:*` and `etol:*` functions of the crossing events that carry a tolerance.
    fn tolerance_functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        for (k, e) in body.events().iter().enumerate() {
            let k = k as u32;
            let EventSource::Cross { ttol, etol, .. } = e.source else { continue };
            if ttol.is_some() {
                let set = ReadSet::target(body, Query::Ttol(k));
                let plan = BodyPlan::function(PlanMode::Ttol(k), &set, vec![(PlanTarget::Ttol(k), None)]);
                Self::declare_function(s, pins, body, functions, format!("ttol:{k}"), &e.origin, plan);
            }
            if etol.is_some() {
                let set = ReadSet::target(body, Query::Etol(k));
                let plan = BodyPlan::function(PlanMode::Etol(k), &set, vec![(PlanTarget::Etol(k), None)]);
                Self::declare_function(s, pins, body, functions, format!("etol:{k}"), &e.origin, plan);
            }
        }
    }

    /// The `drive:*` functions, one per drive.
    fn drive_functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        for (k, d) in body.drives().iter().enumerate() {
            let k = k as u32;
            let set = ReadSet::target(body, Query::Drive(k));
            let write = match (d.after.is_some(), d.element.is_some()) {
                (true, _) => PlanTarget::Delayed(k),
                (false, true) => PlanTarget::ElementDrive(k),
                (false, false) if Self::is_resolved(body, d.carrier) => PlanTarget::ResolvedDrive(d.carrier),
                (false, false) => PlanTarget::Carrier(d.carrier),
            };
            let name = Self::drive_name(body, k);
            let plan = BodyPlan::function(PlanMode::Drive(k), &set, vec![(write, None)]);
            Self::declare_function(s, pins, body, functions, name, &d.origin, plan);
        }
    }

    /// The `event:*` functions, one per event a function has to gate.
    fn event_functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        for (k, e) in body.events().iter().enumerate() {
            let k = k as u32;
            let mut set = ReadSet::target(body, Query::Guard(k));
            match e.source {
                EventSource::Changed(c) => set.0.extend([PlanSource::Carrier(c), PlanSource::CarrierChanged(c)]),
                // `p.changed()`: the param pin's value and the byte the host's `set` stamps
                EventSource::ParamChanged(p) => set.0.extend([PlanSource::Param(p), PlanSource::ParamChanged(p)]),
                EventSource::Cross { .. } if e.guard.is_some() => {
                    set.0.insert(PlanSource::Crossed(k));
                }
                EventSource::Cross { .. } => continue,
                // a guarded timer fires its own pin, which the event function gates
                EventSource::At(_) if e.guard.is_some() => {
                    set.0.insert(PlanSource::Timer(k));
                }
                // an unguarded one is fired by its arming reaction's statement
                EventSource::At(_) => continue,
                // `settle` (§13 rule 17): the settle pin's `CHANGED` byte, gated by the guard
                EventSource::Settle => {
                    set.0.insert(PlanSource::Settle);
                }
                // `lines[k].changed()` (§13 rule 9): the element's value and `CHANGED` byte, gated by the guard
                EventSource::ElementChanged { carrier, element } => {
                    set.0.extend([PlanSource::Element(carrier, element, aspect::DISCRETE_PIN_VALUE), PlanSource::Element(carrier, element, aspect::DISCRETE_PIN_CHANGED)]);
                }
            }
            let plan = BodyPlan::function(PlanMode::Event(k), &set, vec![(PlanTarget::EventPin(k), None)]);
            Self::declare_function(s, pins, body, functions, format!("event:{k}"), &e.origin, plan);
        }
    }

    /// The `drive:*.changed` functions of the delayed drives.
    fn delayed_functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        for (k, d) in body.drives().iter().enumerate() {
            if d.after.is_none() {
                continue;
            }
            let k = k as u32;
            let set = ReadSet([PlanSource::Delayed(k), PlanSource::DelayedChanged(k)].into_iter().collect());
            let name = format!("{}.changed", Self::drive_name(body, k));
            let plan = BodyPlan::function(PlanMode::DelayedEvent(k), &set, vec![(PlanTarget::DelayedEventPin(k), None)]);
            Self::declare_function(s, pins, body, functions, name, &d.origin, plan);
        }
    }

    /// The `at:*.*` functions that re-arm an event when a carrier, an element or a param its time reads changes.
    fn rearm_functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        for (k, e) in body.events().iter().enumerate() {
            let event = k as u32;
            for &(cause, _) in pins.rearms.get(k).map_or(&[][..], Vec::as_slice) {
                let name = format!("at:{k}.{}", cause.name(body));
                let plan = BodyPlan::function(PlanMode::Rearm { event, cause }, &cause.reads(body), vec![(PlanTarget::Rearm { event, cause }, None)]);
                Self::declare_function(s, pins, body, functions, name, &e.origin, plan);
            }
        }
    }

    /// The `after:*` functions, one per promised delay that is computed: the least delay of its commit sites.
    fn least_delay_functions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        for &(after, _) in &pins.least_delays {
            let Some(reads) = body.parameter_reads(after).filter(|_| !matches!(body.ir().expression(after), Expression::Real(_))) else { continue };
            let temperature = reads.temperature.then_some(PlanSource::Temperature);
            let set = ReadSet(reads.params.into_iter().map(PlanSource::Param).chain(temperature).collect());
            let plan = BodyPlan::function(PlanMode::LeastDelay(after), &set, vec![(PlanTarget::LeastDelay(after), None)]);
            Self::declare_function(s, pins, body, functions, format!("after:{}", after.index()), body.origin(), plan);
        }
    }

    /// The name of drive `k`'s function: `drive:<carrier>`, `drive:<carrier>[<element>]` for one element.
    pub fn drive_name(body: Body<'_>, k: u32) -> String {
        let Some(drive) = body.drives().get(k as usize) else { return format!("drive:{k}") };
        match drive.element {
            Some(element) => format!("drive:{}[{element}]", Self::carrier_name(body, drive.carrier)),
            None => format!("drive:{}", Self::carrier_name(body, drive.carrier)),
        }
    }

    /// What reaction `k` of `body` reads: its own dependency set.
    pub(super) fn reaction_reads(body: Body<'_>, k: u32) -> ReadSet {
        ReadSet::target(body, Query::Reaction(k))
    }

    /// Declares the reactions of `body`: its own, then one per drive with `after`.
    pub(crate) fn reactions(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>) -> Vec<ReactionPlan> {
        let mut reactions = Vec::new();
        for (k, r) in body.reactions().iter().enumerate() {
            let plan = ReactionPlan {
                mode: ReactionMode::Reaction(k as u32),
                on: r.on.iter().map(|e| pins.events.get(*e as usize).copied().unwrap_or(u32::MAX)).collect(),
                // ABI §7.1: a reaction reads no `FREQ`; the `freq()` of a function it calls is 0
                // (§14.4.4), which the printer binds
                reads: Self::reaction_reads(body, k as u32).0.into_iter().filter(|s| *s != PlanSource::Frequency).collect(),
                statements: StatementPlan::of_reaction(body, k as u32),
            };
            Self::declare(s, pins, body, &format!("reaction:{k}"), &Self::at(&r.origin), &plan);
            reactions.push(plan);
        }
        for (k, d) in body.drives().iter().enumerate() {
            let k = k as u32;
            let Some(delayed) = pins.delayed(k) else { continue };
            let mut set = ReadSet::target(body, Query::DriveAfter(k));
            set.0.insert(PlanSource::Delayed(k));
            let plan = ReactionPlan {
                mode: ReactionMode::Delayed(k),
                on: vec![delayed.event],
                reads: set.0.into_iter().collect(),
                statements: vec![StatementPlan::of_delayed(body, k)],
            };
            let name = Self::drive_name(body, k);
            Self::declare(s, pins, body, &name, &Self::at(&d.origin), &plan);
            reactions.push(plan);
        }
        for (k, e) in body.events().iter().enumerate() {
            let EventSource::At(_) = e.source else { continue };
            let event = k as u32;
            let mut set = ReadSet::target(body, Query::At(event));
            set.0.insert(PlanSource::Time);
            set.0.insert(PlanSource::Tick);
            // `at` is armed in a transient alone (§16.1 rule 3)
            set.0.insert(PlanSource::Analysis(ValueAnalysisKind::Transient));
            // the tick that tells the time from the time of the instant (§13 rule 4), and the time the timer fired for last
            set.0.insert(PlanSource::Resolution);
            if Self::is_rearmed(body, event) {
                set.0.insert(PlanSource::Reached(event));
            }
            let mut on: Vec<u32> = pins.start.into_iter().collect();
            on.extend(pins.rearms.get(k).map_or(&[][..], Vec::as_slice).iter().map(|(_, pin)| *pin));
            let plan = ReactionPlan {
                mode: ReactionMode::Arm(event),
                on,
                reads: set.0.into_iter().collect(),
                statements: StatementPlan::arm(body, event),
            };
            Self::declare(s, pins, body, &format!("at:{k}"), &Self::at(&e.origin), &plan);
            reactions.push(plan);
        }
        reactions
    }

    /// Adds `plan` to the shape as reaction `name`: each statement is a commit site that commits the whole of its
    /// carrier's pin, or fires an event pin (no bytes, ABI §4.3).
    pub(super) fn declare(s: &mut PlanShape, pins: &PlanPins, body: Body<'_>, name: &str, origin: &str, plan: &ReactionPlan) {
        let limits = body.limits().len() as u32;
        let stims = body.stimuli().len() as u32;
        let mut reaction = ReactionSpecification::new(name).origin(origin);
        for on in &plan.on {
            reaction.triggered_by(s.event(*on).unwrap_or(EventPinIndex::at(u32::MAX)));
        }
        for r in &plan.reads {
            let read = BodyPlan::read(s, pins, limits, stims, *r).element(r.element());
            reaction.read_bytes(read, s.read_length(read));
        }
        for statement in &plan.statements {
            reaction.commit_site(Self::commit_site(s, pins, body, statement));
        }
        s.reaction(reaction);
    }

    /// The commit site of one statement: its target, its byte range, `REPLACES_PENDING` and its least delay.
    fn commit_site(s: &PlanShape, pins: &PlanPins, body: Body<'_>, statement: &StatementPlan) -> CommitSiteSpecification {
        let discrete = |pin: u32, length: u32| {
            let (offset, length) = statement.range.unwrap_or((0, length));
            CommitSiteSpecification::discrete_pin(s.discrete(pin).unwrap_or(DiscretePinIndex::at(u32::MAX)), offset, length)
        };
        let event = |pin: u32| CommitSiteSpecification::event_pin(s.event(pin).unwrap_or(EventPinIndex::at(u32::MAX)));
        let site = match statement.target {
            PlanTarget::Carrier(c) => {
                discrete(pins.carrier(c), body.carriers().get(c as usize).and_then(|x| PinLayout::in_ir(body.ir(), &x.value_type)).map_or(0, |l| l.size()))
            }
            PlanTarget::ResolvedDrive(c) => discrete(pins.resolved_drive(c), Self::drive_size(body, c)),
            PlanTarget::EventPin(k) => event(pins.events.get(k as usize).copied().unwrap_or(GROUND)),
            PlanTarget::Timer(k) => event(pins.timer(k)),
            PlanTarget::Reached(k) => discrete(pins.reached(k), F64.size),
            PlanTarget::Record(r) => {
                discrete(pins.record(r), body.streams().get(r as usize).and_then(|stream| RecordLayout::in_ir(body.ir(), stream)).map_or(0, |l| l.size))
            }
            _ => discrete(GROUND, 0),
        };
        let site = if statement.replace { site.replaces_pending() } else { site };
        match statement.promised.and_then(|after| pins.least_delay(after)) {
            Some(pin) => site.minimum_delay(s.discrete(pin).unwrap_or(DiscretePinIndex::at(u32::MAX))),
            None => site,
        }
    }
}
