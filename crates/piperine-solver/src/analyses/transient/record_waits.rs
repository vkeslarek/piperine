//! The records a host waits for in one call: the stream each record net is observed as, the first record of each wait, and
//! the host's sink with those streams added to what it reads.

use std::cell::RefCell;

use piperine_abi::shape::view::ShapeView;
use piperine_digital_solver::plan::{DigitalBinding, DigitalPlan};

use super::live::HostWait;
use crate::protocol::{NetId, ObservationKind, RecordGradient, SideObservation, Sink, SinkInterest};

/// One wait for a record.
struct RecordWait {
    /// Its index.
    index: usize,
    /// The streams it names.
    streams: Vec<String>,
    /// Whether a force and a release of the host's are records it waits for.
    forces: bool,
}

impl RecordWait {
    /// Whether it waits for `o`.
    fn takes(&self, o: &SideObservation) -> bool {
        match &o.kind {
            ObservationKind::Record { .. } => self.streams.contains(&o.path),
            ObservationKind::Force { .. } | ObservationKind::Release => self.forces,
            _ => false,
        }
    }
}

/// The record waits of one call, by the index of each.
pub(super) struct RecordWaits {
    /// The record waits.
    waited: Vec<RecordWait>,
    /// The first record each wait was given.
    kept: RefCell<Vec<(usize, SideObservation)>>,
}

impl RecordWaits {
    /// The record waits among `waits`, over the nets of `plan`.
    pub(super) fn of(waits: &[HostWait], plan: &DigitalPlan) -> RecordWaits {
        let waited = waits.iter().enumerate().filter_map(|(index, wait)| match wait {
            HostWait::Record(nets) | HostWait::RecordOrForce(nets) => {
                let streams = nets.iter().flat_map(|net| RecordWaits::streams(plan, *net)).collect();
                Some(RecordWait { index, streams, forces: matches!(wait, HostWait::RecordOrForce(_)) })
            }
            _ => None,
        });
        RecordWaits { waited: waited.collect(), kept: RefCell::default() }
    }

    /// The path of each stream the records of `net` are observed as: `<instance>.<pin>` for each pin on it.
    fn streams(plan: &DigitalPlan, net: NetId) -> Vec<String> {
        let on_net = |binding: &DigitalBinding| matches!(binding, DigitalBinding::Net(bound) if bound.0 == net.0);
        let mut streams = Vec::new();
        for instance in &plan.instances {
            let Ok(shape) = ShapeView::of(instance.handle.shape()) else { continue };
            for ((_, pin), _) in shape.discrete_pins().zip(&instance.pins.discrete).filter(|(_, binding)| on_net(binding)) {
                streams.push(format!("{}.{}", instance.path, pin.name));
            }
        }
        streams
    }

    /// Keeps `o` for each wait it is the first record of.
    fn keep(&self, o: &SideObservation) {
        let mut kept = self.kept.borrow_mut();
        for wait in self.waited.iter().filter(|wait| wait.takes(o)) {
            if !kept.iter().any(|(at, _)| *at == wait.index) {
                kept.push((wait.index, o.clone()));
            }
        }
    }

    /// The first record the wait `index` was given.
    pub(super) fn into_record(self, index: usize) -> Option<SideObservation> {
        self.kept.into_inner().into_iter().find(|(at, _)| *at == index).map(|(_, record)| record)
    }
}

/// The host's sink during a call: it is given what it reads and nothing else, and the records waited for are kept.
pub(super) struct WaitingSink<'h> {
    /// The host's sink.
    host: Box<dyn Sink + 'h>,
    /// What it reads.
    reads: SinkInterest,
    /// The record waits of the call.
    records: &'h RecordWaits,
}

impl<'h> WaitingSink<'h> {
    /// The sink `host` during a call that waits for `records`.
    pub(super) fn new(host: Box<dyn Sink + 'h>, records: &'h RecordWaits) -> WaitingSink<'h> {
        let reads = host.interest();
        WaitingSink { host, reads, records }
    }

    /// Whether the host reads `o`: every observation but a record of a stream that only a wait names.
    fn is_read(&self, o: &SideObservation) -> bool {
        match (&self.reads, &o.kind) {
            (SinkInterest::Selected { streams, .. }, ObservationKind::Record { .. }) => streams.contains(&o.path),
            _ => true,
        }
    }
}

impl Sink for WaitingSink<'_> {
    fn observe(&mut self, o: &SideObservation) {
        self.records.keep(o);
        if self.is_read(o) {
            self.host.observe(o);
        }
    }

    fn record_gradient(&mut self, record: &SideObservation, gradient: RecordGradient<'_>) {
        if self.is_read(record) {
            self.host.record_gradient(record, gradient);
        }
    }

    fn interest(&self) -> SinkInterest {
        let mut reads = self.reads.clone();
        if let SinkInterest::Selected { streams, .. } = &mut reads {
            for stream in self.records.waited.iter().flat_map(|wait| &wait.streams) {
                if !streams.contains(stream) {
                    streams.push(stream.clone());
                }
            }
        }
        reads
    }
}
