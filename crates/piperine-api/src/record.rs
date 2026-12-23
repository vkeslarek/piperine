//! `Record`: an `emit` record as the host receives it; `Streams`, which decodes the solver's
//! record observations into records; and `RecordDelivery`, which hands each one to the run's `RunSink` as
//! the solver delivers it (contract D1, D2, D7).
//!
//! A record names its site: `ObservationKind::Record { site: Some((reaction, statement)), bytes }`
//! on the pin path `<instance path>.<stream>`. `Ir::record_at` gives the instance and the site;
//! the site's `emit` statement gives the fields in source order; each value field is read from
//! the bytes through the stream's `RecordLayout` (a carrier of the field's type at its offset,
//! the value only), each text field is the site's literal, which never crosses the
//! ABI. A record is never paired with a commit by order. A record with no site has every
//! value field of its stream and no text field.

mod host_force;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use piperine_ir::{EmitField, Ir, ReservedField, ReservedStream, Statement, StatementId, Stream};
use piperine_plan::RecordLayout;
use piperine_solver::protocol::{SideAnalysisKind, SideObservation, ObservationKind, Sink, SinkInterest};

use crate::composite::{CellShape, CompositeCell};
use crate::external_records::{ExternalDelivery, ExternalRecords};
use crate::failure::Failure;
use crate::recorder::Recorder;
use crate::run_sink::RunSink;
use crate::table::TableCell;

/// One `emit` record: when, which instance's site, which stream, and its fields in source
/// order.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Simulation time of the observation.
    pub time: f64,
    /// Path of the emitting instance.
    pub instance: String,
    /// Name of the emitted stream.
    pub stream: String,
    /// Named fields in source order.
    pub fields: Vec<(String, RecordField)>,
    /// The Newton iteration that wrote the record: `Some` for a trace (`emit` in `analog`, §19 rule
    /// 3), `None` for the record of a reaction.
    pub iteration: Option<u32>,
    /// The analysis that wrote the record, when the solver says which.
    pub analysis: Option<SideAnalysisKind>,
}

impl Record {
    /// A record with no field, at time 0: what `Streams::decode_into` fills.
    pub(crate) fn empty() -> Record {
        Record { time: 0.0, instance: String::new(), stream: String::new(), fields: Vec::new(), iteration: None, analysis: None }
    }

    /// Whether the field `name` is the `bool` true on this record: a `sim` record's `finish` or
    /// `failed`.
    pub fn holds(&self, name: &str) -> bool {
        self.fields.iter().any(|(field, value)| field == name && *value == RecordField::Bool(true))
    }
}

/// The value of one field of a record.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordField {
    /// A real-valued field.
    Real(f64),
    /// A boolean field.
    Bool(bool),
    /// An integer field.
    Integer(i128),
    /// An `f16`, `f32` or `f128`, exact.
    Float(crate::number_cell::FloatCell),
    /// An integer wider than 64 bits, exact.
    Wide(crate::number_cell::WideCell),
    /// A text literal of the site.
    Text(String),
    /// The name of the variant an enum with no payload holds.
    Variant(String),
    /// A tuple, an array, a struct, an enum or an `Option`: the tree of its parts.
    Composite(Box<CompositeCell>),
}

/// The fields of a record filled in place, in order: each entry keeps the room of its name and of its text, so decoding
/// the records of one site again and again allocates nothing once the record has grown.
struct RecordFill<'r> {
    /// The fields being filled.
    fields: &'r mut Vec<(String, RecordField)>,
    /// How many fields were filled.
    filled: usize,
}

