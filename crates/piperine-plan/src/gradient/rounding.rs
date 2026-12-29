//! [`RoundedCast`]: where the code of a body rounds a real it reads to an `f16`, an `f32` or an `f128` on the way to what it writes,
//! and the run takes the derivative of that from a difference of the code. A tangent passes such a cast (LRM §14.2.3), and a difference
//! reads the rounding in place of the slope. A run is told of each, and loses the derivative by name where what is read moves (LRM §23.3,
//! design D58).

use std::collections::BTreeSet;

use piperine_ir::{Body, ExpressionId, Statement};

use super::body::{BodyFlow, MovingRead, RoundedAnalog, RoundedValue};
use super::flow::SourceBits;
use super::walk::{FlowWalk, SourceTable};
use crate::digital::ReactionMode;
use crate::plan::{BodyPlan, PlanMode, PlanSource, PlanTarget};

/// Where in a shape a cast rounds a read.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CastPlace {
    /// In a function of the digital side.
    Function {
        /// The function's index in the shape.
        function: u32,
        /// The position of the read among its reads.
        read: u32,
        /// The position of the write among its writes.
        write: u32,
    },
    /// In a reaction.
    Reaction {
        /// The reaction's index in the shape.
        reaction: u32,
        /// The position of the read among its reads.
        read: u32,
        /// The position of the commit among its commit sites.
        write: u32,
        /// Whether the read reaches the delay of the commit, and not what it writes.
        delay: bool,
    },
    /// In an analog function, of the value of the discrete pin at this row.
    Pin(u32),
    /// In an analog function, of a potential, a flow or the output of a site.
    Probes,
    /// In an analog function, of the time or of the lag of a kernel.
    Time,
    /// In the operating-point variable of this name, whatever it reads.
    Variable(String),
}

/// One read that reaches one value through a cast to a float of another width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundedCast {
    /// Where.
    pub place: CastPlace,
    /// What is read, in words.
    pub read: String,
    /// What is written from it, in words.
    pub written: String,
}

impl RoundedCast {
    /// Whether `expression`, over the params of `parent`, follows the param at `index` through a cast to `f16`, `f32` or `f128`.
    pub(crate) fn of_a_given_param(parent: Body<'_>, expression: ExpressionId, index: usize) -> bool {
        FlowWalk::of_expression(parent, expression).rounded.contains(index)
    }

    /// Every such read of `body`, whose shape is `plan`'s, each place once. A read an analog function declares a partial against is none:
    /// its tangent passes the cast. The params an analog function rounds are not here: a request
    /// for one is refused by [`BodyPlan::differentiated`].
    pub fn of(body: Body<'_>, plan: &BodyPlan) -> Vec<RoundedCast> {
        let flow = BodyFlow::of(body);
        let words = ReadWords { body, sources: flow.sources };
        let mut casts: Vec<RoundedCast> = flow.rounded.iter().flat_map(|(write, reads)| words.digital(*write, reads, plan)).collect();
        let pins = AnalogPins::of(plan);
        for value in flow.rounded_in_analog(body) {
            for (place, read) in words.analog(&value, &pins) {
                if !casts.iter().any(|cast| cast.place == place) {
                    casts.push(RoundedCast { place, read, written: value.written.clone() });
                }
            }
        }
        casts
    }
}

/// A commit of a reaction that no call delays: it has no `after`, so it lands in the instant it is made in. No shape says it, and a run
/// with gradients ends the doubt over a net by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImmediateCommit {
    /// The reaction's index in the shape.
    pub reaction: u32,
    /// The position of the commit among the reaction's commit sites.
    pub write: u32,
}

impl ImmediateCommit {
    /// Every such commit of `body`.
    pub fn of(body: Body<'_>) -> Vec<ImmediateCommit> {
        let reactions = 0..body.reactions().len() as u32;
        reactions.flat_map(|reaction| ImmediateCommit::of_reaction(body, reaction)).collect()
    }

