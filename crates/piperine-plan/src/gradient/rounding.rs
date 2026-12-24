//! [`RoundedRead`]: the reads a reaction or a definition of a body follows through a cast to `f16`, `f32` or `f128`, by their place in
//! the shape. A run takes the derivative of such a code from a difference, which reads the rounding in place of the slope, so it loses
//! the derivative by name where one of these reads moves (LRM §23.3, design D51).

use std::collections::BTreeSet;

use piperine_ir::Body;

use super::body::{BodyFlow, MovingRead, RoundedWrite};
use super::walk::SourceTable;
use crate::digital::ReactionMode;
use crate::plan::{BodyPlan, PlanMode, PlanSource};

/// The function or the reaction of a shape that rounds a read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoundingCall {
    /// The function at this index of the shape.
    Function(u32),
    /// The reaction at this index of the shape.
    Reaction(u32),
}

/// One read that reaches one write of a call through a cast to a float of another width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RoundedRead {
    /// The function or the reaction.
    pub call: RoundingCall,
    /// The position of the write among the writes of the function, or of the commit among the commit sites of the reaction.
    pub write: u32,
    /// The position of the read among those of the call.
    pub read: u32,
    /// Whether it reaches the delay of the commit, and not what it writes; never of a function.
    pub delay: bool,
}

impl RoundedRead {
    /// Every rounded read of the digital side of `body`, whose shape is `plan`'s, in order.
    pub fn of_digital(body: Body<'_>, plan: &BodyPlan) -> Vec<RoundedRead> {
        let flow = BodyFlow::of(body);
        let mut marks = BTreeSet::new();
        for (write, rounded) in &flow.rounded {
            let Some((call, position, delay)) = Self::place(*write, plan) else { continue };
            let reads = match call {
                RoundingCall::Function(function) => &plan.functions()[function as usize].reads,
                RoundingCall::Reaction(reaction) => &plan.reactions()[reaction as usize].reads,
            };
            let follows = |source: &PlanSource| Self::number(*source, flow.sources).is_some_and(|number| rounded.contains(number));
            marks.extend((0u32..).zip(reads).filter(|(_, source)| follows(source)).map(|(read, _)| RoundedRead { call, write: position, read, delay }));
        }
        marks.into_iter().collect()
    }

    /// The operating-point variables of `body` that follow some read through such a cast, by index in `Body::observables`. A run takes
    /// their derivatives from a difference too.
    pub fn observables(body: Body<'_>) -> BTreeSet<u32> {
        let rounded = BodyFlow::of(body).rounded;
        rounded.into_keys().filter_map(|write| if let RoundedWrite::Observable(index) = write { Some(index) } else { None }).collect()
    }

    /// Where `write` is in the shape of `plan`: the call, the position in it, and whether it is a delay. `None` for a value of the analog
    /// side.
    fn place(write: RoundedWrite, plan: &BodyPlan) -> Option<(RoundingCall, u32, bool)> {
        let function = |mode: PlanMode| plan.functions().iter().position(|function| function.mode == mode).map(|index| RoundingCall::Function(index as u32));
        let reaction = |mode: ReactionMode| plan.reactions().iter().position(|reaction| reaction.mode == mode).map(|index| RoundingCall::Reaction(index as u32));
        match write {
            RoundedWrite::Commit { reaction: index, statement, delay } => Some((reaction(ReactionMode::Reaction(index))?, statement, delay)),
            RoundedWrite::Drive(index) => Some((function(PlanMode::Drive(index))?, 0, false)),
            RoundedWrite::DriveAfter(index) => Some((reaction(ReactionMode::Delayed(index))?, 0, true)),
            RoundedWrite::At(index) => Some((reaction(ReactionMode::Arm(index))?, 0, true)),
            RoundedWrite::Kernel(_) | RoundedWrite::Observable(_) => None,
        }
    }

    /// The number the walk gives the read `source`; `None` for one that has no derivative.
    fn number(source: PlanSource, sources: SourceTable) -> Option<usize> {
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
}
