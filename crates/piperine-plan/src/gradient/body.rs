//! [`BodyFlow`]: what each value a body writes follows, target by target, and what reaches any real value of it at all.

use std::collections::BTreeMap;

use piperine_ir::{Body, Statement};

use super::ParamWay;
use super::flow::{ReadFlow, SourceBits};
use super::partials::GradientPartials;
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
    /// Each value a run differences, for want of a partial, that some read reaches through a cast to a float of another width, with those
    /// reads.
    pub(super) rounded: BTreeMap<RoundedValue, SourceBits>,
    /// The reads that stand in one expression with a probe, whatever becomes of its value.
    pub(super) beside_a_probe: SourceBits,
}

/// A value of a body whose derivative a run takes from a difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum RoundedValue {
    /// A commit or a record of a reaction.
    Commit {
        /// The reaction's index in the body.
        reaction: u32,
        /// The position among the commits and records of the reaction.
        statement: u32,
        /// Whether it is the delay of the commit, and not what it writes.
        delay: bool,
    },
    /// The value of the definition at this index.
    Drive(u32),
    /// The delay of the definition at this index.
    DriveAfter(u32),
    /// The time of the event at this index.
    At(u32),
    /// The kernel of the convolution site at this index.
    Kernel(u32),
    /// The operating-point variable at this index.
    Observable(u32),
}

/// A value an analog function writes, with the reads a cast to a float of another width rounds on their way to it.
#[derive(Clone, Debug)]
pub(super) struct RoundedAnalog {
    /// The value, in words.
    pub(super) written: String,
    /// The write it is; `None` for the kernel of a convolution, whose functions declare no partial.
    pub(super) target: Option<PlanTarget>,
    /// The reads.
    pub(super) rounded: SourceBits,
    /// Those of them whose tangent does not reach the value either.
    pub(super) not_carried: SourceBits,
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
    /// What the reads of `body` reach.
    pub(super) fn of(body: Body<'_>) -> BodyFlow {
        FlowWalk::of(body)
    }

    /// What `target`, a write of `terms`, of a limit or of a crossing, follows; `None` for a write no partial is against.
    pub(super) fn value(&self, target: PlanTarget) -> Option<&ReadFlow> {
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

    /// How param `param` reaches what the body writes; an initial value is no write of the code, and is not told here.
    pub(super) fn way(&self, param: u32) -> ParamWay {
        let index = param as usize;
        ParamWay { reaches: self.written.carried.contains(index) || self.written.lost.contains(index) || self.beside_a_probe.contains(index), selects: self.written.selecting.contains(index), starts: false }
    }

    /// The values the analog functions of `body` write, the kernels of its convolutions included, each with the reads a cast rounds on
    /// their way to it.
    pub(super) fn rounded_in_analog(&self, body: Body<'_>) -> Vec<RoundedAnalog> {
        let targets = GradientPartials::targets(body).into_iter().filter_map(|(written, target)| {
            let value = self.value(target)?;
            Some(RoundedAnalog { written, target: Some(target), rounded: value.rounded.clone(), not_carried: value.rounded.common(&value.lost) })
        });
        let kernels = self.rounded.iter().filter(|(write, _)| matches!(write, RoundedValue::Kernel(_)));
        targets.chain(kernels.map(|(write, reads)| RoundedAnalog { written: write.words(body), target: None, rounded: reads.clone(), not_carried: reads.clone() })).collect()
    }
}

impl RoundedValue {
    /// The value in words, `body` being the body that writes it.
    pub(super) fn words(self, body: Body<'_>) -> String {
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
    pub(super) fn carrier(body: Body<'_>, index: u32) -> String {
        body.carriers().get(index as usize).map(|carrier| carrier.name.clone()).unwrap_or_default()
    }

    /// The name of the operating-point variable at `index`.
    pub(super) fn observable(body: Body<'_>, index: u32) -> String {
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
