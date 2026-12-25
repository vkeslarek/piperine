//! The difference of a reaction (LRM §23.3 rule 4a): it is called again, its real reads moved ahead and behind along their
//! tangents, and half the difference of the two lists of commits over the step is the derivative of what it committed and
//! of when it is due. ABI §8.5 makes a reaction a function of its reads, so the calls are free of effect; their lists reach
//! no queue, no observer and no log.

use std::collections::BTreeMap;

use crate::engine::EngineDigital;
use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::plan::DigitalPlan;
use crate::queue::Instant;
use crate::run::{InstantEnvironment, Job, MicrostepScratch, Planned};
use crate::store::Store;
use crate::tick::DigitalTick;

use super::commit::CommitTangents;
use super::difference::{CallDifference, CallOutput, CallPoint, CallTangents, MovedSource, OutputTangent, ReadScope};
use super::doubt::{Doubt, DoubtSpan, ImmediateStatement};
use super::lost::LostReach;
use super::rounding::RoundedCall;
use super::{CarrierTangents, RecordPlace, RecordTangent, RealTangent, TangentCause};

/// What the reactions of one microstep read beside the nets.
#[derive(Clone, Copy)]
pub(crate) struct ReactionReads<'r> {
    /// The values the analog side sampled.
    pub(crate) samples: &'r [f64],
    /// The ambient values.
    pub(crate) ambient: &'r InstantEnvironment,
    /// The microstep.
    pub(crate) at: Instant,
}

/// One reaction of a microstep, to call again.
struct ReactionPoint<'p> {
    /// The engine, whose nets are moved under a mark and put back.
    engine: &'p mut EngineDigital,
    /// The reaction.
    job: &'p Job,
    /// The `HORIZON` of its last call.
    horizon: DigitalTick,
    /// What it read beside the nets.
    reads: ReactionReads<'p>,
    /// The absolute tolerance of each sample ([`SampleTangents::tolerances`](super::SampleTangents)).
    tolerances: &'p [f64],
}

impl CallPoint for ReactionPoint<'_> {
    fn value(&self, source: MovedSource) -> f64 {
        match source {
            MovedSource::Net { place, previous } => self.engine.store.real(place, previous),
            MovedSource::Sample(sample) => self.reads.samples.get(sample as usize).copied().unwrap_or(0.0),
            MovedSource::Time => self.reads.ambient.time,
        }
    }

    fn tolerance(&self, source: MovedSource) -> f64 {
        match source {
            MovedSource::Sample(sample) => self.tolerances.get(sample as usize).copied().unwrap_or(0.0),
            MovedSource::Net { .. } | MovedSource::Time => 0.0,
        }
    }

    fn outputs(&mut self, moves: &[(MovedSource, f64)]) -> Option<Vec<CallOutput>> {
        let mut samples = self.reads.samples.to_vec();
        let mut ambient = *self.reads.ambient;
        let mark = self.engine.store.mark();
        for &(source, change) in moves {
            match source {
                MovedSource::Net { place, previous } => self.engine.store.displace(place, previous, change),
                MovedSource::Sample(sample) => samples.iter_mut().skip(sample as usize).take(1).for_each(|value| *value += change),
                MovedSource::Time => ambient.time += change,
            }
        }
        let made = self.engine.reaction_run(&samples, &ambient, self.reads.at).call_displaced(self.job, self.horizon);
        self.engine.store.rewind(&mark);
        self.engine.store.release(mark);
        made.map(|made| made.iter().map(CallOutput::of_commit).collect())
    }
}

