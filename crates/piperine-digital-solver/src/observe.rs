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
use std::fmt::Write;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use crate::fused::FusedTable;
use crate::net::DigitalNetId;
use crate::param_block::{ParamBlock, ParamBlocks};
use crate::pin_tables::{PinPlace, PinTables};
use crate::plan::{NameRanks, PathOrder, UnitStream};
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
    /// The host forced a net.
    Force {
        /// The name of the forced net.
        net: String,
        /// The instant from which it is forced.
        at: Instant,
        /// The forced bytes.
        bytes: Vec<u8>,
    },
    /// The host released a net from its force.
    Release {
        /// The name of the released net.
        net: String,
        /// The instant of the release.
        at: Instant,
    },
}

/// One thing the engine observed, as it holds it while it runs: ids and positions, no name. `Bytes` is where the bytes
/// of a change or a record are: owned (`Vec<u8>`, what leaves the buffer) or a `ByteSpan` of the buffer's
/// `ObservationBytes` (what the buffer holds while the run goes).
#[derive(Clone, Debug, PartialEq)]
pub enum ObservedEvent<Bytes = Vec<u8>> {
    /// A net's bytes changed (an applied commit or a function's write).
    Change {
        /// The changed net.
        net: DigitalNetId,
        /// The element of an array net that changed; `None` for a net of one carrier.
        element: Option<u64>,
        /// The instant at which the change was applied.
        at: Instant,
        /// The net's (or the element's) bytes after the change.
        bytes: Bytes,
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
        bytes: Bytes,
    },
    /// The host forced a net.
    Force {
        /// The forced net.
        net: DigitalNetId,
        /// The element of an array net that is forced; `None` for a net of one carrier.
        element: Option<u64>,
        /// The instant from which it is forced.
        at: Instant,
        /// The forced bytes.
        bytes: Bytes,
    },
    /// The host released a net from its force.
    Release {
        /// The released net.
        net: DigitalNetId,
        /// The element of an array net that is released; `None` for a net of one carrier.
        element: Option<u64>,
        /// The instant of the release.
        at: Instant,
    },
}

impl<Bytes> ObservedEvent<Bytes> {
    /// The kind, in the order a microstep sorts kinds: changes, firings, commits, records, and the host's forces and
    /// releases, which are one kind: those of one net stay in the order the host made them.
    fn kind(&self) -> u8 {
        match self {
            ObservedEvent::Change { .. } => 0,
            ObservedEvent::Fire { .. } => 1,
            ObservedEvent::Commit { .. } => 2,
            ObservedEvent::Record { .. } => 3,
            ObservedEvent::Force { .. } | ObservedEvent::Release { .. } => 4,
        }
    }

    /// The statement the order inside a microstep compares last (0 for a change, a firing and a record).
    fn statement(&self) -> u32 {
        match self {
            ObservedEvent::Commit { statement, .. } => *statement,
            _ => 0,
        }
    }

    /// The same event with the bytes of its change, record or force where `place` puts them.
    fn with_bytes<Placed>(self, place: impl FnOnce(Bytes) -> Placed) -> ObservedEvent<Placed> {
        match self {
            ObservedEvent::Change { net, element, at, bytes } => ObservedEvent::Change { net, element, at, bytes: place(bytes) },
            ObservedEvent::Fire { net, at } => ObservedEvent::Fire { net, at },
            ObservedEvent::Commit { instance, reaction, statement, made, due } => ObservedEvent::Commit { instance, reaction, statement, made, due },
            ObservedEvent::Record { instance, pin, reaction, statement, at, bytes } => ObservedEvent::Record { instance, pin, reaction, statement, at, bytes: place(bytes) },
            ObservedEvent::Force { net, element, at, bytes } => ObservedEvent::Force { net, element, at, bytes: place(bytes) },
            ObservedEvent::Release { net, element, at } => ObservedEvent::Release { net, element, at },
        }
    }
}