impl<'r> RecordFill<'r> {
    /// Starts filling `fields` from the first.
    fn new(fields: &'r mut Vec<(String, RecordField)>) -> RecordFill<'r> {
        RecordFill { fields, filled: 0 }
    }

    /// The next entry, its name set to `name`.
    fn next(&mut self, name: &str) -> &mut RecordField {
        if self.filled == self.fields.len() {
            self.fields.push((String::new(), RecordField::Bool(false)));
        }
        let (field, value) = &mut self.fields[self.filled];
        field.clear();
        field.push_str(name);
        self.filled += 1;
        value
    }

    /// The next field: `name`, holding `value`.
    fn value(&mut self, name: &str, value: RecordField) {
        *self.next(name) = value;
    }

    /// The next field: `name`, holding the text literal `text` (in the room of the text the entry held, if any).
    fn text(&mut self, name: &str, text: &str) {
        match self.next(name) {
            RecordField::Text(held) => {
                held.clear();
                held.push_str(text);
            }
            other => *other = RecordField::Text(text.to_string()),
        }
    }

    /// Drops the entries past the ones filled.
    fn finish(self) {
        self.fields.truncate(self.filled);
    }
}

/// The record streams of a design, by pin path, each with the layout of its bytes.
#[derive(Debug, Clone)]
pub struct Streams {
    ir: Arc<Ir>,
    /// `<instance path>.<stream>` to the instance path, the stream and its layout.
    pins: HashMap<String, (String, Stream, RecordLayout)>,
    /// The pin paths `decode` gives records for; `None` keeps every stream.
    kept: Option<HashSet<String>>,
    /// `<instance path>.trace:<k>` to the instance path, the site and the site's stream, for every
    /// trace site (`emit` in `analog`).
    traces: HashMap<String, (String, u32, String)>,
    /// Per pin path, the `emit` statement of each site `(reaction, statement)` that writes the pin's stream: what
    /// `Ir::record_at` finds, found once.
    sites: HashMap<String, HashMap<(u32, u32), StatementId>>,
    /// The record streams of the extern devices, read from their descriptors once the design is compiled.
    external: ExternalRecords,
}

impl Streams {
    /// Every stream of every instance of `ir`.
    pub fn of(ir: Arc<Ir>) -> Streams {
        let mut pins = HashMap::new();
        let mut traces = HashMap::new();
        for instance in ir.instances() {
            for (site, trace) in instance.body().traces().iter().enumerate() {
                if let Some(stream) = instance.body().streams().get(trace.stream as usize) {
                    traces.insert(format!("{}.trace:{site}", instance.path()), (instance.path().to_string(), site as u32, stream.name.clone()));
                }
            }
            for stream in instance.body().streams() {
                // `check()` refuses a stream field no carrier holds, so every checked stream has
                // a layout
                if let Some(layout) = RecordLayout::in_ir(&ir, stream) {
                    pins.insert(format!("{}.{}", instance.path(), stream.name), (instance.path().to_string(), stream.clone(), layout));
                }
            }
        }
        let sites = Streams::sites_of(&ir);
        Streams { ir, pins, kept: None, traces, sites, external: ExternalRecords::default() }
    }

    /// Per pin path, the `emit` of each site that writes the pin's stream, for every instance with a stream.
    fn sites_of(ir: &Ir) -> HashMap<String, HashMap<(u32, u32), StatementId>> {
        let mut sites: HashMap<String, HashMap<(u32, u32), StatementId>> = HashMap::new();
        for instance in ir.instances() {
            let body = instance.body();
            if body.streams().is_empty() {
                continue;
            }
            for reaction in 0..body.reactions().len() as u32 {
                for (statement, id) in body.reaction_statements(reaction).into_iter().enumerate() {
                    let Statement::Emit { stream, .. } = ir.statement(id) else { continue };
                    let Some(stream) = body.streams().get(*stream as usize) else { continue };
                    sites.entry(format!("{}.{}", instance.path(), stream.name)).or_default().insert((reaction, statement as u32), id);
                }
            }
        }
        sites
    }

    /// Whether the design has an extern device, whose streams its library gives: until `add_external` takes them, `keep` would
    /// refuse their names.
    pub(crate) fn awaits_external(&self) -> bool {
        self.ir.bodies().any(|body| body.external().is_some())
    }

