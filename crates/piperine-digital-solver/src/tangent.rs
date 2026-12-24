//! The tangents the discrete side holds (LRM §23.3 rule 4): the derivative of each real a net holds with respect to each param
//! of a request, from the commit that wrote it to the next, and what a value or an event time has in place of one where
//! none exists. A value of a type that is not real has none and gives none.
//!
//! - [`RealTangent`], [`TangentCause`]: a derivative, or why there is none; it travels like a number.
//! - [`ParamSeeds`], [`SampleTangents`]: what the owner gives: the params and what they derive, and how the continuous values of
//!   an instant move.
//! - [`CarrierTangents`], [`RecordTangent`]: what the engine holds and gives back.
//! - [`commit`]: the tangents of one pending commit, which lie in the commit; `held`, those of the nets, now and before their last
//!   change; `position`, both at one point of a run, for a checkpoint and a mark; `landing`, what a commit gives and takes away.
//! - `leaves`: where a value holds reals.
//! - [`handed`]: the tangents of the values the engine hands the analog side, and of what an event that did not happen would write.
//! - `definition`: the difference of the definitions and of `resolve`; `lost`, what a call that may happen leaves in
//!   doubt; [`doubt`], how long that lasts.
//! - `reaction`: the difference of a reaction along its reads; `difference`, that of any call; [`rounding`], what a call
//!   rounds.

use std::sync::Arc;

use crate::engine::EngineDigital;
use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::plan::DigitalPlan;
use crate::queue::Instant;

pub mod commit;
pub(crate) mod definition;
pub(crate) mod difference;
pub mod doubt;
pub mod handed;
pub(crate) mod held;
pub(crate) mod landing;
pub(crate) mod leaves;
pub(crate) mod lost;
pub(crate) mod position;
pub(crate) mod reaction;
pub mod rounding;

use held::ParamTangents;
use leaves::RealTable;
use position::{PassingTangents, TangentState};
use rounding::RoundedCall;

/// Why a value has no derivative.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TangentCause {
    /// A cause of the owner's, by the number the owner gave it: a crossing that has none.
    Given(u32),
    /// The commits of a reaction change in number, target or bytes when the param moves.
    CommitsChange {
        /// The position of the instance in the plan.
        instance: u32,
        /// The reaction's index in the instance's shape.
        reaction: u32,
    },
    /// What a definition or a `resolve` gives changes in something that is not real when the param moves: another number, another
    /// level, an event that fires or does not.
    OutputChanges {
        /// The position of the instance in the plan.
        instance: u32,
        /// The function's index in the instance's shape.
        function: u32,
    },
    /// A reaction that may be called once only (`IRREVERSIBLE`) read what moves, and cannot be called again for the difference.
    CalledOnce {
        /// The position of the instance in the plan.
        instance: u32,
        /// The reaction's index in the instance's shape.
        reaction: u32,
    },
    /// A real a call gives jumps or turns a corner where the param is, or is steeper than a difference tells.
    NoSlope {
        /// The position of the instance in the plan.
        instance: u32,
        /// The call.
        call: RoundedCall,
    },
    /// A call whose code nobody described wrote a net with an `f32` from what moves, and an `f32` holds no derivative.
    Narrow {
        /// The net.
        net: u32,
    },
    /// A real that moves is in a variant of an `enum`, whose layout does not say when it is there.
    InVariant {
        /// The net that holds it.
        net: u32,
    },
    /// Commits due at one instant have due times that move apart, so any move of the param puts one before the other.
    OrderChanges {
        /// The position in the plan of the instance that made the later one.
        instance: u32,
        /// The index in the instance's shape of the reaction that made it.
        reaction: u32,
    },
}

impl TangentCause {
    /// Why something of `plan` has no derivative at all, in words; `None` for a cause that is an event of the run (the owner's, a
    /// change of what is committed or given, commits that lose their order).
    pub fn no_derivative(&self, plan: &DigitalPlan) -> Option<String> {
        let net = |net: u32| plan.nets.get(net as usize).map(|spec| spec.name.as_str()).unwrap_or("?");
        let path = |instance: u32| plan.instances.get(instance as usize).map(|instance| instance.path.as_str()).unwrap_or("?");
        match *self {
            TangentCause::CalledOnce { instance, .. } => Some(format!("a reaction of `{}` is IRREVERSIBLE: it cannot be called again to take the derivative of what it writes", path(instance))),
            TangentCause::NoSlope { instance, .. } => Some(format!("what `{}` writes jumps or turns a corner where the param is: it has no derivative there", path(instance))),
            TangentCause::Narrow { net: narrow } => Some(format!("`{}` holds an f32, and only an f64 carries a derivative", net(narrow))),
            TangentCause::InVariant { net: holder } => Some(format!("a real in a variant of an enum that `{}` holds carries no derivative", net(holder))),
            TangentCause::Given(_) | TangentCause::CommitsChange { .. } | TangentCause::OutputChanges { .. } | TangentCause::OrderChanges { .. } => None,
        }
    }
}