/// The names of a plan's nets, instances and pins, taken once at bind: what names an `ObservedEvent` where it
/// leaves the engine, and what the order inside a microstep compares.
#[derive(Debug, Default)]
pub struct ObservationNames {
    /// The name of each net, by id.
    nets: Vec<String>,
    /// The param nets, whose params are named by their own names.
    params: Arc<ParamBlocks>,
    /// The path of each instance, by position.
    instances: Vec<String>,
    /// The name of each pin of each instance, by position and place.
    pins: Vec<PinTables<String>>,
    /// The record streams named by the net their pin is bound to (a fused unit's, whose `RECORD` ports stand for its
    /// members' streams).
    streams: Vec<UnitStream>,
    /// The rank of each name in the order of paths, which the order inside a microstep compares instead of the name.
    ranks: NameRanks,
    /// How many observations were named (a diagnostic).
    named: AtomicU64,
}

/// The order of one observation inside its microstep: its kind, the rank of its name (none for an element of an array
/// net, whose name `name[element]` has no rank and is compared as a path), and its statement.
struct ObservationOrder {
    kind: u8,
    rank: Option<u32>,
    statement: u32,
}

impl ObservationOrder {
    /// The order of `event` under `names`.
    fn of<Bytes>(names: &ObservationNames, event: &ObservedEvent<Bytes>) -> ObservationOrder {
        ObservationOrder { kind: event.kind(), rank: names.ranks.of_event(event), statement: event.statement() }
    }

    /// `self` (of `a`) against `other` (of `b`): by kind, then by rank, or by name when either has no rank, then by
    /// statement. The ranks are in the order of the names, so the result is that order.
    fn compare<Bytes>(&self, other: &ObservationOrder, names: &ObservationNames, a: &ObservedEvent<Bytes>, b: &ObservedEvent<Bytes>) -> Ordering {
        self.kind
            .cmp(&other.kind)
            .then_with(|| match (self.rank, other.rank) {
                (Some(mine), Some(theirs)) => mine.cmp(&theirs),
                _ => PathOrder::compare(&names.text(a), &names.text(b)),
            })
            .then_with(|| self.statement.cmp(&other.statement))
    }
}

impl ObservationNames {
    /// The names of `nets`, of the instances at `instances` and of their `pins`.
    pub fn new(nets: Vec<String>, instances: Vec<String>, pins: Vec<PinTables<String>>) -> ObservationNames {
        ObservationNames::with_streams(nets, instances, pins, Vec::new())
    }

    /// `new`, with the record streams of `streams` named by the name given instead of
    /// `instance.pin`.
    pub fn with_streams(nets: Vec<String>, instances: Vec<String>, pins: Vec<PinTables<String>>, streams: Vec<UnitStream>) -> ObservationNames {
        let ranks = NameRanks::of(&nets, &instances, &pins, &streams);
        ObservationNames { nets, instances, pins, streams, ranks, params: Arc::default(), named: AtomicU64::new(0) }
    }