    /// Takes the record streams of the design's extern devices, known once it is compiled.
    pub(crate) fn add_external(&mut self, external: ExternalRecords) {
        self.external = external;
    }

    /// The record streams of the extern devices the run reads: every one when no stream is kept, else the kept ones.
    pub(crate) fn external_read(&self) -> ExternalRecords {
        self.external.kept(|path| self.kept.as_ref().is_none_or(|kept| kept.contains(path)))
    }

    /// The pin path `<instance path>.<stream>` of every stream of the design, sorted: an extern device's among them once
    /// the design is compiled.
    pub fn paths(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = self.pins.keys().chain(self.external.paths()).map(String::as_str).collect();
        paths.sort_unstable();
        paths
    }

    /// Keeps only the streams `entries` name: an entry is a stream's name,
    /// which keeps that stream of every instance, or one stream's full path
    /// `<instance path>.<stream>`. No entry keeps every stream. An entry that matches no stream
    /// of the design is `E0801`.
    pub fn keep(&mut self, entries: &[String]) -> Result<(), Failure> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut kept = HashSet::new();
        for entry in entries {
            kept.extend(self.pins_named(entry)?);
        }
        self.kept = Some(kept);
        Ok(())
    }

    /// The pin paths of the streams `entry` names: a stream's name, of every instance, or one stream's full path. `E0801` when
    /// it names none.
    pub(crate) fn pins_named(&self, entry: &str) -> Result<Vec<String>, Failure> {
        let mut matched: Vec<&String> = self.pins.iter().filter(|(pin, (_, stream, _))| *pin == entry || stream.name == entry).map(|(pin, _)| pin).collect();
        matched.extend(self.external.paths().filter(|path| *path == entry || self.external.stream_name(path) == Some(entry)));
        if matched.is_empty() {
            let message = format!("`{entry}` names no record stream of the design: the streams are {}", self.paths().join(", "));
            return Err(Failure::Host { code: "E0801", message });
        }
        Ok(matched.into_iter().cloned().collect())
    }

    /// Whether a reaction or an extern device writes the stream at `path`, so its records have an instant; the traces of
    /// `analog` have none.
    pub(crate) fn has_instant(&self, path: &str) -> bool {
        self.sites.contains_key(path) || self.external.stream_name(path).is_some()
    }

    /// The record `o` holds, of a stream the run keeps or not, a force and a release of the host among them; `None` when it is
    /// no record.
    pub(crate) fn decode_any(&self, o: &SideObservation) -> Option<Result<Record, Failure>> {
        match &o.kind {
            ObservationKind::Force { bytes } => return Some(self.force_record(o, bytes)),
            ObservationKind::Release => return Some(self.release_record(o)),
            _ => {}
        }
        let ObservationKind::Record { site, bytes } = &o.kind else { return None };
        let mut record = Record::empty();
        let decoded = self.record_into(o, *site, bytes, &mut record);
        record.analysis = Some(o.analysis);
        Some(decoded.map(|()| record))
    }

