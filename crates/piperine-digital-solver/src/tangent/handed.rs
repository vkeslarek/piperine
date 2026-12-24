//! The tangents of the values the engine hands the analog side, which are not always those its nets hold: a settle commit is
//! handed before it lands (§15 S2), and a value that passed within an instant is handed for one zero-width solve (§15.2 rule 4). And
//! what an event that did not happen, but may at any move of a param, takes the derivative of.

use std::sync::Arc;

use crate::engine::EngineDigital;
use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::plan::DigitalPlan;
use crate::tick::DigitalTick;

use super::held::HeldReals;
use super::leaves::RealPlace;
use super::{CarrierTangents, ParamSeeds, RealTangent, TangentCause};

impl CarrierTangents {
    /// The reals of `net` that move with param `param`, by byte and in order, of the value the analog side holds once everything is
    /// handed to it: that of the settle commit held for the net, else the net's own. A net that is not real and has no derivative
    /// because its commit is uncertain is `(0, Missing)`. Empty for a net that does not move.
    pub fn handed(&self, param: usize, net: DigitalNetId) -> Result<Vec<(u32, RealTangent)>, DigitalError> {
        let held = match &self.state.handed {
            Some(handed) => handed.get(param),
            None => self.state.held.get(param).map(|held| &held.now),
        };
        let held = held.ok_or_else(|| DigitalError::broken_gradients(format!("the owner asked for param {param} of a request for {}", self.params())))?;
        Ok(self.moving_bytes(held, net))
    }

    /// The same of the value the last instant run passed through on `net` (`EngineOutcome::passing`); [`handed`](Self::handed) for a
    /// net nothing passed on.
    pub fn passed(&self, param: usize, net: DigitalNetId) -> Result<Vec<(u32, RealTangent)>, DigitalError> {
        match self.state.passing.passed(param, net) {
            Some(passed) => Ok(passed.to_vec()),
            None => self.handed(param, net),
        }
    }

    /// The reals of `net` that move in `held`, by byte of its whole value; those of an array net are the elements the analog side reads.
    fn moving_bytes(&self, held: &HeldReals, net: DigitalNetId) -> Vec<(u32, RealTangent)> {
        let reals = &self.state.reals;
        let mut moving = Vec::new();
        for element in reals.analog_elements(net) {
            let Some(cause) = held.cause(net, Some(element).filter(|_| reals.is_array(net))) else {
                moving.extend(held.moving(net, element..element + 1).filter_map(|(place, tangent)| reals.byte(place).map(|byte| (byte, tangent))));
                continue;
            };
            let none_real = (!reals.leaves(net).is_real()).then_some(0);
            let leaves = reals.leaves(net).carried(0..u32::MAX).chain(none_real);
            moving.extend(leaves.filter_map(|leaf| reals.byte(RealPlace { net, element, leaf })).map(|byte| (byte, RealTangent::Missing(cause))));
        }
        moving
    }

    /// The instant `at` is about to run: what the owner said may fire at it may fire then.
    pub(crate) fn meet_coming(&mut self, plan: &DigitalPlan, at: DigitalTick) {
        for (event, param, cause) in std::mem::take(&mut self.state.coming) {
            self.lose_event(plan, param, (event, cause), at);
        }
    }

    /// Notes that `net`, which the analog side reads, ended a microstep at another value, with its tangents.
    pub(crate) fn note_passing(&mut self, net: DigitalNetId) {
        let tangents = self.state.held.iter().map(|held| self.moving_bytes(&held.now, net)).collect();
        self.state.passing.changed(net, tangents);
    }

    /// Takes the seeds of the next point of a sweep in place of those of the point before: what the param nets move by, and what a commit
    /// to one sets. Every other carrier keeps the tangent it has.
    pub fn reseed(&mut self, params: &[ParamSeeds]) -> Result<(), DigitalError> {
        if params.len() != self.params() {
            return Err(DigitalError::broken_gradients(format!("the owner gave the seeds of {} params to a run of {}", params.len(), self.params())));
        }
        let before = std::mem::replace(&mut self.state.seeds, Arc::new(params.to_vec()));
        for (param, held) in Arc::make_mut(&mut self.state.held).iter_mut().enumerate() {
            let cleared = before[param].nets.iter().map(|seed| (seed, 0.0));
            for (seed, value) in cleared.chain(params[param].nets.iter().map(|seed| (seed, seed.value))) {
                let place = self.state.reals.place(seed.net, seed.leaf);
                held.now.set(place, RealTangent::Known(value));
                held.previous.set(place, RealTangent::Known(value));
                self.state.reseeded.push(seed.net);
            }
        }
        Ok(())
    }
}

impl EngineDigital {
    /// The event net `event` did not fire, and any move of param `param` may make it fire: every net a reaction that listens to it writes,
    /// and what follows from those by reactions and definitions, has no derivative for `cause`, until a commit that certainly comes after
    /// what the event would have caused at the next instant to run.
    /// Values, queue and observations stay as they are.
    pub fn lose_writes(&mut self, event: DigitalNetId, param: usize, cause: TangentCause) -> Result<(), DigitalError> {
        let Some(tangents) = &mut self.tangents else {
            return Err(DigitalError::broken_gradients("an event was said to have no derivative in a run without gradients".to_string()));
        };
        tangents.lose_event(&self.plan, param, (event, cause), self.now);
        tangents.state.coming.push((event, param, cause));
        self.refresh_tangents();
        Ok(())
    }
}
