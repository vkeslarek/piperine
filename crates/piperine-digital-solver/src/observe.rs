//! What the engine reports (ABI §4.2): every applied change, every event
//! fired, every commit made and every record, in (instant, instance path,
//! statement) order. At run time an observation is an `ObservedEvent`, which
//! holds net ids and instance positions; it is named (`ObserveObservation`)
//! only where it leaves the engine. The order inside a microstep is the order of
//! the names, never of an index, so two builds of one design in different
//! insertion orders report the same sequence.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::cmp::Ordering;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use crate::net::DigitalNetId;
use crate::pin_tables::{PinPlace, PinTables};
use crate::plan::NameRanks;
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
    /// the statement that made it (ABI §4.2): a record names its own site, whatever order the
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

/// One thing the engine observed, as it holds it while it runs: ids and positions, no name.
#[derive(Clone, Debug, PartialEq)]
pub enum ObservedEvent {
    /// A net's bytes changed (an applied commit or a function's write).
    Change {
        /// The changed net.
        net: DigitalNetId,
        /// The element of an array net that changed; `None` for a net of one carrier.
        element: Option<u64>,
        /// The instant at which the change was applied.
        at: Instant,
        /// The net's (or the element's) bytes after the change.
        bytes: Vec<u8>,
    },
    /// An event net fired.
    Fire {
        /// The event net.
        net: DigitalNetId,
        /// The instant at which the event fired.
        at: Instant,
    },
    /// A reaction made a commit; `due` as in `ObserveObservation::Commit`.
    Commit {
        /// The position of the instance in the plan.
        instance: u32,
        /// The reaction index in the instance's shape.
        reaction: u32,
        /// The statement index in the reaction's writes.
        statement: u32,
        /// The instant at which the commit was made.
        made: Instant,
        /// The due instant, or none for a settle commit or one that never comes due.
        due: Option<Instant>,
    },
    /// A commit to a `RECORD` net: the stream is the instance's pin it was made through.
    Record {
        /// The position of the instance in the plan.
        instance: u32,
        /// The pin of the instance the record stream is.
        pin: PinPlace,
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

impl ObservedEvent {
    /// The kind, in the order a microstep sorts kinds: changes, firings, commits, records.
    fn kind(&self) -> u8 {
        match self {
            ObservedEvent::Change { .. } => 0,
            ObservedEvent::Fire { .. } => 1,
            ObservedEvent::Commit { .. } => 2,
            ObservedEvent::Record { .. } => 3,
        }
    }

    /// The statement the order inside a microstep compares last (0 for a change, a firing and a record).
    fn statement(&self) -> u32 {
        match self {
            ObservedEvent::Commit { statement, .. } => *statement,
            _ => 0,
        }
    }
}

/// The names of a plan's nets, instances and pins, taken once at bind: what names an `ObservedEvent` where it
/// leaves the engine, and what the order inside a microstep compares.
#[derive(Debug, Default)]
pub struct ObservationNames {
    /// The name of each net, by id.
    nets: Vec<String>,
    /// The path of each instance, by position.
    instances: Vec<String>,
    /// The name of each pin of each instance, by position and place.
    pins: Vec<PinTables<String>>,
    /// The rank of each name in text order, which the order inside a microstep compares instead of the text.
    ranks: NameRanks,
    /// How many observations were named (a diagnostic).
    named: AtomicU64,
}

/// The order of one observation inside its microstep: its kind, the rank of its name (none for an element of an array
/// net, whose name `name[element]` has no rank and is compared by its text), and its statement.
struct ObservationOrder {
    kind: u8,
    rank: Option<u32>,
    statement: u32,
}

impl ObservationOrder {
    /// The order of `event` under `names`.
    fn of(names: &ObservationNames, event: &ObservedEvent) -> ObservationOrder {
        ObservationOrder { kind: event.kind(), rank: names.ranks.of_event(event), statement: event.statement() }
    }

    /// `self` (of `a`) against `other` (of `b`): by kind, then by rank, or by text when either has no rank, then by
    /// statement. A rank order is the text order, so the result is the order of the names.
    fn compare(&self, other: &ObservationOrder, names: &ObservationNames, a: &ObservedEvent, b: &ObservedEvent) -> Ordering {
        self.kind
            .cmp(&other.kind)
            .then_with(|| match (self.rank, other.rank) {
                (Some(mine), Some(theirs)) => mine.cmp(&theirs),
                _ => names.text(a).cmp(&names.text(b)),
            })
            .then_with(|| self.statement.cmp(&other.statement))
    }
}

impl ObservationNames {
    /// The names of `nets`, of the instances at `instances` and of their `pins`.
    pub fn new(nets: Vec<String>, instances: Vec<String>, pins: Vec<PinTables<String>>) -> ObservationNames {
        let ranks = NameRanks::of(&nets, &instances, &pins);
        ObservationNames { nets, instances, pins, ranks, named: AtomicU64::new(0) }
    }

    /// The text an event is named and ordered by: the net's name (`name[element]` for an element), the instance's
    /// path, or the record stream's path (`instance.pin`).
    fn text(&self, event: &ObservedEvent) -> Cow<'_, str> {
        match event {
            ObservedEvent::Change { net, element: None, .. } | ObservedEvent::Fire { net, .. } => Cow::Borrowed(&self.nets[net.0 as usize]),
            ObservedEvent::Change { net, element: Some(element), .. } => Cow::Owned(format!("{}[{element}]", self.nets[net.0 as usize])),
            ObservedEvent::Commit { instance, .. } => Cow::Borrowed(&self.instances[*instance as usize]),
            ObservedEvent::Record { instance, pin, .. } => {
                Cow::Owned(format!("{}.{}", self.instances[*instance as usize], self.pins[*instance as usize][*pin]))
            }
        }
    }

    /// The order inside one microstep: by kind, then by name (its rank where it has one), then by statement.
    fn order(&self, a: &ObservedEvent, b: &ObservedEvent) -> Ordering {
        ObservationOrder::of(self, a).compare(&ObservationOrder::of(self, b), self, a, b)
    }

    /// `event`, named.
    pub fn name(&self, event: ObservedEvent) -> ObserveObservation {
        self.named.fetch_add(1, AtomicOrdering::Relaxed);
        let name = self.text(&event).into_owned();
        match event {
            ObservedEvent::Change { at, bytes, .. } => ObserveObservation::Change { net: name, at, bytes },
            ObservedEvent::Fire { at, .. } => ObserveObservation::Fire { net: name, at },
            ObservedEvent::Commit { reaction, statement, made, due, .. } => {
                ObserveObservation::Commit { instance: name, reaction, statement, made, due }
            }
            ObservedEvent::Record { reaction, statement, at, bytes, .. } => {
                ObserveObservation::Record { stream: name, reaction, statement, at, bytes }
            }
        }
    }

    /// How many observations these names have named since bind (a diagnostic: the engine names none while it runs).
    pub fn named_count(&self) -> u64 {
        self.named.load(AtomicOrdering::Relaxed)
    }
}

/// The buffer: what the microstep in progress has seen, and what earlier ones sent on, by id; named only when it is
/// listed or drained.
#[derive(Clone, Debug, Default)]
pub struct ObservationBuffer {
    /// The names of the plan the events come from, set by the first push.
    names: Option<Arc<ObservationNames>>,
    pending: Vec<ObservedEvent>,
    done: Vec<ObservedEvent>,
    /// How many observations `drain` has handed out.
    drained: usize,
    /// `done`, named, once `list` asked for it; emptied by every change of `done`.
    listed: OnceCell<Vec<ObserveObservation>>,
}

impl ObservationBuffer {
    /// An empty buffer for observations of subsequent microsteps.
    pub fn new() -> ObservationBuffer {
        ObservationBuffer::default()
    }

