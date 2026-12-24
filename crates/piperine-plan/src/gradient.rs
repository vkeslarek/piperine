//! What a design is differentiated against (LRM §21 rule 7, §23.3): which params have a gradient, and which reads of
//! each body a build has to declare partials for.
//!
//! [`GradientReach`] answers for the design as written: a host lists it whether or not it asks for a gradient.
//! [`GradientReads`] answers for one request. The empty request is every build of a run with no gradient, and it changes
//! nothing of that build.
//!
//! - `flow`: the ways a value follows a read; `kinds`: what a value of each type can carry of a derivative;
//! - `walk`: the walk of a body's code that finds what each value it writes follows; `body`: what it found, by the write;
//! - `partials`: the partials the functions of a body declare against the reads of a request.
//!
//! Data path: a body's code → `BodyFlow` → `GradientReach` (what a param reaches) and `GradientReads` (what a request reads).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Body, BodyId, ExpressionId, InstanceId, Ir, ValueType};

use crate::derive::Derivation;
use crate::error::PlanError;

mod body;
mod callables;
mod flow;
mod kinds;
mod partials;
mod walk;

use body::{BodyFlow, MovingRead};
use flow::ReadFlow;
use kinds::TypeKinds;
pub(crate) use partials::GradientPartials;
use partials::RoundedReads;
use walk::FlowWalk;

/// Why a param has no gradient (§21 rule 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientObstacle {
    /// It only selects: a `match`, an `if`, a generation.
    Selects,
    /// It reaches only discrete values that are not real, a `where` or nothing.
    DiscreteOnly,
    /// A write of it makes the instance again.
    Structural,
    /// It is no `f64`.
    NotFloat,
    /// It is of an instance whose device is a foreign library.
    Foreign,
}

/// Which params of a design have a gradient.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GradientReach {
    /// The reason of each param that has none, or that it has one, by instance and param. A param the walk does not meet
    /// has no entry.
    params: BTreeMap<(InstanceId, u32), Result<(), GradientObstacle>>,
}

impl GradientReach {
    /// The params of `ir` a gradient can be taken against: each `f64` param that by itself reaches, there or in an instance
    /// that derives a param from it, a contribution, an expression that reads a probe, a commit, a definition or a record of a
    /// float, or the time of an event.
    pub fn of(ir: &Ir) -> GradientReach {
        let ways = ParamWays::of(ir);
        let mut params = BTreeMap::new();
        for instance in ir.instances() {
            for (index, _) in (0u32..).zip(instance.body().params()) {
                params.insert((instance.id(), index), ways.answer(instance.body(), instance.id(), index));
            }
        }
        GradientReach { params }
    }

    /// Whether param `param` (its index in the body) of `instance` has a gradient, or why it has none. A param the walk
    /// did not meet reaches no real value: `DiscreteOnly`.
    pub fn param(&self, instance: InstanceId, param: u32) -> Result<(), GradientObstacle> {
        self.params.get(&(instance, param)).copied().unwrap_or(Err(GradientObstacle::DiscreteOnly))
    }
}

/// How the params of one instance reach what a run gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ParamWay {
    /// By itself, a real value or an expression that reads a probe.
    reaches: bool,
    /// By choosing one.
    selects: bool,
}

impl ParamWay {
    /// Adds the ways of `other`.
    fn add(&mut self, other: ParamWay) {
        self.reaches |= other.reaches;
        self.selects |= other.selects;
    }
}

/// The ways of every param of a design, those through the params derived from it included.
struct ParamWays {
    /// By instance and param.
    ways: BTreeMap<(InstanceId, u32), ParamWay>,
}