    /// Those of the reaction at `reaction`. A record is a commit site too, and is never delayed.
    fn of_reaction(body: Body<'_>, reaction: u32) -> Vec<ImmediateCommit> {
        let delays = body.reaction_statements(reaction).into_iter().filter_map(|id| match body.ir().statement(id) {
            Statement::Commit { after, .. } => Some(after.is_some()),
            Statement::Emit { .. } => Some(false),
            _ => None,
        });
        (0u32..).zip(delays).filter(|(_, delayed)| !delayed).map(|(write, _)| ImmediateCommit { reaction, write }).collect()
    }
}

/// The reads of the analog functions of a shape.
struct AnalogPins {
    /// Each read of a carrier with the row of its pin.
    reads: BTreeSet<(PlanSource, u32)>,
    /// Each write of a function with each read the function declares a partial against.
    declared: Vec<(PlanTarget, PlanSource)>,
}

impl AnalogPins {
    /// Those of the shape of `plan`.
    fn of(plan: &BodyPlan) -> AnalogPins {
        let is_analog = |mode: PlanMode| matches!(mode, PlanMode::Limit(_) | PlanMode::Terms | PlanMode::Cross(_)) || mode.history().is_some_and(|(_, function)| function.is_kernel());
        let functions = plan.functions().iter().zip(plan.shape().functions.iter()).filter(|(function, _)| is_analog(function.mode));
        let reads = functions.flat_map(|(function, shape)| function.reads.iter().copied().zip(shape.reads.iter().map(|read| read.index)));
        let declared = plan.functions().iter().filter(|function| is_analog(function.mode)).flat_map(|function| {
            let against: BTreeSet<PlanSource> = function.read_partials.iter().map(|partial| function.reads[partial.read]).collect();
            function.writes.iter().flat_map(move |write| against.clone().into_iter().map(move |read| (*write, read)))
        });
        AnalogPins { reads: reads.filter(|(source, _)| ReadWords::is_carrier(*source)).collect(), declared: declared.collect() }
    }

    /// Whether the run takes the derivative of `target` by `source` from a tangent, which passes a cast.
    fn follows(&self, target: Option<PlanTarget>, source: PlanSource) -> bool {
        target.is_some_and(|target| self.declared.contains(&(target, source)))
    }
}

/// The function or the reaction of a shape that computes a value.
struct CastCall<'p> {
    /// Whether it is a reaction.
    is_reaction: bool,
    /// Its index in the shape.
    index: u32,
    /// What it reads.
    reads: &'p [PlanSource],
    /// The position of the value among what it writes.
    write: u32,
    /// Whether the value is the delay of that write.
    delay: bool,
}

impl<'p> CastCall<'p> {
    /// What computes `write` in the shape of `plan`; `None` for a value of the analog side.
    fn of(write: RoundedValue, plan: &'p BodyPlan) -> Option<CastCall<'p>> {
        match write {
            RoundedValue::Commit { reaction, statement, delay } => Self::reaction(plan, ReactionMode::Reaction(reaction), statement, delay),
            RoundedValue::DriveAfter(index) => Self::reaction(plan, ReactionMode::Delayed(index), 0, true),
            RoundedValue::At(index) => Self::reaction(plan, ReactionMode::Arm(index), 0, true),
            RoundedValue::Drive(index) => {
                let index = plan.functions().iter().position(|function| function.mode == PlanMode::Drive(index))?;
                Some(CastCall { is_reaction: false, index: index as u32, reads: &plan.functions()[index].reads, write: 0, delay: false })
            }
            RoundedValue::Kernel(_) | RoundedValue::Observable(_) => None,
        }
    }

    /// The reaction of `plan` that runs `mode`, and its write at `write`.
    fn reaction(plan: &'p BodyPlan, mode: ReactionMode, write: u32, delay: bool) -> Option<CastCall<'p>> {
        let index = plan.reactions().iter().position(|reaction| reaction.mode == mode)?;
        Some(CastCall { is_reaction: true, index: index as u32, reads: &plan.reactions()[index].reads, write, delay })
    }

    /// The place of its read at `read`.
    fn place(&self, read: u32) -> CastPlace {
        let (index, write) = (self.index, self.write);
        if self.is_reaction { CastPlace::Reaction { reaction: index, read, write, delay: self.delay } } else { CastPlace::Function { function: index, read, write } }
    }
}

/// The reads of a body by their numbers, in words.
#[derive(Clone, Copy)]
struct ReadWords<'a> {
    /// The body.
    body: Body<'a>,
    /// The number of each read.
    sources: SourceTable,
}

impl ReadWords<'_> {
    /// The reads `rounded` on their way to `write`, a value that no analog function computes.
    fn digital(self, write: RoundedValue, rounded: &SourceBits, plan: &BodyPlan) -> Vec<RoundedCast> {
        let written = write.words(self.body);
        if let RoundedValue::Observable(index) = write {
            return vec![RoundedCast { place: CastPlace::Variable(RoundedValue::observable(self.body, index)), read: "a value it reads".to_string(), written }];
        }
        let Some(call) = CastCall::of(write, plan) else { return Vec::new() };
        let follows = |source: &PlanSource| self.number(*source).is_some_and(|number| rounded.contains(number));
        let reads = (0u32..).zip(call.reads).filter(|(_, source)| follows(source));
        reads.map(|(position, source)| RoundedCast { place: call.place(position), read: self.words(*source), written: written.clone() }).collect()
    }

