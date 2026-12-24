//! The tangents of the values the engine hands the analog side, which are not always those its nets hold: a settle commit is
//! handed before it lands (§15 S2), and a value that passed within an instant is handed for one zero-width solve (§15.2 rule 4). And
//! what an event that did not happen, but may at any move of a param, takes the derivative of.

use crate::engine::EngineDigital;
use crate::error::DigitalError;
use crate::net::DigitalNetId;

use super::{CarrierTangents, ParamSeeds, Tangent, TangentCause};

impl CarrierTangents {
    /// The reals of `net` that move with param `param`, by byte and in order, of the value the analog side holds once everything is
    /// handed to it: that of the settle commit held for the net, else the net's own. A net that is not real and has no derivative
    /// because its commit is uncertain is `(0, Missing)`. Empty for a net that does not move.
    pub fn handed(&self, _param: usize, _net: DigitalNetId) -> Result<Vec<(u32, Tangent)>, DigitalError> {
        Err(CarrierTangents::not_handed())
    }

    /// The same of the value the last instant run passed through on `net` (`EngineOutcome::passing`); [`handed`](Self::handed) for a
    /// net nothing passed on.
    pub fn passed(&self, _param: usize, _net: DigitalNetId) -> Result<Vec<(u32, Tangent)>, DigitalError> {
        Err(CarrierTangents::not_handed())
    }

    /// Takes the seeds of the next point of a sweep in place of those of the point before: what the param nets move by, and what a commit
    /// to one sets. Every other carrier keeps the tangent it has.
    pub fn reseed(&mut self, _params: &[ParamSeeds]) -> Result<(), DigitalError> {
        Err(DigitalError::Unsupported { what: "the seeds of the next point of a sweep (gradients T18)" })
    }

    /// The refusal of a read nothing here answers yet.
    fn not_handed() -> DigitalError {
        DigitalError::Unsupported { what: "the tangents of the values handed to the analog side (gradients T18)" }
    }
}

impl EngineDigital {
    /// The event net `event` did not fire, and any move of param `param` may make it fire: every net a reaction that listens to it writes,
    /// and what follows from those by reactions and definitions, has no derivative for `cause`, until it is next committed.
    /// Values, queue and observations stay as they are.
    pub fn lose_writes(&mut self, _event: DigitalNetId, _param: usize, _cause: TangentCause) -> Result<(), DigitalError> {
        Err(DigitalError::Unsupported { what: "what an event that did not happen writes (gradients T18)" })
    }
}