    /// The name of the record stream made through `pin` of the instance at `instance`: `instance.pin`, or the name a
    /// fused unit's port is given.
    fn stream(&self, instance: u32, pin: PinPlace) -> Cow<'_, str> {
        match self.streams.iter().find(|stream| stream.instance == instance && stream.pin == pin) {
            Some(stream) => Cow::Borrowed(&stream.name),
            None => Cow::Owned(format!("{}.{}", self.instances[instance as usize], self.pins[instance as usize][pin])),
        }
    }

    /// The name of a net, or of a param of a param net.
    fn net_text(&self, net: DigitalNetId) -> Cow<'_, str> {
        match self.params.name(net) {
            Some(name) => Cow::Owned(name),
            None => Cow::Borrowed(&self.nets[net.0 as usize]),
        }
    }

    /// Takes the param nets the plan has, whose params are named by their own names.
    pub(crate) fn take_params(&mut self, params: Arc<ParamBlocks>) {
        self.params = params;
    }

    /// The text an event is named and ordered by: the net's name (`name[element]` for an element), the instance's
    /// path, or the record stream's path (`instance.pin`).
    fn text<Bytes>(&self, event: &ObservedEvent<Bytes>) -> Cow<'_, str> {
        match event {
            ObservedEvent::Change { net, element: None, .. }
            | ObservedEvent::Fire { net, .. }
            | ObservedEvent::Force { net, element: None, .. }
            | ObservedEvent::Release { net, element: None, .. } => self.net_text(*net),
            ObservedEvent::Change { net, element: Some(element), .. }
            | ObservedEvent::Force { net, element: Some(element), .. }
            | ObservedEvent::Release { net, element: Some(element), .. } => Cow::Owned(format!("{}[{element}]", self.nets[net.0 as usize])),
            ObservedEvent::Commit { instance, .. } => Cow::Borrowed(&self.instances[*instance as usize]),
            ObservedEvent::Record { instance, pin, .. } => self.stream(*instance, *pin),
        }
    }

    /// The order inside one microstep: by kind, then by name (its rank where it has one), then by statement.
    fn order<Bytes>(&self, a: &ObservedEvent<Bytes>, b: &ObservedEvent<Bytes>) -> Ordering {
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
            ObservedEvent::Force { at, bytes, .. } => ObserveObservation::Force { net: name, at, bytes },
            ObservedEvent::Release { at, .. } => ObserveObservation::Release { net: name, at },
        }
    }

    /// Writes the name of `event` into `out`, which it empties first, as `name` names it: once `out` has grown to the
    /// longest name, naming allocates nothing.
    pub fn write_name<Bytes>(&self, event: &ObservedEvent<Bytes>, out: &mut String) {
        self.named.fetch_add(1, AtomicOrdering::Relaxed);
        out.clear();
        match event {
            ObservedEvent::Change { net, element: None, .. }
            | ObservedEvent::Fire { net, .. }
            | ObservedEvent::Force { net, element: None, .. }
            | ObservedEvent::Release { net, element: None, .. } => match self.params.param(*net) {
                Some(place) => {
                    out.push_str(&place.block.path);
                    out.push('.');
                    out.push_str(&place.field.name);
                }
                None => out.push_str(&self.nets[net.0 as usize]),
            },
            ObservedEvent::Change { net, element: Some(element), .. }
            | ObservedEvent::Force { net, element: Some(element), .. }
            | ObservedEvent::Release { net, element: Some(element), .. } => {
                // writing into a `String` cannot fail
                let _ = write!(out, "{}[{element}]", self.nets[net.0 as usize]);
            }
            ObservedEvent::Commit { instance, .. } => out.push_str(&self.instances[*instance as usize]),
            ObservedEvent::Record { instance, pin, .. } => out.push_str(&self.stream(*instance, *pin)),
        }
    }

    /// How many observations these names have named since bind (a diagnostic: the engine names none while it runs).
    pub fn named_count(&self) -> u64 {
        self.named.load(AtomicOrdering::Relaxed)
    }
}

/// Where the bytes of one observation lie in an `ObservationBytes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteSpan {
    /// The first byte.
    start: usize,
    /// How many bytes.
    length: usize,
}

impl ByteSpan {
    /// One past the last byte.
    fn end(&self) -> usize {
        self.start + self.length
    }
}

/// The bytes of the changes and records a buffer holds, one arena: an observation holds a `ByteSpan` of it instead of a
/// vector of its own, so observing a change allocates nothing once the arena has grown to its steady size.
#[derive(Clone, Debug, Default)]
pub struct ObservationBytes {
    /// The bytes of every held observation, one after the other in the order they were made.
    bytes: Vec<u8>,
}

impl ObservationBytes {
    /// Copies `bytes` into the arena and says where.
    pub fn store(&mut self, bytes: &[u8]) -> ByteSpan {
        let span = ByteSpan { start: self.bytes.len(), length: bytes.len() };
        self.bytes.extend_from_slice(bytes);
        span
    }

    /// The bytes at `span`.
    pub fn get(&self, span: ByteSpan) -> &[u8] {
        &self.bytes[span.start..span.end()]
    }

