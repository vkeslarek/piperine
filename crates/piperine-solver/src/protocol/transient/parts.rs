//! What a protocol keeps between two calls of its host: everything it holds but its two sides and what the host lends to
//! one call. A protocol is made from them and taken apart into them by moves, and these two places are the only ones that
//! list its fields, so a field added later does not compile until it is placed.

use super::super::gradient::GradientView;
use super::super::sides::{AnalogSide, DigitalSide, InstantOutcome, Tick};
use super::super::sink::{DeliveryBuffers, SinkDelivery};
use super::super::statistics::StepStatistics;
use super::host_run::RunHost;
use super::instant_stage::StepInProgress;
use super::retake::JumpRetake;
use super::tangents::RunGradients;
use super::{Protocol, ProtocolOptions};

/// The state of a protocol whose sides are elsewhere; each field is the protocol's own of the same name.
pub(crate) struct ProtocolParts<D, A> {
    options: ProtocolOptions,
    now: f64,
    now_tick: Tick,
    epoch: Tick,
    delivery: DeliveryBuffers,
    finished: Option<f64>,
    started: bool,
    samples: Vec<f64>,
    settle_delivered: bool,
    held_settle: Option<InstantOutcome>,
    statistics: StepStatistics,
    /// What `statistics` held when the stretch of the step budget began.
    stretch_statistics: StepStatistics,
    jump: JumpRetake,
    step: Option<StepInProgress<D, A>>,
    host: Option<RunHost>,
    gradients: Option<RunGradients>,
}

impl<D, A> ProtocolParts<D, A> {
    /// The state of a protocol before anything ran, at time zero.
    pub(crate) fn new(options: ProtocolOptions) -> ProtocolParts<D, A> {
        ProtocolParts {
            options,
            now: 0.0,
            now_tick: 0,
            epoch: 0,
            delivery: DeliveryBuffers::default(),
            finished: None,
            started: false,
            samples: Vec::new(),
            settle_delivered: false,
            held_settle: None,
            statistics: StepStatistics::default(),
            stretch_statistics: StepStatistics::default(),
            jump: JumpRetake::new(false),
            step: None,
            host: None,
            gradients: None,
        }
    }

    /// The time and the tick of the instant the run is at: the one it is suspended in, else the last one run.
    pub(crate) fn instant(&self) -> (f64, Tick) {
        self.step.as_ref().map_or((self.now, self.now_tick), |progress| (progress.step.time, progress.step.tick))
    }

    /// Whether the run is suspended inside an instant, so its step is not over.
    pub(crate) fn is_inside_an_instant(&self) -> bool {
        self.step.is_some()
    }

    /// The time `time` of the tick `tick` as the analog side counts it: from the epoch, once a run past 2^52 ticks has one.
    pub(crate) fn from_epoch(&self, time: f64, tick: Tick) -> f64 {
        if self.epoch == 0 { time } else { self.options.step_seconds(tick - self.epoch) }
    }

    /// The same state, of a run that carries `gradients`.
    pub(crate) fn with_gradients(self, gradients: Option<RunGradients>) -> ProtocolParts<D, A> {
        ProtocolParts { gradients, ..self }
    }

    /// The derivatives of the last point; `None` in a run asked for none.
    pub(crate) fn gradients(&self) -> Option<&GradientView> {
        self.gradients.as_ref().map(RunGradients::view)
    }

    /// Whether the model finished the run.
    pub(crate) fn is_finished(&self) -> bool {
        self.finished.is_some()
    }

    /// A new stretch of the step budget begins: its refusal counts the steps from here on.
    pub(crate) fn begin_stretch(&mut self) {
        self.stretch_statistics = self.statistics.clone();
    }

    /// How the steps so far ended.
    pub(crate) fn statistics(&self) -> &StepStatistics {
        &self.statistics
    }

    /// The run is over: the checkpoint of a suspended step ends and the settle commits held are dropped (§15 S6). Gives
    /// what its steps came to.
    pub(crate) fn close(self, discrete: &mut impl DigitalSide<Mark = D>) -> StepStatistics {
        if let Some(mark) = self.step.and_then(|progress| progress.checkpoint.discrete) {
            discrete.release(mark);
        }
        discrete.drop_settle_commits();
        self.statistics
    }
}

impl<'s, D: DigitalSide, A: AnalogSide> Protocol<'s, D, A> {
    /// The protocol over its sides in the state `parts`, with no sink, waiter, observer or cancel flag.
    pub(crate) fn from_parts(discrete: D, analog: A, parts: ProtocolParts<D::Mark, A::Mark>) -> Protocol<'s, D, A> {
        let ProtocolParts { options, now, now_tick, epoch, delivery, finished, started, samples, settle_delivered, held_settle, statistics, stretch_statistics, jump, step, host, gradients } = parts;
        Protocol {
            discrete,
            analog,
            options,
            now,
            now_tick,
            epoch,
            in_transient: false,
            delivery: SinkDelivery::resumed(delivery),
            finished,
            started,
            samples,
            observer: None,
            cancel: None,
            settle_delivered,
            held_settle,
            statistics,
            stretch_statistics,
            jump,
            step,
            host,
            gradients,
        }
    }

    /// Both sides and the state between two calls; what the host lent goes back to it.
    pub(crate) fn into_parts(self) -> (D, A, ProtocolParts<D::Mark, A::Mark>) {
        let Protocol {
            discrete,
            analog,
            options,
            now,
            now_tick,
            epoch,
            in_transient: _,
            delivery,
            finished,
            started,
            samples,
            observer: _,
            cancel: _,
            settle_delivered,
            held_settle,
            statistics,
            stretch_statistics,
            jump,
            step,
            host,
            gradients,
        } = self;
        let delivery = delivery.into_buffers();
        let parts = ProtocolParts { options, now, now_tick, epoch, delivery, finished, started, samples, settle_delivered, held_settle, statistics, stretch_statistics, jump, step, host, gradients };
        (discrete, analog, parts)
    }
}
