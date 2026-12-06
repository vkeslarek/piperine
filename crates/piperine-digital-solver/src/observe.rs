//! What the engine reports (abi.md §6 C5): every applied change, every event
//! fired, every commit made and every record, in (instant, instance path,
//! statement) order. Observations name nets and instances by their text, never
//! by an index, so two builds of one design in different insertion orders
//! report the same sequence.

use crate::queue::Instant;

/// One thing the sink sees.
#[derive(Clone, Debug, PartialEq)]
pub enum ObserveObservation {
    /// A net's bytes changed (an applied commit or a function's write).
    Change {
        /// The name of the changed net.
        net: String,
        /// The instant at which the change was applied.
        at: Instant,
        /// The net's bytes after the change.
        bytes: Vec<u8>,
    },
    /// An event net fired.
    Fire {
        /// The name of the event net.
        net: String,
        /// The instant at which the event fired.
        at: Instant,
    },
    /// A reaction made a commit; `due` is `None` for one that never comes due, and for a settle commit, which is due when the owner lands it (§15 S1).
    Commit {
        /// The path of the instance that made the commit.
        instance: String,
        /// The reaction index in the instance's shape.
        reaction: u32,
        /// The statement index in the reaction's writes.
        statement: u32,
        /// The instant at which the commit was made.
        made: Instant,
        /// The due instant, or none for a settle commit or one that never comes due.
        due: Option<Instant>,
    },
    /// A commit to a `RECORD` net, stamped with the instant it was made, with the reaction and
    /// the statement that made it (abi.md C5): a record names its own site, whatever order the
    /// records and commits of one microstep are delivered in.
    Record {
        /// The name of the record net.
        stream: String,
        /// The reaction index that made the record.
        reaction: u32,
        /// The statement index in the reaction's writes.
        statement: u32,
        /// The instant at which the commit was made.
        at: Instant,
        /// The bytes delivered by the commit.
        bytes: Vec<u8>,
    },
}

impl ObserveObservation {
    /// The order inside one microstep: by kind, then by name, then by statement.
    fn key(&self) -> (u8, &str, u32) {
        match self {
            ObserveObservation::Change { net, .. } => (0, net, 0),
            ObserveObservation::Fire { net, .. } => (1, net, 0),
            ObserveObservation::Commit { instance, statement, .. } => (2, instance, *statement),
            ObserveObservation::Record { stream, .. } => (3, stream, 0),
        }
    }
}

/// The buffer: what the microstep in progress has seen, and what earlier ones sent on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationBuffer {
    pending: Vec<ObserveObservation>,
    done: Vec<ObserveObservation>,
    /// How many observations `drain` has handed out.
    drained: usize,
}

impl ObservationBuffer {
    /// An empty buffer for observations of subsequent microsteps.
    pub fn new() -> ObservationBuffer {
        ObservationBuffer::default()
    }

    /// Records one observation of the current microstep.
    pub fn push(&mut self, o: ObserveObservation) {
        self.pending.push(o);
    }

    /// Ends the microstep: its observations are sorted and join the buffer.
    pub fn flush(&mut self) {
        self.pending.sort_by(|a, b| a.key().cmp(&b.key()));
        self.done.append(&mut self.pending);
    }

    /// The observations of finished microsteps not yet drained.
    pub fn list(&self) -> &[ObserveObservation] {
        &self.done
    }

    /// A position to come back to with `truncate`.
    pub fn mark(&self) -> usize {
        self.drained + self.done.len()
    }

    /// Forgets what was observed after `mark` (and the unfinished microstep). What the
    /// host already drained stays drained.
    pub fn truncate(&mut self, mark: usize) {
        self.pending.clear();
        self.done.truncate(mark.saturating_sub(self.drained));
    }

    /// Hands out every finished observation.
    pub fn drain(&mut self) -> Vec<ObserveObservation> {
        self.drained += self.done.len();
        std::mem::take(&mut self.done)
    }
}