    /// How many bytes the arena holds.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the arena holds no byte.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Keeps the first `length` bytes.
    fn truncate(&mut self, length: usize) {
        self.bytes.truncate(length);
    }

    /// Empties the arena, keeping its room.
    fn clear(&mut self) {
        self.bytes.clear();
    }
}

/// What the engine builds an observation of: a flag per net, a flag per record stream, and whether commits are
/// observed. Everything by default; a sink that reads less narrows it (the interest a sink states to the owner), and the
/// engine builds no observation of what is not watched; a force and a release of the host's are observed always. What the engine itself needs (the analog boundary, a host
/// watch, the dirty marks, a landing) never reads an observation, so a watch cannot take it away.
#[derive(Clone, Debug)]
pub struct WatchSet {
    /// Every net, every stream and the commits are watched, whatever the vectors hold.
    everything: bool,
    /// Per net, by id: whether its changes and firings are observed.
    nets: Vec<bool>,
    /// Per instance, per pin: whether the records made through the pin are observed.
    records: Vec<PinTables<bool>>,
    /// The watched params of param nets, and the param nets that hold one.
    params: HashSet<DigitalNetId>,
    /// Whether the commits of reactions are observed.
    commits: bool,
}

impl Default for WatchSet {
    fn default() -> WatchSet {
        WatchSet::everything()
    }
}

impl WatchSet {
    /// Watches everything: the default, and what a sink that states nothing reads.
    pub fn everything() -> WatchSet {
        WatchSet { everything: true, nets: Vec::new(), records: Vec::new(), params: HashSet::new(), commits: true }
    }

    /// Watches nothing.
    pub fn nothing() -> WatchSet {
        WatchSet { everything: false, nets: Vec::new(), records: Vec::new(), params: HashSet::new(), commits: false }
    }

    /// Watches the nets named `nets` (every net of the name), the record streams at the paths `streams`
    /// (`<instance path>.<pin>`), and the commits when `commits`, over the plan `names` belong to.
    pub fn selecting(names: &ObservationNames, nets: &[String], streams: &[String], commits: bool) -> WatchSet {
        let net_names: HashSet<&str> = nets.iter().map(String::as_str).collect();
        let stream_paths: HashSet<&str> = streams.iter().map(String::as_str).collect();
        let watched = net_names.iter().filter_map(|name| names.params.find_named(name));
        let params = watched.flat_map(|id| [Some(id), names.params.param(id).map(|place| place.block.net)]).flatten().collect();
        let nets = names.nets.iter().map(|name| net_names.contains(name.as_str())).collect();
        let mut records: Vec<PinTables<bool>> = names
            .instances
            .iter()
            .zip(&names.pins)
            .map(|(path, pins)| pins.map(|pin| stream_paths.contains(format!("{path}.{pin}").as_str())))
            .collect();
        for stream in &names.streams {
            if let Some(watched) = records.get_mut(stream.instance as usize).and_then(|table| table.get_mut(stream.pin)) {
                *watched = stream_paths.contains(stream.name.as_str());
            }
        }
        WatchSet { everything: false, nets, records, params, commits }
    }

    /// Whether the changes and firings of `net` are observed.
    pub fn watches_net(&self, net: DigitalNetId) -> bool {
        self.everything || self.nets.get(net.0 as usize).copied().unwrap_or_else(|| self.params.contains(&net))
    }

    /// Whether the records made through `pin` of the instance at `instance` are observed.
    pub fn watches_record(&self, instance: u32, pin: PinPlace) -> bool {
        self.everything || self.records.get(instance as usize).and_then(|pins| pins.get(pin)).copied().unwrap_or(false)
    }

    /// Whether the commits of reactions are observed.
    pub fn watches_commits(&self) -> bool {
        self.everything || self.commits
    }
}

/// An observation as the buffer holds it: its bytes are a span of the buffer's arena.
type StoredEvent = ObservedEvent<ByteSpan>;

