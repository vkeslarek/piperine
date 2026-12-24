//! The owner's one sink (ABI §4.2, §6.6, §12). Observations of the
//! discrete side wait in a buffer the checkpoint covers and reach the host's
//! `Sink` only after the acceptance that makes them final, in instant order;
//! an undone instant leaves nothing. Trace records of the analog side are kept
//! after every attempt, rejected or not (ABI §6.6), and delivered once an
//! acceptance reaches their time, so the host reads one stream in time order;
//! at one time the solve's traces come before its instant. Warnings of an
//! accepted solution are replaced when that solution is, and are delivered at
//! the next flush whatever their time and whatever the sink's interest. With no
//! sink nothing is kept.

use super::gradient::{RecordGradient, RecordMotion};
use super::sides::{InstantDelivery, SideAnalysisKind, SideObservation, SideObservations, Tick};

/// What a sink reads of the observations. A sink that says nothing reads everything, and then nothing is filtered;
/// one that selects is given the observations it names, in the order of the whole, and nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SinkInterest {
    /// Every change, firing, commit, record and trace.
    #[default]
    Everything,
    /// Only the changes and firings of `nets`, the records of `streams`, the traces when `traces` and the commits when
    /// `commits`.
    Selected {
        /// The names of the discrete nets whose changes are read, as an observation names them.
        nets: Vec<String>,
        /// The paths of the record streams (`<instance path>.<pin>`) whose records are read.
        streams: Vec<String>,
        /// Whether the trace records of the analog side are read.
        traces: bool,
        /// Whether the commits of reactions are read: what pairs a device's record with the instant its commit comes
        /// due.
        commits: bool,
    },
}

impl SinkInterest {
    /// Whether the trace records of the analog side are read.
    pub fn reads_traces(&self) -> bool {
        match self {
            SinkInterest::Everything => true,
            SinkInterest::Selected { traces, .. } => *traces,
        }
    }
}

/// Where the host receives observations.
pub trait Sink {
    /// Receives an observation once the protocol delivers it.
    fn observe(&mut self, o: &SideObservation);

    /// Receives a derivative of `record`, right after the record itself: one call per param and real of the record, in a run asked
    /// for gradients. A sink that reads none takes them and does nothing.
    fn record_gradient(&mut self, _record: &SideObservation, _gradient: RecordGradient<'_>) {}

    /// What the sink reads; by default everything. Asked once, when the sink is set, before the run.
    fn interest(&self) -> SinkInterest {
        SinkInterest::Everything
    }
}

/// The pending observations and the host's sink.
#[derive(Default)]
pub(super) struct SinkDelivery<'s> {
    sink: Option<Box<dyn Sink + 's>>,
    buffers: DeliveryBuffers,
}

/// The pending observations, which a run suspended between two calls of its host keeps with no sink, on any thread.
#[derive(Default)]
pub(super) struct DeliveryBuffers {
    /// Whether the sink reads the trace records of the analog side.
    reads_traces: bool,
    pending: Vec<SideObservation>,
    /// The derivatives of the records in `pending`, each with the position of its record there, in order.
    motions: Vec<(usize, RecordMotion)>,
    /// Trace records not yet reached by an acceptance; a restore keeps them.
    traces: Vec<SideObservation>,
    /// The trace records the analog side drains, before they join `traces`.
    scratch: Vec<SideObservation>,
    /// The warnings of the accepted solution of the step under way.
    warnings: Vec<SideObservation>,
    /// What the discrete side drains into, and the room of the observations delivered before.
    drained: SideObservations,
    /// The observations one `flush` delivers, each with its source (0 a trace, 1 a warning, 2 the discrete side) and its place in
    /// the stream before the sort: reused from flush to flush.
    stream: Vec<(u8, usize, SideObservation)>,
    /// The traces a `flush` leaves for a later acceptance: reused from flush to flush.
    later: Vec<SideObservation>,
    /// The seconds of one tick while a step with no unknown runs its look-ahead: each finished instant is flushed as it
    /// ends. `None` in a step with unknowns, where an instant may still be undone and observations wait for the acceptance.
    per_instant_seconds: Option<f64>,
    /// The stop the run goes to; `None` before it is told one.
    stop: Option<ToldStop>,
}