/// A derivative with respect to one param, or its cause to be missing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RealTangent {
    /// The derivative.
    Known(f64),
    /// There is none.
    Missing(TangentCause),
}

impl RealTangent {
    /// Whether it is a derivative of 0: what it belongs to does not move.
    pub(crate) fn is_zero(self) -> bool {
        matches!(self, RealTangent::Known(value) if value == 0.0)
    }

    /// The derivative of the sum of two values.
    pub(crate) fn plus(self, other: RealTangent) -> RealTangent {
        match (self, other) {
            (RealTangent::Known(one), RealTangent::Known(other)) => RealTangent::Known(one + other),
            (RealTangent::Missing(_), _) => self,
            _ => other,
        }
    }
}

/// A real of a net and its derivative before anything runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TangentSeed {
    /// The net.
    pub net: DigitalNetId,
    /// Where the real is, in bytes from the start of the net's value.
    pub leaf: u32,
    /// Its derivative.
    pub value: f64,
}

/// One param of a request, and every net that holds it or a param derived from it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParamSeeds {
    /// The nets that move with it: its own by 1.
    pub nets: Vec<TangentSeed>,
}

/// How what an instant reads from the owner moves, for every param of the request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SampleTangents {
    /// By param: the change of the param that the step of a difference is relative to, above 0. It is the size of a param that is
    /// not 0; one that is 0 has none, and the owner gives the change that would move the solution by its own size.
    pub scales: Vec<f64>,
    /// By param: `dt/dp` of the instant: 0 but at an event that moves.
    pub time: Vec<RealTangent>,
    /// By param, then by position in the instant's samples: the derivative along the motion of the instant, so at a fixed time
    /// where the instant does not move.
    pub samples: Vec<Vec<RealTangent>>,
}

/// Which record an observation is: the instance and the statement that made it, when, and which of them when the
/// statement made several.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecordPlace {
    /// The position of the instance in the plan.
    pub instance: u32,
    /// The reaction's index in the instance's shape.
    pub reaction: u32,
    /// The statement's index in the reaction's writes.
    pub statement: u32,
    /// The instant that made it.
    pub made: Instant,
    /// How many records the same statement made before it in the same call.
    pub earlier: u32,
}

/// The derivative of one real of one record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordTangent {
    /// The record.
    pub record: RecordPlace,
    /// The param's position in the request.
    pub param: usize,
    /// Where the real is, in bytes from the start of the record.
    pub leaf: u32,
    /// Its derivative.
    pub value: RealTangent,
}

/// The tangents of an engine's nets, for every param of a request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CarrierTangents {
    /// What a checkpoint and a mark keep.
    state: TangentState,
    /// The derivatives of the records made and not yet taken.
    records: Vec<RecordTangent>,
    /// How many were taken.
    taken: usize,
}

impl CarrierTangents {
    /// The tangents of a request for `params` before the engine starts: the seeds, and nothing else moves.
    pub fn new(params: &[ParamSeeds]) -> CarrierTangents {
        let state = TangentState { seeds: Arc::new(params.to_vec()), ..TangentState::default() };
        let mut tangents = CarrierTangents { state, records: Vec::new(), taken: 0 };
        tangents.begin();
        tangents
    }

    /// Before anything runs: the nets hold the seeds, nothing is due, and no instant moves.
    fn begin(&mut self) {
        let state = &mut self.state;
        let held: Vec<ParamTangents> = state.seeds.iter().map(|param| CarrierTangents::seeded(&state.reals, param)).collect();
        state.held = Arc::new(held);
        state.handed = None;
        state.passing = PassingTangents::default();
        state.due = vec![None; state.seeds.len()];
        state.instant = vec![RealTangent::Known(0.0); state.seeds.len()];
        state.stale.clear();
        state.coming.clear();
        state.reseeded.clear();
        self.records.clear();
        self.taken = 0;
    }

    /// The nets that hold `param`, or a param it derives, and no other, moving; `reals` says where a net holds its reals.
    fn seeded(reals: &RealTable, param: &ParamSeeds) -> ParamTangents {
        let mut held = ParamTangents::default();
        for seed in &param.nets {
            let place = reals.place(seed.net, seed.leaf);
            held.now.set(place, RealTangent::Known(seed.value));
            held.previous.set(place, RealTangent::Known(seed.value));
        }
        held
    }