impl StoredEvent {
    /// The event with its bytes borrowed from `arena`.
    fn lent<'a>(&self, arena: &'a ObservationBytes) -> ObservedEvent<&'a [u8]> {
        self.clone().with_bytes(|span| arena.get(span))
    }

    /// The event with its bytes copied out of `arena`.
    fn resolved(&self, arena: &ObservationBytes) -> ObservedEvent {
        self.clone().with_bytes(|span| arena.get(span).to_vec())
    }

    /// One past the last arena byte the event holds; 0 for an event with no bytes.
    fn bytes_end(&self) -> usize {
        match self {
            ObservedEvent::Change { bytes, .. } | ObservedEvent::Record { bytes, .. } | ObservedEvent::Force { bytes, .. } => bytes.end(),
            ObservedEvent::Fire { .. } | ObservedEvent::Commit { .. } | ObservedEvent::Release { .. } => 0,
        }
    }
}

/// The buffer: what the microstep in progress has seen, and what earlier ones sent on, by id; named only when it is
/// listed or drained. Only what its `WatchSet` watches is built.
#[derive(Clone, Debug, Default)]
pub struct ObservationBuffer {
    /// The names of the plan the events come from, set by the first push.
    names: Option<Arc<ObservationNames>>,
    /// What is observed.
    watch: WatchSet,
    /// The bytes of the held events.
    bytes: ObservationBytes,
    pending: Vec<StoredEvent>,
    done: Vec<StoredEvent>,
    /// How many observations `drain` has handed out.
    drained: usize,
    /// `done`, named, once `list` asked for it; emptied by every change of `done`.
    listed: OnceCell<Vec<ObserveObservation>>,
    /// The watched slices of the fused units, by state net.
    slices: SliceWatch,
}

impl ObservationBuffer {
    /// An empty buffer for observations of subsequent microsteps, watching everything.
    pub fn new() -> ObservationBuffer {
        ObservationBuffer::default()
    }

    /// An empty buffer that builds only what `watch` watches.
    pub fn with_watch(watch: WatchSet) -> ObservationBuffer {
        ObservationBuffer { watch, ..ObservationBuffer::default() }
    }

    /// Narrows (or widens) what the buffer builds from now on; what it holds stays.
    pub fn watch(&mut self, watch: WatchSet) {
        self.watch = watch;
        self.slices = SliceWatch::default();
    }

    /// What the buffer builds.
    pub fn watched(&self) -> &WatchSet {
        &self.watch
    }

    /// Empties the buffer as `new` makes it, keeping what it watches and the room it grew.
    pub fn clear(&mut self) {
        self.names = None;
        self.bytes.clear();
        self.pending.clear();
        self.done.clear();
        self.drained = 0;
        self.listed.take();
    }

    /// Records one observation of the current microstep, made over the plan `names` belong to.
    pub fn push(&mut self, names: &Arc<ObservationNames>, event: ObservedEvent) {
        let stored = event.with_bytes(|bytes| self.bytes.store(&bytes));
        self.hold(names, stored);
    }

    /// Observes a change of `net` (of `element` of an array net) to `bytes`, when `net` is watched.
    pub fn observe_change(&mut self, names: &Arc<ObservationNames>, net: DigitalNetId, element: Option<u64>, at: Instant, bytes: &[u8]) {
        if self.watch.watches_net(net) {
            let bytes = self.bytes.store(bytes);
            self.hold(names, ObservedEvent::Change { net, element, at, bytes });
        }
    }

    /// Whether a change of the param net `net` is observed: that of a param it holds.
    pub(crate) fn watches_block(&self, net: DigitalNetId) -> bool {
        self.watch.everything || self.watch.params.contains(&net)
    }

    /// Observes each watched param of `block` whose bytes differ between `before` and `after`, under the param's own id.
    pub(crate) fn observe_params(&mut self, names: &Arc<ObservationNames>, block: &ParamBlock, before: &[u8], after: &[u8], at: Instant) {
        for (position, field) in block.shape.fields().iter().enumerate() {
            let range = field.range();
            if before[range.clone()] != after[range.clone()] {
                self.observe_change(names, block.id(position), None, at, &after[range]);
            }
        }
    }