    /// The places of the reads rounded on their way to `value` that no tangent follows, but the params, each with its words.
    fn analog(self, value: &RoundedAnalog, pins: &AnalogPins) -> Vec<(CastPlace, String)> {
        let follows = |source: PlanSource| self.number(source).is_some_and(|number| value.rounded.contains(number)) && !pins.follows(value.target, source);
        let mut places: Vec<(CastPlace, String)> = pins.reads.iter().filter(|(source, _)| follows(*source)).map(|(source, pin)| (CastPlace::Pin(*pin), self.words(*source))).collect();
        if follows(PlanSource::Time) {
            places.push((CastPlace::Time, self.words(PlanSource::Time)));
        }
        // the Jacobian holds the tangent by an unknown
        if value.not_carried.holds_from(self.sources.node(0)) {
            places.push((CastPlace::Probes, self.words(PlanSource::Node(0))));
        }
        places
    }

    /// Whether `source` is the value of a carrier, as a whole, in part, or as others drive it.
    fn is_carrier(source: PlanSource) -> bool {
        matches!(source, PlanSource::Carrier(_) | PlanSource::CarrierPrevious(_) | PlanSource::Others(_) | PlanSource::Whole(_) | PlanSource::Element(..))
    }

    /// The number of the read `source`; `None` for one that has no derivative.
    fn number(self, source: PlanSource) -> Option<usize> {
        let sources = self.sources;
        match source {
            PlanSource::Param(param) | PlanSource::ParamPrevious(param) => Some(sources.index(MovingRead::Param(param))),
            PlanSource::Carrier(carrier) | PlanSource::CarrierPrevious(carrier) => Some(sources.index(MovingRead::Carrier(carrier))),
            PlanSource::Others(carrier) | PlanSource::Whole(carrier) | PlanSource::Element(carrier, ..) => Some(sources.element(carrier)),
            PlanSource::Time => Some(sources.index(MovingRead::Time)),
            PlanSource::Node(node) => Some(sources.node(node)),
            source if source.is_differentiable() => Some(sources.site()),
            _ => None,
        }
    }

    /// The read `source` in words.
    fn words(self, source: PlanSource) -> String {
        match source {
            PlanSource::Param(param) | PlanSource::ParamPrevious(param) => format!("param `{}`", self.body.params().get(param as usize).map_or("", |param| param.name.as_str())),
            PlanSource::Carrier(carrier) | PlanSource::CarrierPrevious(carrier) | PlanSource::Whole(carrier) => format!("carrier `{}`", RoundedValue::carrier(self.body, carrier)),
            PlanSource::Element(carrier, ..) => format!("an element of `{}`", RoundedValue::carrier(self.body, carrier)),
            PlanSource::Others(carrier) => format!("what others drive of `{}`", RoundedValue::carrier(self.body, carrier)),
            PlanSource::Time => "the time".to_string(),
            _ => "a potential, a flow or the output of a site".to_string(),
        }
    }
}
