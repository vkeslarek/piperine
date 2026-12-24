//! [`RoundedCast`]: where the code of a body rounds a real it reads to an `f16`, an `f32` or an `f128` on the way to what it writes. No
//! derivative passes there: a difference of the code reads the rounding in place of the slope, and a tangent stops at the cast. A run is
//! told of each, and loses the derivative by name where what is read moves (LRM §23.3, designs D58 and D59).

use std::collections::BTreeSet;

use piperine_ir::{Body, Ir, Statement};

use super::body::{BodyFlow, MovingRead, RoundedValue};
use super::flow::SourceBits;
use super::partials::GradientPartials;
use super::walk::{FlowWalk, SourceTable};
use crate::derive::DeriveBinding;
use crate::digital::ReactionMode;
use crate::plan::{BodyPlan, PlanMode, PlanSource};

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
    /// Every such read of `body`, whose shape is `plan`'s, each place once. The params an analog function rounds are not here: a request
    /// for one is refused by [`BodyPlan::differentiated`].
    pub fn of(body: Body<'_>, plan: &BodyPlan) -> Vec<RoundedCast> {
        let flow = BodyFlow::of(body);
        let words = ReadWords { body, sources: flow.sources };
        let mut casts: Vec<RoundedCast> = flow.rounded.iter().flat_map(|(write, reads)| words.digital(*write, reads, plan)).collect();
        let pins = AnalogPins::of(plan);
        for (written, reads) in flow.rounded_in_analog(body) {
            for (place, read) in words.analog(reads, &pins) {
                if !casts.iter().any(|cast| cast.place == place) {
                    casts.push(RoundedCast { place, read, written: written.clone() });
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

impl BodyFlow {
    /// The values the analog functions of `body` write, the kernels of its convolutions included, each in words and with the reads a cast
    /// rounds on their way to it.
    pub(super) fn rounded_in_analog(&self, body: Body<'_>) -> Vec<(String, &SourceBits)> {
        let targets = GradientPartials::targets(body).into_iter().filter_map(|(name, target)| Some((name, &self.value(target)?.rounded)));
        let kernels = self.rounded.iter().filter(|(write, _)| matches!(write, RoundedValue::Kernel(_))).map(|(write, reads)| (write.words(body), reads));
        targets.chain(kernels).collect()
    }
}

impl RoundedValue {
    /// The value in words, `body` being the body that writes it.
    fn words(self, body: Body<'_>) -> String {
        let defined = |index: u32| body.drives().get(index as usize).map_or_else(String::new, |drive| Self::carrier(body, drive.carrier));
        match self {
            RoundedValue::Commit { reaction, statement, delay: false } => Self::commit(body, reaction, statement),
            RoundedValue::Commit { reaction, statement, delay: true } => format!("the delay of {}", Self::commit(body, reaction, statement)),
            RoundedValue::Drive(index) => format!("the definition of `{}`", defined(index)),
            RoundedValue::DriveAfter(index) => format!("the delay of the definition of `{}`", defined(index)),
            RoundedValue::At(index) => format!("the time of event {index}"),
            RoundedValue::Kernel(index) => format!("the kernel of convolution {index}"),
            RoundedValue::Observable(index) => format!("the value `{}`", Self::observable(body, index)),
        }
    }

    /// The name of the carrier at `index`.
    fn carrier(body: Body<'_>, index: u32) -> String {
        body.carriers().get(index as usize).map(|carrier| carrier.name.clone()).unwrap_or_default()
    }

    /// The name of the operating-point variable at `index`.
    fn observable(body: Body<'_>, index: u32) -> String {
        body.observables().get(index as usize).map(|observable| observable.name.clone()).unwrap_or_default()
    }

    /// The commit or the record at `position` among those of the reaction at `reaction`.
    fn commit(body: Body<'_>, reaction: u32, position: u32) -> String {
        let written = body.reaction_statements(reaction).into_iter().filter_map(|id| match body.ir().statement(id) {
            Statement::Commit { carrier, .. } => Some(format!("the commit to `{}`", Self::carrier(body, *carrier))),
            Statement::Emit { stream, .. } => Some(format!("the record `{}`", body.streams().get(*stream as usize).map_or("", |stream| stream.name.as_str()))),
            _ => None,
        });
        written.into_iter().nth(position as usize).unwrap_or_else(|| format!("commit {position} of reaction {reaction}"))
    }
}

/// The discrete pins the analog functions of a shape read a carrier from.
struct AnalogPins {
    /// Each read with the row of its pin.
    reads: BTreeSet<(PlanSource, u32)>,
}

impl AnalogPins {
    /// Those of the shape of `plan`.
    fn of(plan: &BodyPlan) -> AnalogPins {
        let is_analog = |mode: PlanMode| matches!(mode, PlanMode::Limit(_) | PlanMode::Terms | PlanMode::Cross(_) | PlanMode::ConvolutionKernel(_));
        let functions = plan.functions().iter().zip(plan.shape().functions.iter()).filter(|(function, _)| is_analog(function.mode));
        let reads = functions.flat_map(|(function, shape)| function.reads.iter().copied().zip(shape.reads.iter().map(|read| read.index)));
        AnalogPins { reads: reads.filter(|(source, _)| ReadWords::is_carrier(*source)).collect() }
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

    /// The places of the reads `rounded` on their way to a value of an analog function, but the params, each with its words.
    fn analog(self, rounded: &SourceBits, pins: &AnalogPins) -> Vec<(CastPlace, String)> {
        let follows = |source: PlanSource| self.number(source).is_some_and(|number| rounded.contains(number));
        let mut places: Vec<(CastPlace, String)> = pins.reads.iter().filter(|(source, _)| follows(*source)).map(|(source, pin)| (CastPlace::Pin(*pin), self.words(*source))).collect();
        if rounded.contains(self.sources.index(MovingRead::Time)) {
            places.push((CastPlace::Time, self.words(PlanSource::Time)));
        }
        if rounded.holds_from(self.sources.node(0)) {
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

impl DeriveBinding {
    /// Whether the param it gives follows `param` of its parent through a cast to `f16`, `f32` or `f128`: a difference of the function that
    /// computes it reads the rounding, 0 for a small move.
    pub fn rounds(&self, ir: &Ir, param: &str) -> bool {
        let Some(parent) = ir.instance_at(&self.parent).map(|instance| instance.body()) else { return false };
        let index = parent.params().iter().position(|held| held.name == param);
        index.is_some_and(|index| FlowWalk::of_expression(parent, self.expression).rounded.contains(index))
    }
}
