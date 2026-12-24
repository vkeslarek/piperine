//! The difference of a reaction (LRM §23.3 rule 4a): it is called twice more, its real reads moved forth and back along their
//! tangents, and half the difference of the two lists of commits over the step is the derivative of what it committed and
//! of when it is due. ABI §8.5 makes a reaction a function of its reads, so the calls are free of effect; their lists reach
//! no queue, no observer and no log.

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
use super::lost::LostReach;
use super::{CarrierTangents, RecordPlace, RecordTangent, Tangent, TangentCause};

/// The difference of one reaction at one instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactionDifference {
    /// Whether the two lists of the first step differed and this is the second, finer one.
    pub finer: bool,
}

impl ReactionDifference {
    /// The step of the difference, relative to the scale of the param. A step, not a tolerance: the truncation is of its square and the
    /// rounding of the unit in the last place over it.
    pub const STEP: f64 = 1e-6;

    /// How many times smaller the finer step is.
    pub const FINER: f64 = 100.0;

    /// How far a param of scale `scale` moves ([`SampleTangents::scales`](super::SampleTangents)).
    pub fn change(&self, scale: f64) -> f64 {
        let step = if self.finer { ReactionDifference::STEP / ReactionDifference::FINER } else { ReactionDifference::STEP };
        step * scale
    }
}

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
}

impl CallPoint for ReactionPoint<'_> {
    fn value(&self, source: MovedSource) -> f64 {
        match source {
            MovedSource::Net { place, previous } => self.engine.store.real(place, previous),
            MovedSource::Sample(sample) => self.reads.samples.get(sample as usize).copied().unwrap_or(0.0),
            MovedSource::Time => self.reads.ambient.time,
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

    fn net_name(&self, net: DigitalNetId) -> String {
        self.engine.net_name(net)
    }
}

impl CarrierTangents {
    /// Gives each commit the reactions of a microstep made, in `scratch`, its derivatives, and notes those of their records. `engine`
    /// is as the reactions read it, and is left so. What a reaction may have committed and did not is in doubt from here on.
    pub(crate) fn follow_reactions(&mut self, engine: &mut EngineDigital, scratch: &mut MicrostepScratch, reads: ReactionReads<'_>) -> Result<(), DigitalError> {
        let mut lost = Vec::new();
        for (job, horizon, made) in scratch.calls_mut() {
            let base: Vec<CallOutput> = made.iter().map(CallOutput::of_commit).collect();
            let mut params = Vec::with_capacity(self.params());
            for param in 0..self.params() {
                let point = ReactionPoint { engine: &mut *engine, job, horizon, reads };
                let call = self.of_reaction(param, &base, point)?;
                lost.extend(call.doubt.map(|cause| (param, cause, (job.instance, job.reaction), base.iter().filter_map(|output| output.net).collect::<Vec<_>>())));
                params.push(call.outputs);
            }
            self.note_records(job, made, &params);
            for (position, planned) in made.iter_mut().enumerate() {
                let outputs: Vec<&OutputTangent> = params.iter().map(|outputs| &outputs[position]).collect();
                planned.tangent = Some(Box::new(self.of_commit(job, planned, &outputs)));
            }
        }
        // after every reaction of the microstep has read the nets as they were
        for (param, cause, reaction, made) in lost {
            let mut reach = LostReach::of(&engine.plan);
            reach.reaction(reaction, &made);
            self.lose(param, cause, reach);
        }
        Ok(())
    }

    /// The derivatives with respect to param `param` of the commits `base` the reaction of `point` made. A reaction that may be called
    /// once only and reads what moves has none (`carry_tangents` refused it if it writes a real).
    fn of_reaction(&self, param: usize, base: &[CallOutput], mut point: ReactionPoint<'_>) -> Result<CallTangents, DigitalError> {
        let (job, plan, store) = (point.job, &point.engine.plan, &point.engine.store);
        let cause = TangentCause::CommitsChange { instance: job.instance as u32, reaction: job.reaction as u32 };
        let difference = CallDifference { reals: &self.state.reals, base, scale: self.state.samples.scales[param], cause };
        if let Some(cause) = self.trigger_doubt(param, plan, store, job) {
            return Ok(difference.doubted(cause));
        }
        let scope = ReadScope {
            plan,
            store,
            reals: &self.state.reals,
            held: &self.state.held[param],
            samples: self.state.samples.samples.get(param).map_or(&[], Vec::as_slice),
            time: self.state.instant[param],
        };
        let reads = scope.of(job.instance, &plan.readings[job.instance].reactions[job.reaction].reads)?;
        if job.irreversible && !reads.is_still() {
            return Ok(difference.doubted(cause));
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
            match output.doubt {
                Some(cause) => tangents.doubt(param, cause),
                // held for the next time point as long as its delay is 0: any move of the delay makes it another commit
                None if planned.settle && !output.after.is_zero() => tangents.doubt(param, CarrierTangents::order_changes(job)),
                None if planned.record.is_none() => output.leaves.iter().for_each(|(leaf, tangent)| tangents.carry(param, *leaf, *tangent)),
                None => {}
            }
        }
        tangents
    }

    /// How the time the commit `planned` of `job` is due at moves with param `param` (LRM §23.3 rule 4d): as the instant and its delay
    /// do. One due in the same instant moves as the instant, and has no derivative when its delay moves at all.
    fn due_motion(&self, param: usize, job: &Job, planned: &Planned, output: &OutputTangent) -> Tangent {
        let instant = self.state.instant[param];
        match planned.due {
            None => Tangent::Known(0.0),
            Some((tick, _)) if tick == planned.made.0 => match output.after {
                Tangent::Known(slope) if slope != 0.0 => Tangent::Missing(CarrierTangents::order_changes(job)),
                Tangent::Missing(_) if output.doubt.is_none() => output.after,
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
