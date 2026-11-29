//! The owner's synchronization protocol (abi.md §5, §10), written once over
//! two traits: `DiscreteSide` and `AnalogSide` (`sides`). `transient` holds
//! `Protocol` and the transient loop, `operating_point` the operating point,
//! `sink` the delivery of observations, `host` the host's waiters and writes, `retake` what the
//! analog side reads at a time point after its step: a retake, or a zero-width solve (§15.2 rule 4). It
//! names no item of either sub-solver crate; `solver-abi-integration`
//! implements the traits for them and calls the protocol from the drivers.

mod host;
mod operating_point;
mod retake;
mod sides;
mod sink;
mod statistics;
mod step;
mod transient;

pub use sides::{
    SideAccepted, SideAdvance, AnalogSide, SideAnalysisKind, Attempt, SideBoundary, DiscreteSide, SideHorizon, InstantMode, SideLandingCause,
    SideObservation, ObservationKind, SideOrigin, SideOutcome, ProposalBound, Restart, SideShadow, Tick,
};
pub use host::{HostContext, SetOutcome, Waiter};
pub use sink::Sink;
pub use statistics::{InstantCause, StepEnd, StepStatistics, ZeroWidthCause};
pub use step::{StepObserver, StepView};
pub use transient::{Ended, Protocol, ProtocolOptions};