    /// Before a write of `net`, whose bytes are `before`: whether a watched slice of a fused unit lies in it, keeping
    /// `before` to compare with. A net that holds no watched slice costs one lookup.
    pub(crate) fn watches_slices_in(&mut self, fused: &FusedTable, net: DigitalNetId, before: &[u8]) -> bool {
        self.slices.prepare(fused, &self.watch, net, before)
    }

    /// After a write of `net` that changed it (`first`: its initial write), now `after`: observes each watched slice in
    /// it as its member net would be, under the member net's own id.
    pub(crate) fn observe_slices(&mut self, names: &Arc<ObservationNames>, net: DigitalNetId, first: bool, after: &[u8], at: Instant) {
        let watched = std::mem::take(&mut self.slices.by_state);
        for slice in watched.get(net.0 as usize).into_iter().flatten() {
            let range = slice.offset as usize..(slice.offset + slice.length) as usize;
            let now = &after[range.clone()];
            let initial = slice.initial.as_deref().filter(|_| first);
            if let Some(initial) = initial {
                let bytes = self.bytes.store(initial);
                self.hold(names, ObservedEvent::Change { net: slice.net, element: None, at, bytes });
            }
            let moved = match initial {
                Some(initial) => now != initial,
                None => (first && slice.defined) || now != &self.slices.before[range],
            };
            if moved {
                let bytes = self.bytes.store(now);
                self.hold(names, ObservedEvent::Change { net: slice.net, element: None, at, bytes });
            }
        }
        self.slices.by_state = watched;
    }

    /// Observes the firing of event net `net`, when it is watched.
    pub fn observe_fire(&mut self, names: &Arc<ObservationNames>, net: DigitalNetId, at: Instant) {
        if self.watch.watches_net(net) {
            self.hold(names, ObservedEvent::Fire { net, at });
        }
    }

    /// Observes a commit of statement `statement` of `reaction` of `instance`, when commits are watched.
    pub fn observe_commit(&mut self, names: &Arc<ObservationNames>, instance: u32, reaction: u32, statement: u32, made: Instant, due: Option<Instant>) {
        if self.watch.watches_commits() {
            self.hold(names, ObservedEvent::Commit { instance, reaction, statement, made, due });
        }
    }

    /// Observes the record `bytes` made through `pin` of `instance`, when that stream is watched.
    pub fn observe_record(&mut self, names: &Arc<ObservationNames>, site: RecordOrigin, at: Instant, bytes: &[u8]) {
        if self.watch.watches_record(site.instance, site.pin) {
            let bytes = self.bytes.store(bytes);
            let RecordOrigin { instance, pin, reaction, statement } = site;
            self.hold(names, ObservedEvent::Record { instance, pin, reaction, statement, at, bytes });
        }
    }

    /// Observes that the host forced `net` (its `element`, for an array net) to `bytes`, whatever is watched: what the
    /// host did to the design is always reported.
    pub fn observe_force(&mut self, names: &Arc<ObservationNames>, net: DigitalNetId, element: Option<u64>, at: Instant, bytes: &[u8]) {
        let bytes = self.bytes.store(bytes);
        self.hold(names, ObservedEvent::Force { net, element, at, bytes });
    }

    /// Observes that the host released `net` (its `element`, for an array net), whatever is watched.
    pub fn observe_release(&mut self, names: &Arc<ObservationNames>, net: DigitalNetId, element: Option<u64>, at: Instant) {
        self.hold(names, ObservedEvent::Release { net, element, at });
    }

    /// Holds `event` in the microstep in progress.
    fn hold(&mut self, names: &Arc<ObservationNames>, event: StoredEvent) {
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
            Some(names) => self.done.iter().map(|event| names.name(event.resolved(&self.bytes))).collect(),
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
        self.bytes.truncate(self.done.iter().map(StoredEvent::bytes_end).max().unwrap_or(0));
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
        let events = self.done.drain(..).map(|event| event.resolved(&self.bytes)).collect();
        if self.pending.is_empty() {
            self.bytes.clear();
        }
        events
    }

