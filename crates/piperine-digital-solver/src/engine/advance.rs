//! Look-ahead (abi.md §5, protocol step 2): run the discrete instants before
//! a target time, each under a sub-checkpoint, and stop before the first one
//! that touches the analog side.

use crate::engine::{EngineDigital, EngineHorizon, EngineMode, EngineOutcome};
use crate::instant::Stepped;
use crate::landing::DigitalLandingCause;
use crate::tick::DigitalTick;
use crate::error::DigitalError;

/// How far `Digital::advance` got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigitalAdvance {
    /// Every due instant strictly before the target ran and none was a landing.
    Reached,
    /// The instant at `tick` is a landing and is untouched; `cause` says why (a time point of R4,
    /// an `IRREVERSIBLE` reaction of R6 or a host waiter of R7).
    Landing {
        /// The tick of the untouched landing instant.
        tick: DigitalTick,
        /// The reason the instant requires a landing.
        cause: DigitalLandingCause,
    },
    /// A reaction at the instant returned `FINISH`: the instant is untouched, and the step must land there.
    Final(DigitalTick),
}

impl EngineDigital {
    /// Runs the due instants strictly before `to`, in order. The first instant that R4 makes a time
    /// point, that fires an `IRREVERSIBLE` reaction or whose reactions return `FINISH` is restored
    /// to its sub-checkpoint and reported; every instant before it stays run. Reactions inside
    /// carry no analog sample (one that read one would be a time point), and `HORIZON` is capped at `to`.
    pub fn advance(&mut self, to: DigitalTick) -> Result<DigitalAdvance, DigitalError> {
        loop {
            let Some(s) = self.next_due() else { return Ok(DigitalAdvance::Reached) };
            if s >= to {
                return Ok(DigitalAdvance::Reached);
            }
            let sub = self.mark();
            let stepped = self.microsteps(s, &[], EngineHorizon::uniform(to), EngineMode::default(), true);
            if matches!(&stepped, Ok(Stepped::Landing { .. }) | Ok(Stepped::Done(EngineOutcome { finish: true, .. }))) {
                self.rewind(&sub);
            }
            self.release(sub);
            match stepped? {
                Stepped::Landing { cause } => return Ok(DigitalAdvance::Landing { tick: s, cause }),
                Stepped::Done(outcome) if outcome.finish => return Ok(DigitalAdvance::Final(s)),
                Stepped::Done(_) => {}
            }
        }
    }
}
