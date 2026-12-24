//! [`BodyFlow`]: what each value a body writes follows, target by target, and what reaches any real value of it at all.

use piperine_ir::Body;

use super::flow::{ReadFlow, SourceBits};
use super::walk::{FlowWalk, SourceTable};
use crate::plan::{PlanTarget, PlanTerm};

/// What the reads of one body reach.
#[derive(Clone, Debug, Default)]
pub(super) struct BodyFlow {
    /// The number of each read in the sets.
    pub(super) sources: SourceTable,
    /// Per branch, the sum of its direct addends.
    pub(super) flows: Vec<ReadFlow>,
    /// Per branch, the sum of its `ddt` addends.
    pub(super) charges: Vec<ReadFlow>,
    /// Per `limit` site, its input.
    pub(super) limits: Vec<ReadFlow>,
    /// Per derivative site, its state.
    pub(super) derivatives: Vec<ReadFlow>,
    /// Per delay site, its input.
    pub(super) delays: Vec<ReadFlow>,
    /// Per delay site, its delay, `min(td, max)`.
    pub(super) delay_times: Vec<ReadFlow>,
    /// Per convolution site, its input.
    pub(super) convolutions: Vec<ReadFlow>,
    /// Per last-accepted site, its input.
    pub(super) last_accepted: Vec<ReadFlow>,
    /// Per event, the crossed expression; nothing for an event that is no `cross`.
    pub(super) crossings: Vec<ReadFlow>,
    /// Everything that reaches a contribution, a commit, a definition, a record or the time of an event.
    pub(super) written: ReadFlow,
    /// Each value differenced by a run, not the write of a partial, that some read reaches through a cast to a float of another width, by its
    /// name in words, with those reads.
    pub(super) rounded: Vec<(String, SourceBits)>,
    /// The reads that stand in one expression with a probe, whatever becomes of its value.
    pub(super) beside_a_probe: SourceBits,
}

/// A read of a body that a partial can be against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MovingRead {
    /// The param at this index.
    Param(u32),
    /// The carrier at this index.
    Carrier(u32),
    /// The time.
    Time,
}

/// How a read reaches a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReadReach {
    /// Its tangent reaches the value.
    Carried,
    /// It moves the value and its tangent is lost on the way ([`ReadFlow::lost`]).
    Lost,
    /// It does not move the value.
    Still,
}

impl BodyFlow {
    /// The first value of `body` that a read in `moving` reaches through a cast to a float of another width, by its name, with the place of
    /// the read in `moving`: the write of a partial, or a value a run differences.
    pub(super) fn first_rounded(&self, targets: &[(String, PlanTarget)], moving: &[usize]) -> Option<(String, usize)> {
        let reached = |rounded: &SourceBits| moving.iter().position(|read| rounded.contains(*read));
        let written = targets.iter().filter_map(|(name, target)| Some((name, &self.value(*target)?.rounded)));
        let differenced = self.rounded.iter().map(|(name, rounded)| (name, rounded));
        written.chain(differenced).find_map(|(name, rounded)| Some((name.clone(), reached(rounded)?)))
    }

    /// What the reads of `body` reach.
    pub(super) fn of(body: Body<'_>) -> BodyFlow {
        FlowWalk::of(body)
    }

    /// What `target`, a write of `terms`, of a limit or of a crossing, follows; `None` for a write no partial is against.
    fn value(&self, target: PlanTarget) -> Option<&ReadFlow> {
        let (list, at) = match target {
            PlanTarget::Term(PlanTerm::Flow(b) | PlanTerm::Eq(b)) => (&self.flows, b),
            PlanTarget::Term(PlanTerm::Charge(b)) => (&self.charges, b),
            PlanTarget::Term(PlanTerm::DerivativeState(k)) => (&self.derivatives, k),
            PlanTarget::Term(PlanTerm::DelayHistory(k)) => (&self.delays, k),
            PlanTarget::Term(PlanTerm::ConvolutionHistory(k)) => (&self.convolutions, k),
            PlanTarget::Term(PlanTerm::LastAcceptedHistory(k)) => (&self.last_accepted, k),
            PlanTarget::DelayTime(k) => (&self.delay_times, k),
            PlanTarget::Proposed(k) => (&self.limits, k),
            PlanTarget::Watch(k) => (&self.crossings, k),
            _ => return None,
        };
        list.get(at as usize)
    }

    /// How `read` reaches the write `target`.
    pub(super) fn reach(&self, target: PlanTarget, read: MovingRead) -> ReadReach {
        let Some(value) = self.value(target) else { return ReadReach::Still };
        let index = self.sources.index(read);
        if value.lost.contains(index) {
            ReadReach::Lost
        } else if value.carried.contains(index) {
            ReadReach::Carried
        } else {
            ReadReach::Still
        }
    }

    /// Every read, in whatever way, of the terms, the limits' inputs and the crossings of the body.
    pub(super) fn read_by_an_analog_function(&self) -> SourceBits {
        let mut all = SourceBits::default();
        let lists = [&self.flows, &self.charges, &self.limits, &self.derivatives, &self.delays, &self.delay_times, &self.convolutions, &self.last_accepted, &self.crossings];
        for value in lists.into_iter().flatten() {
            all.join(&value.all());
        }
        all
    }
}