impl CarrierTangents {
    /// Gives each commit the reactions of a microstep made, in `scratch`, its derivatives, and notes those of their records. `engine`
    /// is as the reactions read it, and is left so. What a reaction may have committed and did not is in doubt from here on.
    pub(crate) fn follow_reactions(&mut self, engine: &mut EngineDigital, scratch: &mut MicrostepScratch, reads: ReactionReads<'_>) -> Result<(), DigitalError> {
        let mut lost = Vec::new();
        let tolerances = self.samples().tolerances.clone();
        for (job, horizon, made) in scratch.calls_mut() {
            let base: Vec<CallOutput> = made.iter().map(CallOutput::of_commit).collect();
            let mut params = Vec::with_capacity(self.params());
            for param in 0..self.params() {
                let point = ReactionPoint { engine: &mut *engine, job, horizon, reads, tolerances: &tolerances };
                let call = self.of_reaction(param, &base, point)?;
                lost.extend(self.lost_by(&engine.plan, job, (base.as_slice(), &call), reads.at.0).map(|(cause, nets)| (param, cause, nets)));
                params.push(call.outputs);
            }
            self.note_records(job, made, &params);
            for (position, planned) in made.iter_mut().enumerate() {
                let outputs: Vec<&OutputTangent> = params.iter().map(|outputs| &outputs[position]).collect();
                planned.tangent = Some(Box::new(self.of_commit(job, planned, &outputs)));
            }
        }
        // after every reaction of the microstep has read the nets as they were
        for (param, cause, nets) in lost {
            self.lose(&engine.plan, param, cause, &nets);
        }
        Ok(())
    }

    /// What the call of `job` at tick `at`, which gave the commits `base` with the derivatives `call`, may have written at
    /// another moment or not at all, and why; `None` when it does the same after any small move of the param.
    fn lost_by(&self, plan: &DigitalPlan, job: &Job, (base, call): (&[CallOutput], &CallTangents), at: DigitalTick) -> Option<(TangentCause, BTreeMap<DigitalNetId, DoubtSpan>)> {
        let mut reach = LostReach::of(plan, self, at);
        if let Some(cause) = call.doubt {
            let made: Vec<DigitalNetId> = base.iter().filter_map(|output| output.net).collect();
            // what the settle phase commits lands at the next time point, and what follows from it is made there
            let span = if job.on_settle { DoubtSpan::Unknown } else { DoubtSpan::Through(at) };
            reach.reaction((job.instance, job.reaction), span, &made);
            return Some((cause, reach.nets()));
        }
        let jumping = || call.outputs.iter().zip(base).filter(|(output, _)| output.jumps_in_time);
        let RealTangent::Missing(cause) = jumping().next()?.0.after else { return None };
        jumping().filter_map(|(_, base)| base.net).for_each(|net| reach.net(net, DoubtSpan::Unknown));
        Some((cause, reach.nets()))
    }

    /// The derivatives with respect to param `param` of the commits `base` the reaction of `point` made. A reaction that may be called
    /// once only (`IRREVERSIBLE`) and reads what moves has none.
    fn of_reaction(&self, param: usize, base: &[CallOutput], mut point: ReactionPoint<'_>) -> Result<CallTangents, DigitalError> {
        let (job, plan, store) = (point.job, &point.engine.plan, &point.engine.store);
        let call = (job.instance, RoundedCall::Reaction(job.reaction as u32));
        let scope = ReadScope {
            plan,
            store,
            reals: &self.state.reals,
            held: &self.state.held[param],
            samples: self.state.samples.samples.get(param).map_or(&[], Vec::as_slice),
            time: self.state.instant[param],
            at: point.reads.at.0,
            changes: CallDifference::changes_of(call),
        };
        let reads = scope.of(job.instance, &plan.readings[job.instance].reactions[job.reaction].reads)?;
        let rounded = self.rounded_writes(call, base, &reads);
        let difference = CallDifference { reals: &self.state.reals, base, scale: self.state.samples.scales[param], call, rounded: &rounded, tick: plan.resolution.seconds_per_tick };
        if let Some(cause) = self.trigger_doubt(param, plan, store, job) {
            return Ok(difference.doubted(cause));
        }
        if job.irreversible && !reads.is_still() {
            return Ok(difference.doubted(TangentCause::CalledOnce { instance: job.instance as u32, reaction: job.reaction as u32 }));
        }
        difference.take(&reads, &mut point)
    }