impl ParamWays {
    /// The ways of the params of `ir`.
    fn of(ir: &Ir) -> ParamWays {
        let bodies: BTreeMap<BodyId, Vec<ParamWay>> = ir.bodies().map(|body| (body.id(), Self::own(body))).collect();
        let mut ways = BTreeMap::new();
        for instance in ir.instances() {
            for (index, way) in (0u32..).zip(&bodies[&instance.body().id()]) {
                ways.insert((instance.id(), index), *way);
            }
        }
        let mut ways = ParamWays { ways };
        // a param comes before those derived from it, so from the last back each finds what its derived ones reach
        let mut flows = BTreeMap::new();
        for derivation in Derivation::of(ir).iter().rev() {
            let parent = ir.instance(derivation.parent).body();
            let flow = flows.entry((parent.id(), derivation.expression)).or_insert_with(|| FlowWalk::of_expression(parent, derivation.expression));
            ways.derive(parent, derivation, ir.instance(derivation.child).body(), flow);
        }
        ways
    }

    /// The ways of each param of `body` within its own code. What a foreign device does with a param is not known, so a param it
    /// takes is one it may use.
    fn own(body: Body<'_>) -> Vec<ParamWay> {
        if body.external().is_some() {
            return vec![ParamWay { reaches: true, selects: false }; body.params().len()];
        }
        let flow = BodyFlow::of(body);
        (0..body.params().len() as u32).map(|param| flow.way(param)).collect()
    }

    /// Adds to the params of `parent` the ways of the param `derivation` gives, which `flow` says how it follows.
    fn derive(&mut self, parent: Body<'_>, derivation: &Derivation, child: Body<'_>, flow: &ReadFlow) {
        let given = self.ways.get(&(derivation.child, derivation.param)).copied().unwrap_or_default();
        // a write of a structural param makes its instance again: what gives it chooses the instance
        let structural = child.params().get(derivation.param as usize).is_some_and(|param| param.structural);
        for index in 0..parent.params().len() as u32 {
            let way = if structural { ParamWay { reaches: false, selects: flow.all().contains(index as usize) } } else { flow.way_through(index as usize, given) };
            self.ways.entry((derivation.parent, index)).or_default().add(way);
        }
    }

    /// Whether param `index` of `instance`, of the body `body`, has a gradient, or why it has none.
    fn answer(&self, body: Body<'_>, instance: InstanceId, index: u32) -> Result<(), GradientObstacle> {
        let param = &body.params()[index as usize];
        let way = self.ways.get(&(instance, index)).copied().unwrap_or_default();
        if body.external().is_some() {
            Err(GradientObstacle::Foreign)
        } else if param.structural {
            Err(GradientObstacle::Structural)
        } else if param.value_type != ValueType::F64 {
            Err(GradientObstacle::NotFloat)
        } else if way.reaches {
            Ok(())
        } else if way.selects {
            Err(GradientObstacle::Selects)
        } else {
            Err(GradientObstacle::DiscreteOnly)
        }
    }
}

impl BodyFlow {
    /// How param `param` reaches what the body writes.
    fn way(&self, param: u32) -> ParamWay {
        let index = param as usize;
        ParamWay { reaches: self.written.carried.contains(index) || self.written.lost.contains(index) || self.beside_a_probe.contains(index), selects: self.written.selecting.contains(index) }
    }
}

impl ReadFlow {
    /// The ways of the param `index`, which this value follows, through a param that has this value and the ways `given`.
    fn way_through(&self, index: usize, given: ParamWay) -> ParamWay {
        let used = given.reaches || given.selects;
        ParamWay {
            reaches: given.reaches && (self.carried.contains(index) || self.lost.contains(index)),
            selects: (used && self.selecting.contains(index)) || (given.selects && self.all().contains(index)),
        }
    }
}

/// The reads of one body whose partials a request needs: what may move in a run with gradients. An event moves the time and what it
/// commits for the whole circuit, so a body no param reaches needs its carriers and its time all the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BodyGradientReads {
    /// The params, by index in the body: those asked and every one derived from them.
    pub params: BTreeSet<u32>,
    /// The carriers with an `f64` in their value that a term, the input of a limit or a crossing of the body reads, by index in the
    /// body. An array of carriers, whole or by one element, and what others drive are of other pins and are not here.
    pub carriers: BTreeSet<u32>,
    /// Whether one of those reads the time: an event moves the end of a step.
    pub time: bool,
}

