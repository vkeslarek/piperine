//! Look-ahead (ABI §8.5, Annex D): run the discrete instants before
//! a target time, each under a sub-checkpoint, and stop before the first one
//! that touches the analog side.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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
    /// an `IRREVERSIBLE` reaction of R6, a host waiter of R7 or what a host that pauses the run waits for).
    Landing {
        /// The tick of the untouched landing instant.
        tick: DigitalTick,
        /// The reason the instant requires a landing.
        cause: DigitalLandingCause,
    },
    /// A reaction at the instant returned `FINISH`: the instant is untouched, and the step must land there.
    Final(DigitalTick),
}

/// What one iteration of the look-ahead did (`EngineDigital::advance_instant`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceStep {
    /// The instant at the tick ran and stays run; more instants may be due before the target.
    Ran(DigitalTick),
    /// No instant is due strictly before the target.
    Reached,
    /// The instant at `tick` is a landing, restored and untouched; `cause` says why.
    Landing {
        /// The tick of the untouched landing instant.
        tick: DigitalTick,
        /// The reason the instant requires a landing.
        cause: DigitalLandingCause,
    },
    /// A reaction at the instant returned `FINISH`: the instant is restored and untouched.
    Final(DigitalTick),
}

impl EngineDigital {
    /// Runs the due instants strictly before `to`, in order: the loop over `advance_instant`. The first instant that R4 makes a time
    /// point, that fires an `IRREVERSIBLE` reaction or whose reactions return `FINISH` is restored
    /// to its sub-checkpoint and reported; every instant before it stays run. Reactions inside
    /// carry no analog sample (one that read one would be a time point), and `HORIZON` is capped at `to`.
    pub fn advance(&mut self, to: DigitalTick) -> Result<DigitalAdvance, DigitalError> {
        loop {
            match self.advance_instant(to)? {
                AdvanceStep::Ran(_) => {}
                AdvanceStep::Reached => return Ok(DigitalAdvance::Reached),
                AdvanceStep::Landing { tick, cause } => return Ok(DigitalAdvance::Landing { tick, cause }),
                AdvanceStep::Final(tick) => return Ok(DigitalAdvance::Final(tick)),
            }
        }
    }

    /// The flags every look-ahead reads before each instant from now on: once one is set the next instant is a landing,
    /// left untouched. `None` reads nothing.
    pub fn heed_cancel(&mut self, flags: Option<Arc<[Arc<AtomicBool>]>>) {
        self.cancel = flags;
    }

    /// Whether a flag the look-ahead heeds is set.
    fn is_cancelled(&self) -> bool {
        self.cancel.as_ref().is_some_and(|flags| flags.iter().any(|flag| flag.load(Ordering::Relaxed)))
    }

    /// One iteration of the look-ahead: the next due instant strictly before `to`, run under its own
    /// sub-checkpoint, or reported when it is a landing or a finish (then it is restored, untouched).
    ///
    /// The tick the host waits for (`watch_host`) is a landing with nothing run. An instant that fires a watch of the
    /// host's is one when no other cause made it a landing: it ran to its end first, so a cause that makes it a time
    /// point is reported as without the watch. One that fails after a watch fired is one too: the host is told of the
    /// watch before the instant goes on to the failure.
    ///
    /// The first instant after the host's cancel is one too when no other cause made it a landing: it runs first, as for a
    /// watch, so that a time point stays one. So is an instant that changed a net only a variable of the host reads, where the engine
    /// lands on those (`land_on_observed`).
    pub fn advance_instant(&mut self, to: DigitalTick) -> Result<AdvanceStep, DigitalError> {
        let Some(s) = self.next_due() else { return Ok(AdvanceStep::Reached) };
        if s >= to {
            return Ok(AdvanceStep::Reached);
        }
        if self.host_waits.stop_after(self.now) == Some(s) {
            return Ok(AdvanceStep::Landing { tick: s, cause: DigitalLandingCause::HostStop });
        }
        self.host_waits.note_ahead(false);
        self.observed.open_ahead();
        let cancelled = self.is_cancelled();
        let sub = self.mark();
        let stepped = self.microsteps(s, &[], EngineHorizon::uniform(to), EngineMode::default(), true);
        let watched = self.host_waits.fired_ahead();
        let observed = self.observed.lands_ahead();
        if watched || cancelled || observed || matches!(&stepped, Ok(Stepped::Landing { .. }) | Ok(Stepped::Done(EngineOutcome { finish: true, .. }))) {
            self.rewind(&sub);
        }
        self.release(sub);
        self.refresh_tangents();
        Ok(match stepped {
            Ok(Stepped::Landing { cause }) => AdvanceStep::Landing { tick: s, cause },
            Ok(Stepped::Done(outcome)) if outcome.finish => AdvanceStep::Final(s),
            _ if watched => AdvanceStep::Landing { tick: s, cause: DigitalLandingCause::HostWaiter },
            Ok(Stepped::Done(_)) if cancelled => AdvanceStep::Landing { tick: s, cause: DigitalLandingCause::HostCancel },
            Ok(Stepped::Done(_)) if observed => AdvanceStep::Landing { tick: s, cause: DigitalLandingCause::Observed },
            Ok(Stepped::Done(_)) => AdvanceStep::Ran(s),
            Err(error) => return Err(error),
        })
    }
}