    /// Hands every finished observation to `visit` by id, in order, its bytes borrowed from the buffer, and forgets
    /// them, as `drain_events` does: a drain that builds no vector, so it allocates nothing.
    pub fn drain_each(&mut self, mut visit: impl FnMut(ObservedEvent<&[u8]>)) {
        self.drained += self.done.len();
        self.listed.take();
        for event in &self.done {
            visit(event.lent(&self.bytes));
        }
        self.done.clear();
        if self.pending.is_empty() {
            self.bytes.clear();
        }
    }

    /// The names the buffered events are named by, once something was pushed.
    pub fn names(&self) -> Option<&Arc<ObservationNames>> {
        self.names.as_ref()
    }
}

/// A watched slice: its member net, its range in its state net, its initial value and whether a function writes it.
#[derive(Clone, Debug)]
struct WatchedSlice {
    /// The member net the slice is observed as.
    net: DigitalNetId,
    /// Its first byte in the state net.
    offset: u32,
    /// Its length.
    length: u32,
    /// Its initial value, observed at the state net's initial write.
    initial: Option<Vec<u8>>,
    /// Whether a function of the unit writes it (a slot of `derived`): with no initial value, its first write is its
    /// initial value, a change whatever the bytes (part III 8.2.21), as its member net's is.
    defined: bool,
}

/// Per state net of the fused units, the slices the buffer's `WatchSet` watches, built at the first write after the
/// watch is set; and the bytes of the state net before the write in progress.
#[derive(Clone, Debug, Default)]
struct SliceWatch {
    /// Whether `by_state` holds the slices of the current watch.
    built: bool,
    /// Per net id, the watched slices it holds.
    by_state: Vec<Vec<WatchedSlice>>,
    /// The bytes of the state net before the write in progress.
    before: Vec<u8>,
}

impl SliceWatch {
    /// The watched slices of every state net of `fused`.
    fn build(&mut self, fused: &FusedTable, watch: &WatchSet, nets: usize) {
        self.by_state = vec![Vec::new(); nets];
        for (state, watched) in self.by_state.iter_mut().enumerate() {
            let held = fused.slices_in(DigitalNetId(state as u32)).filter(|slice| watch.watches_net(slice.net));
            watched.extend(held.map(|slice| WatchedSlice {
                net: slice.net,
                offset: slice.offset,
                length: slice.length,
                initial: slice.initial.clone(),
                defined: slice.mask_bit.is_none(),
            }));
        }
        self.built = true;
    }

    /// Whether `net` holds a watched slice; if so, keeps `before`.
    fn prepare(&mut self, fused: &FusedTable, watch: &WatchSet, net: DigitalNetId, before: &[u8]) -> bool {
        if !fused.holds_units() {
            return false;
        }
        if !self.built {
            self.build(fused, watch, fused.net_count());
        }
        let watching = self.by_state.get(net.0 as usize).is_some_and(|watched| !watched.is_empty());
        if watching {
            self.before.clear();
            self.before.extend_from_slice(before);
        }
        watching
    }
}

/// Where a record was made: the instance's position, the pin of the stream, and the reaction and statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordOrigin {
    /// The position of the instance in the plan.
    pub instance: u32,
    /// The pin of the instance the record stream is.
    pub pin: PinPlace,
    /// The reaction index that made the record.
    pub reaction: u32,
    /// The statement index in the reaction's writes.
    pub statement: u32,
}

/// Two buffers are equal when they hold the same events at the same place; the names and the named copy are how a
/// buffer shows them.
impl PartialEq for ObservationBuffer {
    fn eq(&self, other: &ObservationBuffer) -> bool {
        let resolved = |buffer: &ObservationBuffer, events: &[StoredEvent]| events.iter().map(|event| event.resolved(&buffer.bytes)).collect::<Vec<_>>();
        resolved(self, &self.pending) == resolved(other, &other.pending)
            && resolved(self, &self.done) == resolved(other, &other.done)
            && self.drained == other.drained
    }
}