    /// Records one observation of the current microstep, made over the plan `names` belong to.
    pub fn push(&mut self, names: &Arc<ObservationNames>, event: ObservedEvent) {
        if !self.names.as_ref().is_some_and(|held| Arc::ptr_eq(held, names)) {
            self.names = Some(Arc::clone(names));
        }
        self.pending.push(event);
    }

    /// Ends the microstep: its observations are sorted and join the buffer.
    pub fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        if let Some(names) = &self.names {
            self.pending.sort_by(|a, b| names.order(a, b));
        }
        self.done.append(&mut self.pending);
        self.listed.take();
    }

    /// The observations of finished microsteps not yet drained, named.
    pub fn list(&self) -> &[ObserveObservation] {
        self.listed.get_or_init(|| match &self.names {
            Some(names) => self.done.iter().map(|event| names.name(event.clone())).collect(),
            None => Vec::new(),
        })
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
        self.listed.take();
    }

    /// Hands out every finished observation, named.
    pub fn drain(&mut self) -> Vec<ObserveObservation> {
        let events = self.drain_events();
        match &self.names {
            Some(names) => events.into_iter().map(|event| names.name(event)).collect(),
            None => Vec::new(),
        }
    }

    /// Hands out every finished observation by id, for an owner that names them itself.
    pub fn drain_events(&mut self) -> Vec<ObservedEvent> {
        self.drained += self.done.len();
        self.listed.take();
        std::mem::take(&mut self.done)
    }

    /// The names the buffered events are named by, once something was pushed.
    pub fn names(&self) -> Option<&Arc<ObservationNames>> {
        self.names.as_ref()
    }
}

/// Two buffers are equal when they hold the same events at the same place; the names and the named copy are how a
/// buffer shows them.
impl PartialEq for ObservationBuffer {
    fn eq(&self, other: &ObservationBuffer) -> bool {
        self.pending == other.pending && self.done == other.done && self.drained == other.drained
    }
}