    /// The pin paths whose records the run reads: every stream when none is kept, else the kept ones and the `sim`
    /// streams, whose `finish` ends the run whatever streams the host asked for (`finish_of`). Sorted.
    pub fn read_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .pins
            .iter()
            .filter(|(pin, (_, stream, _))| ReservedStream::Simulation.is(&stream.name) || self.kept.as_ref().is_none_or(|kept| kept.contains(*pin)))
            .map(|(pin, _)| pin.clone())
            .collect();
        paths.extend(self.external_read().paths().cloned());
        paths.sort_unstable();
        paths
    }

    /// Whether the run reads the trace records of the analog side: a trace is delivered only for a stream the run keeps.
    pub fn reads_traces(&self) -> bool {
        self.kept.as_ref().is_some_and(|kept| self.traces.values().any(|(instance, _, stream)| kept.contains(&format!("{instance}.{stream}"))))
    }

    /// The record `o` holds; `None` when `o` is no record. A force and a release of the host are records of `sim`.
    /// A record of a pin no stream has, of a site that is no `emit` of that stream, or of bytes that are not its layout's size is a
    /// `Failure`, never a guessed or truncated record.
    pub fn decode(&self, o: &SideObservation) -> Option<Result<Record, Failure>> {
        let mut record = Record::empty();
        self.decode_into(o, &mut record).map(|decoded| decoded.map(|()| record))
    }

    /// As `decode`, into `record`, whose room it reuses: decoding a record with no composite or variant field
    /// allocates nothing once `record` has grown. `record` is left as it was when `o` is no record.
    pub(crate) fn decode_into(&self, o: &SideObservation, record: &mut Record) -> Option<Result<(), Failure>> {
        if let ObservationKind::Trace { iteration, bytes } = &o.kind {
            return self.trace(o, *iteration, bytes).map(|decoded| decoded.map(|trace| *record = trace));
        }
        // what the host forces and releases is recorded whatever streams the run names (§19 rule 15)
        if let ObservationKind::Force { bytes } = &o.kind {
            return Some(self.force_record(o, bytes).map(|forced| *record = forced));
        }
        if let ObservationKind::Release = &o.kind {
            return Some(self.release_record(o).map(|released| *record = released));
        }
        let ObservationKind::Record { site, bytes } = &o.kind else { return None };
        if self.kept.as_ref().is_some_and(|kept| !kept.contains(&o.path)) {
            return None;
        }
        let decoded = self.record_into(o, *site, bytes, record);
        record.analysis = Some(o.analysis);
        Some(decoded)
    }

    /// The record of a `TRACE` write `o` (Newton iteration `iteration`): the site's stream and
    /// fields, read through the watch's layout (a presence byte, then the stream's record). `None`
    /// unless the run names the stream (`streams`): a trace is a debugging surface the host asks for
    /// (Q5); a trace of a site the design lacks, or of the wrong size, is a `Failure`.
    fn trace(&self, o: &SideObservation, iteration: u32, bytes: &[u8]) -> Option<Result<Record, Failure>> {
        let (instance, site, stream_name) = self.traces.get(&o.path)?;
        let stream_pin = format!("{instance}.{stream_name}");
        // a trace is delivered only for a stream the run names
        if !self.kept.as_ref().is_some_and(|kept| kept.contains(&stream_pin)) {
            return None;
        }
        Some(self.trace_record(o, iteration, instance, *site, &stream_pin, bytes))
    }

    /// Validates and decodes a trace watch into a record for its stream and site.
    fn trace_record(&self, o: &SideObservation, iteration: u32, instance: &str, site: u32, stream_pin: &str, bytes: &[u8]) -> Result<Record, Failure> {
        let refused = |why: String| Failure::Backend(format!("a trace on `{}` at {}: {why}", o.path, o.time));
        let (_, stream, layout) = self.pins.get(stream_pin).ok_or_else(|| refused("no stream of the design has that path".into()))?;
        let start = layout.trace_start() as usize;
        if bytes.len() != layout.trace_size() as usize || bytes.first().is_none_or(|present| *present == 0) {
            return Err(refused(format!("{} bytes where the watch's layout holds {} and a set presence byte", bytes.len(), layout.trace_size())));
        }
        let record = &bytes[start..];
        let body = self.ir.instance_at(instance).ok_or_else(|| refused("no instance of the design has that path".into()))?.body();
        let value = |field: u32| -> Result<(String, RecordField), Failure> {
            let f = stream.fields.get(field as usize).ok_or_else(|| refused(format!("no value field {field}")))?;
            let (offset, carrier) = &layout.fields[field as usize];
            let slice = &record[*offset as usize..(offset + carrier.size()) as usize];
            let cell = match CellShape::of(&self.ir, &f.value_type) {
                Some(shape) if !matches!(shape, CellShape::Scalar(_)) => shape.decode(slice)?,
                _ => TableCell::decode(&self.ir.carried(&f.value_type), slice)?,
            };
            Ok((f.name.clone(), RecordField::of(cell)?))
        };
        let mut fields = (0..stream.fields.len() as u32).map(value).collect::<Result<Vec<_>, Failure>>()?;
        fields.extend(body.trace_texts(site).into_iter().map(|(name, text)| (name.to_string(), RecordField::Text(text.to_string()))));
        Ok(Record { time: o.time, instance: instance.to_string(), stream: stream.name.clone(), fields, iteration: Some(iteration), analysis: Some(o.analysis) })
    }

    /// The instant of `o` when it is a `sim` record whose `finish` is true, whether or not the run
    /// keeps the `sim` stream: a model's `finish()` ends the run whatever streams the host asked for.
    pub fn finish_of(&self, o: &SideObservation) -> Option<f64> {
        let ObservationKind::Record { site, bytes } = &o.kind else { return None };
        let (_, stream, _) = self.pins.get(&o.path)?;
        if !ReservedStream::Simulation.is(&stream.name) {
            return None;
        }
        let mut record = Record::empty();
        self.record_into(o, *site, bytes, &mut record).ok()?;
        record.holds(ReservedField::Finish.name()).then_some(record.time)
    }

    /// Validates and decodes record bytes into `record`, including the site's literal fields when available.
    fn record_into(&self, o: &SideObservation, site: Option<(u32, u32)>, bytes: &[u8], record: &mut Record) -> Result<(), Failure> {
        let refused = |why: String| Failure::Backend(format!("a record on `{}` at {}: {why}", o.path, o.time));
        let (instance, stream, layout) = self.pins.get(&o.path).ok_or_else(|| refused("no stream of the design has that path".into()))?;
        if bytes.len() != layout.size as usize {
            return Err(refused(format!("{} bytes where the stream's layout holds {}", bytes.len(), layout.size)));
        }
        let value = |field: u32| -> Result<(&str, RecordField), Failure> {
            let f = stream.fields.get(field as usize).ok_or_else(|| refused(format!("no value field {field}")))?;
            let (offset, carrier) = &layout.fields[field as usize];
            let slice = &bytes[*offset as usize..(offset + carrier.size()) as usize];
            let cell = match CellShape::of(&self.ir, &f.value_type) {
                Some(shape) if !matches!(shape, CellShape::Scalar(_)) => shape.decode(slice)?,
                _ => TableCell::decode(&self.ir.carried(&f.value_type), slice)?,
            };
            Ok((f.name.as_str(), RecordField::of(cell)?))
        };
        let mut fill = RecordFill::new(&mut record.fields);
        match site {
            Some((reaction, statement)) => {
                let id = self.sites.get(&o.path).and_then(|sites| sites.get(&(reaction, statement))).ok_or_else(|| {
                    refused(format!("statement {statement} of reaction {reaction} is no `emit` of `{}`", stream.name))
                })?;
                let Statement::Emit { fields, .. } = self.ir.statement(*id) else { return Err(refused("the site is no `emit`".into())) };
                for f in fields {
                    match f {
                        EmitField::Value { field, .. } => {
                            let (name, decoded) = value(*field)?;
                            fill.value(name, decoded);
                        }
                        EmitField::Text { name, text } => fill.text(name, text),
                    }
                }
            }
            None => {
                for field in 0..stream.fields.len() as u32 {
                    let (name, decoded) = value(field)?;
                    fill.value(name, decoded);
                }
            }
        }
        fill.finish();
        record.time = o.time;
        record.instance.clear();
        record.instance.push_str(instance);
        record.stream.clear();
        record.stream.push_str(&stream.name);
        record.iteration = None;
        record.analysis = None;
        Ok(())
    }
}