    /// Why the reaction `job` may not run at all after a move of param `param`: every event that called it is in doubt.
    fn trigger_doubt(&self, param: usize, plan: &DigitalPlan, store: &Store, job: &Job) -> Option<TangentCause> {
        let pins = &plan.instances[job.instance].pins;
        let triggers = plan.readings[job.instance].reactions[job.reaction].on.iter().filter_map(|pin| pins[*pin].net());
        let mut causes = triggers.filter(|net| store.fired(*net)).map(|net| self.state.held[param].now.cause(net, None));
        let first = causes.next().flatten()?;
        causes.all(|cause| cause.is_some()).then_some(first)
    }

    /// Notes the derivatives `params`, by param, of the records among the commits `made` of `job`: one for each real, 0 included.
    fn note_records(&mut self, job: &Job, made: &[Planned], params: &[Vec<OutputTangent>]) {
        for (position, planned) in made.iter().enumerate().filter(|(_, planned)| planned.record.is_some()) {
            let earlier = made[..position].iter().filter(|other| other.record.is_some() && other.statement == planned.statement).count() as u32;
            let record = RecordPlace { instance: job.instance as u32, reaction: job.reaction as u32, statement: planned.statement, made: planned.made, earlier };
            for (param, outputs) in params.iter().enumerate() {
                let leaves = outputs[position].leaves.iter();
                self.records.extend(leaves.map(|(leaf, value)| RecordTangent { record, param, leaf: *leaf, value: *value }));
            }
        }
    }

    /// The derivatives of the commit `planned` of `job`, from those of what the call gave, by param. The reals of a record are noted
    /// apart: no net holds them.
    fn of_commit(&self, job: &Job, planned: &Planned, params: &[&OutputTangent]) -> CommitTangents {
        let times = (!planned.settle).then(|| params.iter().enumerate().map(|(param, output)| self.due_motion(param, job, planned, output)).collect());
        let mut tangents = CommitTangents::at(times);
        for (param, output) in params.iter().enumerate() {
            match self.commit_doubt(job, planned, output) {
                Some(doubt) => tangents.doubt(param, doubt),
                None if planned.record.is_none() => output.leaves.iter().for_each(|(leaf, tangent)| tangents.carry(param, *leaf, *tangent)),
                None => {}
            }
        }
        tangents
    }

    /// The doubt the commit `planned` of `job`, which moves as `output` says, leaves over its net.
    fn commit_doubt(&self, job: &Job, planned: &Planned, output: &OutputTangent) -> Option<Doubt> {
        let elsewhere = match output.after {
            _ if !output.certain => output.doubt,
            RealTangent::Missing(cause) if output.jumps_in_time || planned.settle => Some(cause),
            // held for the next time point as long as its delay is 0: any move of the delay makes it another commit
            RealTangent::Known(slope) if planned.settle && slope != 0.0 => Some(CarrierTangents::order_changes(job)),
            _ => None,
        };
        let Some(cause) = elsewhere else { return output.doubt.map(|cause| Doubt { cause, span: DoubtSpan::Replaced }) };
        let statement = ImmediateStatement { instance: job.instance as u32, reaction: job.reaction as u32, statement: planned.statement };
        Some(Doubt { cause, span: self.span_of(statement, planned.made.0) })
    }

    /// How the time the commit `planned` of `job` is due at moves with param `param` (LRM §23.3 rule 4d): as the instant and its delay
    /// do. One due in the same instant moves as the instant, and has no derivative when its delay moves at all.
    fn due_motion(&self, param: usize, job: &Job, planned: &Planned, output: &OutputTangent) -> RealTangent {
        let instant = self.state.instant[param];
        match planned.due {
            None => RealTangent::Known(0.0),
            Some((tick, _)) if tick == planned.made.0 => match output.after {
                RealTangent::Known(slope) if slope != 0.0 => RealTangent::Missing(CarrierTangents::order_changes(job)),
                RealTangent::Missing(_) if output.doubt.is_none() => output.after,
                _ => instant,
            },
            Some(_) => instant.plus(output.after),
        }
    }

    /// The cause of a commit of `job` that any move of a param puts before or after another.
    fn order_changes(job: &Job) -> TangentCause {
        TangentCause::OrderChanges { instance: job.instance as u32, reaction: job.reaction as u32 }
    }
}