    /// Begins on the nets of `plan`: every reader of a seeded net is to be differentiated.
    pub(crate) fn begin_on(&mut self, plan: &DigitalPlan) {
        self.begin();
        let seeds = Arc::clone(&self.state.seeds);
        for seed in seeds.iter().flat_map(|param| &param.nets) {
            self.mark_readers(plan, seed.net);
        }
    }

    /// Begins the instant that runs. It moves as the commits that make it one do in a look-ahead (`due`, by param), and as the owner
    /// said otherwise. One that goes on keeps having no derivative once it has none. Refused by name when the owner said nothing.
    pub(crate) fn begin_instant(&mut self, due: Option<Vec<RealTangent>>, goes_on: bool) -> Result<(), DigitalError> {
        let given = due.as_ref().unwrap_or(&self.state.samples.time);
        if self.state.samples.scales.len() != self.params() || given.len() != self.params() {
            return Err(DigitalError::broken_gradients("the owner gave no tangents for the instant about to run".to_string()));
        }
        let kept = |(before, given): (&RealTangent, &RealTangent)| if goes_on && matches!(before, RealTangent::Missing(_)) { *before } else { *given };
        let instant = self.state.instant.iter().zip(given).map(kept).collect();
        self.state.instant = instant;
        if !goes_on {
            self.forget_passing();
        }
        Ok(())
    }

    /// Forgets what the nets passed through: another instant begins, or the owner has read it.
    pub(crate) fn forget_passing(&mut self) {
        self.state.passing = PassingTangents::default();
    }

    /// How many params the request has.
    pub fn params(&self) -> usize {
        self.state.seeds.len()
    }

    /// The derivative of the real at byte `leaf` of `net` with respect to param `param`: 0 of one nothing that moves wrote. In an
    /// array net the elements follow one another. A net whose value may be another one after any move of the param is missing at
    /// every byte, one that holds no real included.
    pub fn carrier(&self, param: usize, net: DigitalNetId, leaf: u32) -> RealTangent {
        self.state.held[param].now.real(self.state.reals.place(net, leaf))
    }

    /// `dt/dp` of the earliest pending commit; `None` with none pending. Missing as [`TangentCause::OrderChanges`] when several are
    /// due at that instant and their times do not move alike.
    pub fn due(&self, param: usize) -> Option<RealTangent> {
        self.state.due[param]
    }

    /// Says how the values the next instant reads move.
    pub fn give_samples(&mut self, samples: SampleTangents) {
        self.state.samples = Arc::new(samples);
    }

    /// How the values of the instant about to run move, as they were given.
    pub fn samples(&self) -> &SampleTangents {
        &self.state.samples
    }

    /// Takes the derivatives of the records made since the last call, in the order they were made.
    pub fn records(&mut self) -> std::vec::Drain<'_, RecordTangent> {
        self.taken += self.records.len();
        self.records.drain(..)
    }
}

impl EngineDigital {
    /// Makes the engine differentiate every reaction, definition and `resolve` that reads what moves in `tangents`, from the
    /// next instant on, without changing what any of them does. What has no derivative is missing where it is reached, for a cause that
    /// names it. Refused by name: a design with a fused unit, and one with a net the host forces.
    /// A commit made before this is a constant, due at a time that does not move.
    pub fn carry_tangents(&mut self, mut tangents: CarrierTangents) -> Result<(), DigitalError> {
        self.drop_tangents();
        if self.store.is_forcing() {
            return Err(DigitalError::gradients("the host forces a net, which cuts what it holds from the params".to_string()));
        }
        if self.plan.holds_units() {
            let units: Vec<&str> = self.plan.fused.unit_paths(&self.plan.instances).collect();
            return Err(DigitalError::gradients(format!("a run with gradients is unfused, and the design holds the units {}", units.join(", "))));
        }
        tangents.state.reals = Arc::new(RealTable::of(&self.plan));
        tangents.begin_on(&self.plan);
        self.tangents = Some(tangents);
        self.refresh_tangents();
        Ok(())
    }

    /// Brings what the owner reads of the tangents up to date, in a run with gradients.
    pub(crate) fn refresh_tangents(&mut self) {
        if let Some(tangents) = &mut self.tangents {
            tangents.refresh(&self.plan, &self.queue, &self.settle_commits);
        }
    }

    /// The tangents the engine holds; `None` in a run with no gradient.
    pub fn tangents(&self) -> Option<&CarrierTangents> {
        self.tangents.as_ref()
    }

    /// The tangents the engine holds, to give the samples of an instant and to take its records'.
    pub fn tangents_mut(&mut self) -> Option<&mut CarrierTangents> {
        self.tangents.as_mut()
    }

    /// Ends the differentiation: the engine is that of a run with no gradient again.
    pub fn drop_tangents(&mut self) {
        self.tangents = None;
        self.queue.drop_tangents();
        self.settle_commits.drop_tangents();
    }
}
