//! The owner's synchronization protocol (ABI §8.5, Annex D), written once over
//! two traits: `DigitalSide` and `AnalogSide` (`sides`). `transient` holds
//! `Protocol` and the transient loop, `operating_point` the operating point,
//! `sink` the delivery of observations, `cancel` the flags that stop a run, `host` the host's waiters and writes, `retake` what the
//! analog side reads at a time point after its step: a retake, or a zero-width solve (§15.2 rule 4). It
//! names no item of either sub-solver crate; `analyses::adapters` implements the traits for them
//! and calls the protocol from the drivers.

mod cancel;
mod sides;
mod sink;
mod statistics;
mod step;
mod transient;

pub use sides::{
    AcceptedSolution, AdvanceOutcome, AnalogSide, SideAnalysisKind, AttemptOutcome, DeliveredChange, DigitalSide, DigitalWaits, DigitalWatch,
    DigitalWatchCondition, HostCrossing, HostPlace, HostStop, HostWork, ClosedCrossings, InstantDelivery, SideHorizon, InstantMode, SideLandingCause,
    SideObservation, SideObservations, ObservationKind, SideOrigin, InstantOutcome, ProposalBound, Restart, ShadowOutcome, Tick,
    AnalogCopySlot, EventNetId, NetId, SampleIndex,
};
pub use cancel::CancelFlags;
pub use transient::host::{HostContext, SetOutcome, Waiter};
pub use sink::{Sink, SinkInterest};
pub use statistics::{InstantCause, StepEnd, StepStatistics, ZeroWidthCause};
pub use step::{StepObserver, StepView, TermRead};
pub(crate) use step::{NetRead, VariableRead};
pub(crate) use transient::ProtocolParts;
pub use transient::{Ended, PausedAt, PauseReason, Protocol, ProtocolOptions, ProtocolWaits};