impl Record {
    /// Whether this is a passing check: a record of the reserved `checks` stream whose `pass`
    /// is true. A failing check and a `target` (which has no `pass`) are not.
    pub fn is_passing_check(&self) -> bool {
        ReservedStream::Checks.is(&self.stream) && self.fields.iter().any(|(name, field)| ReservedField::Pass.is(name) && *field == RecordField::Bool(true))
    }
}

impl RecordField {
    /// Converts a decoded table cell to a record field, rejecting absent cells.
    fn of(cell: TableCell) -> Result<RecordField, Failure> {
        Ok(match cell {
            TableCell::Real(v) => RecordField::Real(v),
            TableCell::Bool(v) => RecordField::Bool(v),
            TableCell::Integer(v) => RecordField::Integer(v),
            TableCell::Float(v) => RecordField::Float(v),
            TableCell::Wide(v) => RecordField::Wide(v),
            TableCell::Text(v) => RecordField::Variant(v),
            TableCell::Composite(v) => RecordField::Composite(v),
            TableCell::Absent => return Err(Failure::Backend("a record field decoded from its bytes is a value, never the absent cell".into())),
        })
    }
}

/// The solver's sink of a session's run, which borrows the host's for the call: each record decoded and handed to it as
/// it is delivered, each change of a net to the recorder of the run's table; the first record
/// that cannot be decoded is kept for the run to report.
pub(crate) struct RecordDelivery<'s> {
    pub(crate) streams: Arc<Streams>,
    /// The host's sink, or the records file that hands each record on to it.
    pub(crate) sink: &'s mut dyn RunSink,
    pub(crate) failure: Rc<RefCell<Option<Failure>>>,
    /// The recorder of a transient's rows, which holds the nets as they change.
    pub(crate) recorder: Option<Rc<RefCell<Recorder>>>,
    /// The instant of the last `sim` record whose `finish` is known true: where the run ended
    /// by its own model's decision.
    pub(crate) finished: Rc<RefCell<Option<f64>>>,
    /// The record each delivered one is decoded into, reused from record to record.
    pub(crate) decoded: Record,
    /// The records of the extern devices, each stamped at the instant its commit comes due.
    pub(crate) external: ExternalDelivery,
}

