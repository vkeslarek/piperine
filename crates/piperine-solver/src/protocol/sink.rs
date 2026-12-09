//! The owner's one sink (ABI §4.2, §6.6, §12). Observations of the
//! discrete side wait in a buffer the checkpoint covers and reach the host's
//! `Sink` only after the acceptance that makes them final, in instant order;
//! an undone instant leaves nothing. Trace records of the analog side are kept
//! after every attempt, rejected or not (ABI §6.6), and delivered once an
//! acceptance reaches their time, so the host reads one stream in time order;
//! at one time the solve's traces come before its instant. With no sink
//! nothing is kept.

use super::sides::{InstantDelivery, SideAnalysisKind, SideObservation, Tick};

/// What a sink reads of the observations. A sink that says nothing reads everything, and then nothing is filtered;
/// one that selects is given the observations it names, in the order of the whole, and nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SinkInterest {
    /// Every change, firing, commit, record and trace.
    #[default]
    Everything,
    /// Only the changes and firings of `nets`, the records of `streams` and, when `traces`, the traces.
    Selected {
        /// The names of the discrete nets whose changes are read, as an observation names them.
        nets: Vec<String>,
        /// The paths of the record streams (`<instance path>.<pin>`) whose records are read.
        streams: Vec<String>,
        /// Whether the trace records of the analog side are read.
        traces: bool,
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

    /// What the sink reads; by default everything. Asked once, when the sink is set, before the run.
    fn interest(&self) -> SinkInterest {
        SinkInterest::Everything
    }
}

/// The pending observations and the host's sink.
#[derive(Default)]
pub(super) struct SinkDelivery {
    sink: Option<Box<dyn Sink>>,
    /// Whether the sink reads the trace records of the analog side.
    reads_traces: bool,
    pending: Vec<SideObservation>,
    /// Trace records not yet reached by an acceptance; a restore keeps them.
    traces: Vec<SideObservation>,
    scratch: Vec<SideObservation>,
    /// The seconds of one tick while a step with no unknown runs its look-ahead: each finished instant is flushed as it
    /// ends. `None` in a step with unknowns, where an instant may still be undone and observations wait for the acceptance.
    per_instant_seconds: Option<f64>,
}

impl SinkDelivery {
    /// Installs the host's destination for subsequent observations.
    pub(super) fn set_sink(&mut self, sink: Box<dyn Sink>) {
        self.reads_traces = sink.interest().reads_traces();
        self.sink = Some(sink);
    }

    /// Sets how the look-ahead of the next step delivers: per instant (`Some`, the seconds of one tick) or at the
    /// acceptance (`None`).
    pub(super) fn stream_instants(&mut self, seconds_per_tick: Option<f64>) {
        self.per_instant_seconds = seconds_per_tick;
    }

    /// The checkpoint of the buffer.
    pub(super) fn mark(&self) -> usize {
        self.pending.len()
    }

    /// Drops what was buffered after `mark` (an undone instant).
    pub(super) fn restore(&mut self, mark: usize) {
        self.pending.truncate(mark);
    }

    /// Takes what `drain` yields; buffers it only when a sink exists.
    pub(super) fn collect(&mut self, analysis: SideAnalysisKind, drain: impl FnOnce(&mut Vec<SideObservation>)) {
        drain(&mut self.scratch);
        if self.sink.is_none() {
            self.scratch.clear();
            return;
        }
        for mut o in self.scratch.drain(..) {
            o.analysis = analysis;
            self.pending.push(o);
        }
    }

    /// Keeps the trace records `drain` yields, whatever happens to the step
    /// (ABI §6.6: traces of a rejected attempt are delivered too).
    pub(super) fn keep_traces(&mut self, analysis: SideAnalysisKind, drain: impl FnOnce(&mut Vec<SideObservation>)) {
        drain(&mut self.scratch);
        if self.sink.is_none() || !self.reads_traces {
            self.scratch.clear();
            return;
        }
        for mut o in self.scratch.drain(..) {
            o.analysis = analysis;
            self.traces.push(o);
        }
    }

    /// Delivers everything buffered, final at the accepted time `upto`, with
    /// the traces up to that time, in time order (traces first at one time).
    pub(super) fn flush(&mut self, upto: f64) {
        let (due, later): (Vec<SideObservation>, Vec<SideObservation>) =
            std::mem::take(&mut self.traces).into_iter().partition(|o| o.time <= upto);
        self.traces = later;
        let mut stream: Vec<(u8, SideObservation)> = due.into_iter().map(|o| (0, o)).collect();
        stream.extend(self.pending.drain(..).map(|o| (1, o)));
        stream.sort_by(|a, b| a.1.time.total_cmp(&b.1.time).then(a.0.cmp(&b.0)));
        if let Some(sink) = self.sink.as_mut() {
            for (_, o) in &stream {
                sink.observe(o);
            }
        }
    }

    /// Delivers everything left at the end of an analysis.
    pub(super) fn flush_all(&mut self) {
        self.flush(f64::INFINITY);
    }

    /// The number of observations waiting for an acceptance.
    pub(super) fn buffered(&self) -> usize {
        self.pending.len() + self.traces.len()
    }
}

impl InstantDelivery for SinkDelivery {
    /// Collects what the side drains; with no unknown in the step the instant is final, so it is flushed up to its time.
    fn instant_finished(&mut self, tick: Tick, drain: &mut dyn FnMut(&mut Vec<SideObservation>)) {
        self.collect(SideAnalysisKind::Transient, |out| drain(out));
        if let Some(seconds_per_tick) = self.per_instant_seconds {
            self.flush(tick as f64 * seconds_per_tick);
        }
    }
}