/// The stop of a run: a run ends at the stop itself (§15), and the product of its tick may differ from it in the last bit.
#[derive(Clone, Copy, Debug)]
struct ToldStop {
    /// The time of the tick of the stop, as the product every instant's time is.
    clock: f64,
    /// The stop.
    seconds: f64,
}

impl<'s> SinkDelivery<'s> {
    /// Installs the host's destination for subsequent observations.
    pub(super) fn set_sink(&mut self, sink: Box<dyn Sink + 's>) {
        self.buffers.reads_traces = sink.interest().reads_traces();
        self.sink = Some(sink);
    }

    /// The delivery that goes on from `buffers`, with no sink until the host lends one.
    pub(super) fn resumed(buffers: DeliveryBuffers) -> SinkDelivery<'s> {
        SinkDelivery { sink: None, buffers }
    }

    /// The buffers, with the host's destination given back.
    pub(super) fn into_buffers(self) -> DeliveryBuffers {
        self.buffers
    }

    /// Sets how the look-ahead of the next step delivers: per instant (`Some`, the seconds of one tick) or at the
    /// acceptance (`None`).
    pub(super) fn stream_instants(&mut self, seconds_per_tick: Option<f64>) {
        self.buffers.per_instant_seconds = seconds_per_tick;
    }

    /// The run goes to the stop `seconds`, whose tick is at `clock` seconds.
    pub(super) fn end_at(&mut self, clock: f64, seconds: f64) {
        self.buffers.stop = Some(ToldStop { clock, seconds });
    }

    /// The time told of the instant at `clock` seconds, the product of its tick: the stop itself at the tick of the stop.
    pub(super) fn told_time(&self, clock: f64) -> f64 {
        self.buffers.stop.filter(|stop| stop.clock == clock).map_or(clock, |stop| stop.seconds)
    }

    /// The checkpoint of the buffer.
    pub(super) fn mark(&self) -> usize {
        self.buffers.pending.len()
    }

    /// Drops what was buffered after `mark` (an undone instant), keeping its room, and the warnings of the undone solution.
    pub(super) fn restore(&mut self, mark: usize) {
        self.revoke_warnings();
        self.buffers.motions.retain(|(record, _)| *record < mark);
        for o in self.buffers.pending.drain(mark.min(self.buffers.pending.len())..) {
            self.buffers.drained.reuse(o);
        }
    }

    /// Takes what `drain` yields; buffers it only when a sink exists.
    pub(super) fn collect(&mut self, analysis: SideAnalysisKind, drain: impl FnOnce(&mut SideObservations)) {
        drain(&mut self.buffers.drained);
        if self.sink.is_none() {
            self.buffers.drained.clear();
            return;
        }
        let first = self.buffers.pending.len();
        self.buffers.motions.extend(self.buffers.drained.take_motions().map(|(record, motion)| (first + record, motion)));
        for mut o in self.buffers.drained.drain() {
            o.analysis = analysis;
            self.buffers.pending.push(o);
        }
    }

    /// Keeps the trace records `drain` yields, whatever happens to the step
    /// (ABI §6.6: traces of a rejected attempt are delivered too).
    pub(super) fn keep_traces(&mut self, analysis: SideAnalysisKind, drain: impl FnOnce(&mut Vec<SideObservation>)) {
        drain(&mut self.buffers.scratch);
        if self.sink.is_none() || !self.buffers.reads_traces {
            self.buffers.scratch.clear();
            return;
        }
        for mut o in self.buffers.scratch.drain(..) {
            o.analysis = analysis;
            self.buffers.traces.push(o);
        }
    }

    /// Keeps the warnings `drain` yields, for the accepted solution just solved.
    pub(super) fn keep_warnings(&mut self, analysis: SideAnalysisKind, drain: impl FnOnce(&mut Vec<SideObservation>)) {
        drain(&mut self.buffers.scratch);
        if self.sink.is_none() {
            self.buffers.scratch.clear();
            return;
        }
        for mut o in self.buffers.scratch.drain(..) {
            o.analysis = analysis;
            self.buffers.warnings.push(o);
        }
    }

    /// Drops the warnings of a solution another one replaces.
    pub(super) fn revoke_warnings(&mut self) {
        self.buffers.warnings.clear();
    }

    /// Delivers everything buffered, final at the accepted time `upto`, with
    /// the traces up to that time, in time order (traces first at one time).
    /// The observations go out of the buffers and back into the drain's room, so a flush allocates nothing once the
    /// buffers have grown.
    pub(super) fn flush(&mut self, upto: f64) {
        let mut stream = std::mem::take(&mut self.buffers.stream);
        let mut later = std::mem::take(&mut self.buffers.later);
        for o in self.buffers.traces.drain(..) {
            if o.time <= upto {
                stream.push((0, stream.len(), o));
            } else {
                later.push(o);
            }
        }
        self.buffers.later = std::mem::replace(&mut self.buffers.traces, later);
        for o in self.buffers.warnings.drain(..) {
            stream.push((1, stream.len(), o));
        }
        let first_pending = stream.len();
        let stop = self.buffers.stop;
        for mut o in self.buffers.pending.drain(..) {
            if let Some(stop) = stop.filter(|stop| stop.clock == o.time) {
                o.time = stop.seconds;
            }
            stream.push((2, stream.len(), o));
        }
        // by time, traces first at one time, then in the order they were buffered: the order of a stable sort
        stream.sort_unstable_by(|a, b| a.2.time.total_cmp(&b.2.time).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
        if let Some(sink) = self.sink.as_mut() {
            for (source, place, o) in &stream {
                sink.observe(o);
                if *source == 2 {
                    SinkDelivery::hand_motions(sink.as_mut(), o, &self.buffers.motions, *place - first_pending);
                }
            }
        }
        self.buffers.motions.clear();
        for (_, _, o) in stream.drain(..) {
            self.buffers.drained.reuse(o);
        }
        self.buffers.stream = stream;
    }

    /// Hands `sink` the derivatives of `record`, the pending observation at `position`, out of `motions`.
    fn hand_motions(sink: &mut (dyn Sink + '_), record: &SideObservation, motions: &[(usize, RecordMotion)], position: usize) {
        let first = motions.partition_point(|(of, _)| *of < position);
        for (_, motion) in motions[first..].iter().take_while(|(of, _)| *of == position) {
            let value = motion.value.as_ref().map(|value| *value);
            sink.record_gradient(record, RecordGradient { param: motion.param, leaf: motion.leaf, value });
        }
    }

    /// Delivers everything left at the end of an analysis.
    pub(super) fn flush_all(&mut self) {
        self.flush(f64::INFINITY);
    }

    /// The number of observations waiting for an acceptance.
    pub(super) fn buffered(&self) -> usize {
        self.buffers.pending.len() + self.buffers.traces.len() + self.buffers.warnings.len()
    }
}

impl InstantDelivery for SinkDelivery<'_> {
    /// Collects what the side drains; with no unknown in the step the instant is final, so it is flushed up to its time.
    fn instant_finished(&mut self, tick: Tick, drain: &mut dyn FnMut(&mut SideObservations)) {
        self.collect(SideAnalysisKind::Transient, |out| drain(out));
        if let Some(seconds_per_tick) = self.buffers.per_instant_seconds {
            self.flush(tick as f64 * seconds_per_tick);
        }
    }
}
