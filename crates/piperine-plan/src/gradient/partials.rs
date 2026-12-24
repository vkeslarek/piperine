//! [`GradientPartials`]: the partials the functions of one body declare against the reads of a request (ABI §7.4), and
//! [`RoundedReads`], which refuses a body whose derivatives a cast makes wrong.

use std::collections::BTreeSet;

use piperine_abi::raw::leaf;
use piperine_ir::{Body, ValueType};

use super::body::{BodyFlow, MovingRead, ReadReach};
use super::kinds::TypeKinds;
use super::BodyGradientReads;
use crate::error::PlanError;
use crate::pin::PinLayout;
use crate::plan::{FunctionPlan, PlanSource, PlanTarget, PlanTerm, ReadPartial};

/// The partials of a body against the reads of a request; none for the empty one.
pub(crate) struct GradientPartials<'a> {
    body: Body<'a>,
    reads: &'a BodyGradientReads,
    /// What each write follows; nothing for the empty request, whose body is not walked.
    flow: BodyFlow,
}

impl<'a> GradientPartials<'a> {
    /// The partials of `body` against `reads`, or the refusal of a read that moves a value which cannot say by how much.
    pub(crate) fn of(body: Body<'a>, reads: &'a BodyGradientReads) -> Result<GradientPartials<'a>, PlanError> {
        let flow = if reads.is_empty() { BodyFlow::default() } else { BodyFlow::of(body) };
        let partials = GradientPartials { body, reads, flow };
        match partials.lost() {
            Some(detail) => Err(PlanError::without_gradient(body.name(), detail)),
            None => Ok(partials),
        }
    }

    /// Adds to `plan` one partial for each real of a wanted read and each write its tangent reaches, by read, then by byte, then
    /// by write.
    pub(crate) fn declare(&self, plan: &mut FunctionPlan) {
        for (read, source) in plan.reads.iter().enumerate() {
            let Some(moving) = self.wanted(*source) else { continue };
            let reached: Vec<usize> = (0..plan.writes.len()).filter(|write| self.flow.reach(plan.writes[*write], moving) == ReadReach::Carried).collect();
            if reached.is_empty() {
                continue;
            }
            for byte in self.reals(moving) {
                plan.read_partials.extend(reached.iter().map(|write| ReadPartial { write: *write, read, byte }));
            }
        }
    }

    /// The read `source` names, when the request wants it.
    fn wanted(&self, source: PlanSource) -> Option<MovingRead> {
        match source {
            PlanSource::Param(param) => self.reads.params.contains(&param).then_some(MovingRead::Param(param)),
            PlanSource::Carrier(carrier) => self.reads.carriers.contains(&carrier).then_some(MovingRead::Carrier(carrier)),
            PlanSource::Time => self.reads.time.then_some(MovingRead::Time),
            _ => None,
        }
    }

    /// The name and the type of `read`; the time is an `f64`.
    fn described(&self, read: MovingRead) -> (String, &'a ValueType) {
        match read {
            MovingRead::Param(param) => {
                let param = &self.body.params()[param as usize];
                (format!("param `{}`", param.name), &param.value_type)
            }
            MovingRead::Carrier(carrier) => {
                let carrier = &self.body.carriers()[carrier as usize];
                (format!("carrier `{}`", carrier.name), &carrier.value_type)
            }
            MovingRead::Time => ("the time".to_string(), &ValueType::F64),
        }
    }

    /// The byte at which each `f64` of the value of `read` starts in its pin, in order. The variants of an enum share bytes.
    fn reals(&self, read: MovingRead) -> BTreeSet<u32> {
        let layout = PinLayout::in_ir(self.body.ir(), self.described(read).1);
        let fields = layout.as_ref().map(PinLayout::fields).unwrap_or_default();
        fields.iter().filter(|field| field.leaf == leaf::F64).flat_map(|field| (0..field.count).map(|element| field.offset + 8 * element)).collect()
    }

    /// Every write of `body` a partial can be against, with its name.
    fn targets(body: Body<'_>) -> Vec<(String, PlanTarget)> {
        let numbered = |count: usize, name: fn(u32) -> String, target: fn(u32) -> PlanTarget| (0..count as u32).map(move |k| (name(k), target(k)));
        numbered(body.branches().len(), |b| format!("the contributions of branch {b}"), |b| PlanTarget::Term(PlanTerm::Flow(b)))
            .chain(numbered(body.branches().len(), |b| format!("the `ddt` contributions of branch {b}"), |b| PlanTarget::Term(PlanTerm::Charge(b))))
            .chain(numbered(body.limits().len(), |k| format!("the input of limit {k}"), PlanTarget::Proposed))
            .chain(numbered(body.derivatives().len(), |k| format!("the input of derivative {k}"), |k| PlanTarget::Term(PlanTerm::DerivativeState(k))))
            .chain(numbered(body.delays().len(), |k| format!("the input of delay {k}"), |k| PlanTarget::Term(PlanTerm::DelayHistory(k))))
            .chain(numbered(body.delays().len(), |k| format!("the time of delay {k}"), PlanTarget::DelayTime))
            .chain(numbered(body.convolutions().len(), |k| format!("the input of convolution {k}"), |k| PlanTarget::Term(PlanTerm::ConvolutionHistory(k))))
            .chain(numbered(body.last_accepted().len(), |k| format!("the input of last-accepted site {k}"), |k| PlanTarget::Term(PlanTerm::LastAcceptedHistory(k))))
            .chain(numbered(body.events().len(), |k| format!("the crossing of event {k}"), PlanTarget::Watch))
            .collect()
    }

    /// The first wanted read whose tangent is lost on its way to a write, and that write, in words.
    fn lost(&self) -> Option<String> {
        if self.reads.is_empty() {
            return None;
        }
        let params = self.reads.params.iter().map(|param| MovingRead::Param(*param));
        let carriers = self.reads.carriers.iter().map(|carrier| MovingRead::Carrier(*carrier));
        let wanted: Vec<MovingRead> = params.chain(carriers).chain(self.reads.time.then_some(MovingRead::Time)).collect();
        Self::targets(self.body).into_iter().find_map(|(name, target)| {
            let read = wanted.iter().find(|read| self.flow.reach(target, **read) == ReadReach::Lost)?;
            let (read, _) = self.described(*read);
            Some(format!("{read} reaches {name} through a value that carries no derivative: a cast to `f16`, `f32` or `f128`, the bits of a float, or the value before its last change (`prev()`)"))
        })
    }
}

