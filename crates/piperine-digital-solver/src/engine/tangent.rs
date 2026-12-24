//! The `EngineDigital` methods of `tangent`: a run with gradients starts, is read and ends, and an event that did not fire takes
//! derivatives with it.

use crate::engine::EngineDigital;
use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::tangent::{CarrierTangents, TangentCause};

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
        tangents.start_on(&self.plan);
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

    /// The event net `event` did not fire, and any move of param `param` may make it fire: every net a reaction that listens to it writes,
    /// and what follows from those by reactions and definitions, has no derivative for `cause`, until a commit that certainly comes after
    /// what the event would have caused at the next instant to run.
    /// Values, queue and observations stay as they are.
    pub fn lose_writes(&mut self, event: DigitalNetId, param: usize, cause: TangentCause) -> Result<(), DigitalError> {
        let Some(tangents) = &mut self.tangents else {
            return Err(DigitalError::broken_gradients("an event was said to have no derivative in a run without gradients".to_string()));
        };
        tangents.lose_writes(&self.plan, param, (event, cause), self.now);
        self.refresh_tangents();
        Ok(())
    }
}