impl BodyGradientReads {
    /// Whether the body needs no partial of this request.
    pub fn is_empty(&self) -> bool {
        self.params.is_empty() && self.carriers.is_empty() && !self.time
    }
}

/// What a build has to differentiate: per body, its reads. Two instances of one body share its code, so the reads of a
/// body are those of all its instances.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GradientReads {
    /// Every body of the design that reads something that may move; none for the empty request.
    bodies: BTreeMap<BodyId, BodyGradientReads>,
}

impl GradientReads {
    /// The reads of a request for `params`, closed over the params others derive from them, with what each body of the
    /// design reads of the carriers and of the time. An empty request reads nothing.
    pub fn of(ir: &Ir, params: &[(InstanceId, u32)]) -> GradientReads {
        if params.is_empty() {
            return GradientReads::default();
        }
        let mut bodies: BTreeMap<BodyId, BodyGradientReads> = BTreeMap::new();
        for instance in ir.instances() {
            bodies.entry(instance.body().id()).or_insert_with(|| Self::moving(instance.body()));
        }
        for (instance, param) in Self::closed(ir, params) {
            bodies.entry(ir.instance(instance).body().id()).or_default().params.insert(param);
        }
        bodies.retain(|_, reads| !reads.is_empty());
        GradientReads { bodies }
    }

    /// What an event may move of what `body` reads: its carriers and the time.
    fn moving(body: Body<'_>) -> BodyGradientReads {
        let flow = BodyFlow::of(body);
        let read = flow.read_by_an_analog_function();
        let mut kinds = TypeKinds::of(body.ir());
        let carriers = (0u32..).zip(body.carriers()).filter(|(index, carrier)| carrier.count.is_none() && read.contains(flow.sources.index(MovingRead::Carrier(*index))) && kinds.floats(&carrier.value_type).real).map(|(index, _)| index).collect();
        BodyGradientReads { params: BTreeSet::new(), carriers, time: read.contains(flow.sources.index(MovingRead::Time)) }
    }

    /// `params` with every param of a float derived from one of them. One that is no float has a derivative of 0.
    fn closed(ir: &Ir, params: &[(InstanceId, u32)]) -> BTreeSet<(InstanceId, u32)> {
        let mut closed: BTreeSet<(InstanceId, u32)> = params.iter().copied().collect();
        let mut kinds = TypeKinds::of(ir);
        let mut flows: BTreeMap<(BodyId, ExpressionId), ReadFlow> = BTreeMap::new();
        for derivation in Derivation::of(ir) {
            let parent = ir.instance(derivation.parent).body();
            let flow = flows.entry((parent.id(), derivation.expression)).or_insert_with(|| FlowWalk::of_expression(parent, derivation.expression));
            let follows = (0..parent.params().len() as u32).any(|index| flow.all().contains(index as usize) && closed.contains(&(derivation.parent, index)));
            let floats = kinds.floats(&ir.instance(derivation.child).body().params()[derivation.param as usize].value_type);
            if follows && (floats.real || floats.other) {
                closed.insert((derivation.child, derivation.param));
            }
        }
        closed
    }

    /// The reads of `body`: empty for one that reads nothing that may move, and for every one with the empty request.
    pub fn body(&self, body: BodyId) -> BodyGradientReads {
        self.bodies.get(&body).cloned().unwrap_or_default()
    }

    /// Refuses `body`, by name, when something of it that may move in the run of this request reaches a value it writes through a cast to
    /// `f16`, `f32` or `f128`. Whether it does move is not asked: a cast that nothing moves in the run is refused too. The empty request
    /// refuses nothing.
    pub fn refuse_rounding(&self, body: Body<'_>) -> Result<(), PlanError> {
        if self.is_empty() { Ok(()) } else { RoundedReads::of(body, &self.body(body.id()).params).refuse() }
    }

    /// Whether the build is that of a run with no gradient.
    pub fn is_empty(&self) -> bool {
        self.bodies.values().all(BodyGradientReads::is_empty)
    }
}