/// What may move of the reads of one body in a run with gradients, to refuse a cast on its way (design D51).
///
/// A probe, an element of an array and all that a reaction reads have no partial, so the planner does not follow their derivative: the
/// run takes it from a difference, which reads the rounding of an `f16`, an `f32` or an `f128` in place of the slope.
pub(super) struct RoundedReads<'a> {
    /// The body.
    body: Body<'a>,
    /// What each write follows.
    flow: BodyFlow,
    /// The number of each read that may move, with its name.
    moving: Vec<(usize, String)>,
}

impl<'a> RoundedReads<'a> {
    /// The reads of `body` that may move in a run by its params `params`: these, each carrier that holds an `f64`, the time and
    /// every probe.
    pub(super) fn of(body: Body<'a>, params: &BTreeSet<u32>) -> RoundedReads<'a> {
        let flow = BodyFlow::of(body);
        let sources = flow.sources;
        let mut kinds = TypeKinds::of(body.ir());
        let mut moving: Vec<(usize, String)> = Vec::new();
        for (index, param) in (0u32..).zip(body.params()).filter(|(index, _)| params.contains(index)) {
            moving.push((sources.index(MovingRead::Param(index)), format!("param `{}`", param.name)));
        }
        for (index, carrier) in (0u32..).zip(body.carriers()) {
            if kinds.floats(&carrier.value_type).real {
                moving.push((sources.index(MovingRead::Carrier(index)), format!("carrier `{}`", carrier.name)));
            }
        }
        moving.push((sources.index(MovingRead::Time), "the time".to_string()));
        moving.push((sources.probe(), "a potential, a flow or the output of a site".to_string()));
        moving.push((sources.resolved(), "an element of an array of carriers or the drives of a net".to_string()));
        RoundedReads { body, flow, moving }
    }

    /// The refusal of the first value one of the reads reaches through a cast to another float; nothing when there is none.
    pub(super) fn refuse(&self) -> Result<(), PlanError> {
        let numbers: Vec<usize> = self.moving.iter().map(|(number, _)| *number).collect();
        let Some((name, read)) = self.flow.first_rounded(&GradientPartials::targets(self.body), &numbers) else { return Ok(()) };
        let detail = format!("{} reaches {name} through a cast to `f16`, `f32` or `f128`, which carries no derivative", self.moving[read].1);
        Err(PlanError::without_gradient(self.body.name(), detail))
    }
}
