//! [`GradientPartials`]: the partials the functions of one body declare against the reads of a request (ABI §7.4).

use std::collections::BTreeSet;

use piperine_abi::raw::leaf;
use piperine_ir::{Body, HistoryRole, HistorySite, HistorySiteId, ValueType};

use super::body::{BodyFlow, MovingRead, ReadReach};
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
            // a read declared against one write counts as one that moves no other: where a write loses it, none is declared, and the run
            // takes the derivative from a difference
            if plan.writes.iter().any(|write| self.flow.reach(*write, moving) == ReadReach::Lost) {
                continue;
            }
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
    pub(super) fn targets(body: Body<'_>) -> Vec<(String, PlanTarget)> {
        let numbered = |count: usize, name: fn(u32) -> String, target: fn(u32) -> PlanTarget| (0..count as u32).map(move |k| (name(k), target(k)));
        numbered(body.branches().len(), |b| format!("the contributions of branch {b}"), |b| PlanTarget::Term(PlanTerm::Flow(b)))
            .chain(numbered(body.branches().len(), |b| format!("the `ddt` contributions of branch {b}"), |b| PlanTarget::Term(PlanTerm::Charge(b))))
            .chain(numbered(body.limits().len(), |k| format!("the input of limit {k}"), PlanTarget::Proposed))
            .chain(body.history_sites().iter().flat_map(|(id, site)| Self::history_targets(id, site)))
            .chain(numbered(body.events().len(), |k| format!("the crossing of event {k}"), PlanTarget::Watch))
            .collect()
    }

    /// The writes of the history site `id` a partial can be against, with their names: its input, and the time of a delay.
    fn history_targets(id: HistorySiteId, site: &HistorySite) -> impl Iterator<Item = (String, PlanTarget)> {
        let name = move |role: HistoryRole| format!("the {} of {} {}", role.name(), id.operator.name(), id.index);
        let time = site.argument(HistoryRole::Time).map(|_| (name(HistoryRole::Time), PlanTarget::HistoryArgument(id, HistoryRole::Time)));
        std::iter::once((name(HistoryRole::Input), PlanTarget::Term(PlanTerm::History(id)))).chain(time)
    }

    /// The first param of the request whose tangent is lost on its way to a write or to a kernel, and that value, in words. Whether a
    /// carrier or the time moves is known in the run alone, which loses the derivative there; a param asked for moves.
    fn lost(&self) -> Option<String> {
        if self.reads.params.is_empty() {
            return None;
        }
        let rounded = self.flow.rounded_in_analog(self.body).into_iter().map(|value| (value.written, value.not_carried, "a cast to `f16`, `f32` or `f128`"));
        let targets = Self::targets(self.body).into_iter().filter_map(|(name, target)| Some((name, self.flow.value(target)?.lost.clone())));
        let other = targets.map(|(name, reads)| (name, reads, "the bits of a float or the value before its last change (`prev()`)"));
        rounded.chain(other).find_map(|(name, reads, way)| {
            let param = self.reads.params.iter().find(|param| reads.contains(self.flow.sources.index(MovingRead::Param(**param))))?;
            let (read, _) = self.described(MovingRead::Param(*param));
            Some(format!("{read} reaches {name} through {way}, which carries no derivative"))
        })
    }
}