impl Sink for RecordDelivery<'_> {
    /// The printed nets of the run's recorder, the record streams it keeps and, when the run keeps a stream a trace writes,
    /// the traces: nothing else reaches `observe`'s decoding or the recorder.
    fn interest(&self) -> SinkInterest {
        let nets = self.recorder.as_ref().map(|recorder| recorder.borrow().printed_paths()).unwrap_or_default();
        let mut streams = self.streams.read_paths();
        streams.extend(self.external.watched_paths().cloned());
        SinkInterest::Selected { nets, streams, traces: self.streams.reads_traces(), commits: self.external.reads_commits() }
    }

    fn observe(&mut self, o: &SideObservation) {
        // a change with bytes is a net taking a value; one with none is an event firing
        if let (Some(recorder), ObservationKind::Change { bytes }) = (&self.recorder, &o.kind) {
            if !bytes.is_empty() {
                recorder.borrow_mut().change(&o.path, o.time, bytes);
            }
        }
        match self.external.take(o, &mut self.decoded) {
            Some(Ok(true)) => return self.sink.record(&self.decoded),
            Some(Ok(false)) => return,
            Some(Err(failure)) => {
                self.failure.borrow_mut().get_or_insert(failure);
                return;
            }
            None => {}
        }
        if let Some(at) = self.streams.finish_of(o) {
            *self.finished.borrow_mut() = Some(at);
        }
        match self.streams.decode_into(o, &mut self.decoded) {
            Some(Ok(())) => self.sink.record(&self.decoded),
            Some(Err(failure)) => {
                self.failure.borrow_mut().get_or_insert(failure);
            }
            None => {}
        }
    }
}
