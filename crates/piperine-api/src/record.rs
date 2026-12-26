//! `Record`: an `emit` record as the host receives it; `Streams`, which decodes the solver's
//! record observations into records; and `RecordDelivery`, which hands each one to the run's `RunSink` as
//! the solver delivers it (contract D1, D2, D7).
//!
//! A record names its site: `ObservationKind::Record { site: Some((reaction, statement)), bytes }`
//! on the pin path `<instance path>.<pin>` (`Stream::pin`). `Ir::record_at` gives the instance and the site;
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

use piperine_abi::raw::leaf;
use piperine_ir::{EmitField, Ir, ReservedField, ReservedStream, Statement, StatementId, Stream, ValueType};
use piperine_plan::{PinLayout, RecordLayout, TraceLog};
use piperine_solver::protocol::{RecordGradient, SideAnalysisKind, SideObservation, ObservationKind, Sink, SinkInterest};

use crate::composite::{CellShape, CompositeCell};
use crate::external_records::{ExternalDelivery, ExternalRecords};
use crate::failure::Failure;
use crate::gradients::{RealField, SharedEntries};
use crate::recorder::Recorder;
use crate::render_number::RenderNumber;
use crate::run_sink::RunSink;
use crate::table::TableCell;
use crate::verdict::{RunVerdict, Verdict};

/// The point of a `dc` sweep a record was written at (§19 rule 1): the swept param and its value there.
#[derive(Debug, Clone, PartialEq)]
pub struct SweptPoint {
    /// The full path of the swept param: the first column of the run's table.
    pub name: Arc<str>,
    /// The value the param has at the point.
    pub value: f64,
}

/// One `emit` record: when (the time of its point and the microstep), which instance's site, which stream, and its
/// fields in source order (§19 rule 1).
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Simulation time of the observation; `None` at a point of a `dc` sweep, which has no time.
    pub time: Option<f64>,
    /// The point of the `dc` sweep that wrote the record; `None` for a record of any other analysis.
    pub point: Option<SweptPoint>,
    /// The microstep of the instant at `time` in which the record was written; 0 for a record the analog side writes.
    pub microstep: u32,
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
    /// Where the run was when the record was written, as a record line prints it: the time, or `<swept param>=<value>` at a point
    /// of a `dc` sweep.
    pub fn stamp(&self) -> String {
        Record::stamp_of(self.time, self.point.as_ref())
    }

    /// The stamp of an observation at `time`, or at `point` of a sweep, which has no time.
    pub(crate) fn stamp_of(time: Option<f64>, point: Option<&SweptPoint>) -> String {
        let number = |value: f64| RenderNumber::text(&TableCell::Real(value));
        match (point, time) {
            (Some(point), _) => format!("{}={}", point.name, number(point.value)),
            (None, Some(time)) => number(time),
            (None, None) => String::new(),
        }
    }

    /// A record with no field, at time 0: what `Streams::decode_into` fills.
    pub(crate) fn empty() -> Record {
        Record { time: Some(0.0), point: None, microstep: 0, instance: String::new(), stream: String::new(), fields: Vec::new(), iteration: None, analysis: None }
    }

    /// The analysis that wrote the record, by the name a request has for it: `op` for any equilibrium solve, or `transient`.
    pub fn analysis_name(&self) -> Option<&'static str> {
        self.analysis.map(|analysis| match analysis {
            SideAnalysisKind::OperatingPoint => "op",
            SideAnalysisKind::Transient => "transient",
        })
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
    /// A text: a literal of the site, or the leaf a choice made at run time selected (§22.9.1 rule 3).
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

/// A stream of one instance: whose code writes it, and the layout of its bytes.
#[derive(Debug, Clone)]
struct StreamPin {
    /// The path of the instance of the body that holds the stream.
    instance: String,
    /// The path of the instance whose code writes it (`Stream::writer`).
    writer: String,
    /// The stream.
    stream: Stream,
    /// The layout of its records.
    layout: RecordLayout,
}

/// The record streams of a design, by pin path, each with the layout of its bytes.
#[derive(Debug, Clone)]
pub struct Streams {
    ir: Arc<Ir>,
    /// The stream of each pin path, `<instance path>.<pin>` (`Stream::pin`).
    pins: HashMap<String, StreamPin>,
    /// The pin paths `decode` gives records for; `None` keeps every stream.
    kept: Option<HashSet<String>>,
    /// `<instance path>.trace:<k>` to the path of the instance of the body, the site and the site's stream in that body, for every
    /// trace site (`emit` in `analog`).
    traces: HashMap<String, (String, u32, String)>,
    /// `<instance path>.trace:log` to the instance path and the layout of its log, for every instance whose loops write traces.
    logs: HashMap<String, (String, Arc<TraceLog>)>,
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
        let mut logs = HashMap::new();
        // instances of one body share its log
        let mut known: HashMap<usize, Option<Arc<TraceLog>>> = HashMap::new();
        for instance in ir.instances() {
            let log = known.entry(instance.body().id().index()).or_insert_with(|| TraceLog::of(instance.body()).map(Arc::new));
            if let Some(log) = log {
                logs.insert(format!("{}.{}", instance.path(), TraceLog::NAME), (instance.path().to_string(), log.clone()));
            }
            for (site, trace) in instance.body().traces().iter().enumerate() {
                if let Some(stream) = instance.body().streams().get(trace.stream as usize) {
                    traces.insert(format!("{}.trace:{site}", instance.path()), (instance.path().to_string(), site as u32, stream.pin()));
                }
            }
            for stream in instance.body().streams() {
                // `check()` refuses a stream field no carrier holds, so every checked stream has
                // a layout
                if let Some(layout) = RecordLayout::in_ir(&ir, stream) {
                    pins.insert(format!("{}.{}", instance.path(), stream.pin()), StreamPin { instance: instance.path().to_string(), writer: stream.writer(instance.path()), stream: stream.clone(), layout });
                }
            }
        }
        let sites = Streams::sites_of(&ir);
        Streams { ir, pins, kept: None, traces, logs, sites, external: ExternalRecords::default() }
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
                    sites.entry(format!("{}.{}", instance.path(), stream.pin())).or_default().insert((reaction, statement as u32), id);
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

    /// The record streams of the extern devices the run reads: every one when no stream is kept, else the kept ones and those
    /// of a reserved name.
    pub(crate) fn external_read(&self) -> ExternalRecords {
        self.external.kept(|path| self.keeps(path) || self.external.stream_name(path).is_some_and(Streams::is_reserved))
    }

    /// Whether the host is shown the stream at `path`: every stream when none is kept, else the kept ones.
    fn keeps(&self, path: &str) -> bool {
        self.kept.as_ref().is_none_or(|kept| kept.contains(path))
    }

    /// Whether the host is shown `record`, of the stream at `path`: one of a stream it keeps, and one that fails the verdict
    /// ([`Verdict::fails`]) whatever streams it keeps, as a warning is (§22.6.2 rule 3).
    pub(crate) fn shows(&self, path: &str, record: &Record) -> bool {
        self.keeps(path) || Verdict::fails(record)
    }

    /// Whether `name` is a stream a run reads whatever its host keeps: `sim` ends it, and `sim` and `checks` judge it.
    fn is_reserved(name: &str) -> bool {
        ReservedStream::ALL.iter().any(|reserved| reserved.is(name))
    }

    /// The path `<instance path>.<stream>` of every stream of the design, sorted: an extern device's among them once
    /// the design is compiled.
    pub fn paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self.pins.values().map(|pin| pin.stream.path(&pin.instance)).chain(self.external.paths().cloned()).collect();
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
    /// it names none; the reserved `sim` is a stream of every design, for the simulator and the host write it, and may have no pin.
    pub(crate) fn pins_named(&self, entry: &str) -> Result<Vec<String>, Failure> {
        let named = self.pins.iter().filter(|(_, pin)| pin.stream.name == entry || pin.stream.path(&pin.instance) == entry).map(|(path, _)| path.clone());
        let external = self.external.paths().filter(|path| *path == entry || self.external.stream_name(path) == Some(entry)).cloned();
        let mut matched: Vec<String> = named.chain(external).collect();
        matched.sort_unstable();
        if matched.is_empty() && !ReservedStream::Simulation.is(entry) {
            let message = format!("`{entry}` names no record stream of the design: the streams are {}", self.paths().join(", "));
            return Err(Failure::Host { code: "E0801", message });
        }
        Ok(matched)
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
            ObservationKind::Warning { code, message } => return Some(Ok(Streams::warning_record(o, code, message))),
            _ => {}
        }
        let ObservationKind::Record { site, bytes } = &o.kind else { return None };
        let mut record = Record::empty();
        let decoded = self.record_into(o, *site, bytes, &mut record);
        record.analysis = Some(o.analysis);
        Some(decoded.map(|()| record))
    }

    /// The pin paths whose records the run reads: every stream when none is kept, else the kept ones and the `sim`
    /// and `checks` streams, which end the run and judge it whatever streams the host asked for. Sorted.
    pub fn read_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .pins
            .iter()
            .filter(|(path, pin)| Streams::is_reserved(&pin.stream.name) || self.keeps(path))
            .map(|(path, _)| path.clone())
            .collect();
        paths.extend(self.external_read().paths().cloned());
        paths.sort_unstable();
        paths
    }

    /// Whether the run reads the trace records of the analog side: a trace is delivered only for a stream the run keeps.
    pub fn reads_traces(&self) -> bool {
        self.kept.as_ref().is_some_and(|kept| self.traces.values().any(|(instance, _, stream)| kept.contains(&format!("{instance}.{stream}"))))
    }

    /// The record `o` holds; `None` when `o` is no record, or one the host is not shown. A force and a release of the host are records of `sim`.
    /// A record of a pin no stream has, of a site that is no `emit` of that stream, or of bytes that are not its layout's size is a
    /// `Failure`, never a guessed or truncated record; so is an observation that holds several records, which [`Self::records`] reads.
    pub fn decode(&self, o: &SideObservation) -> Option<Result<Record, Failure>> {
        if self.logs.contains_key(&o.path) {
            let mut records = self.records(o);
            return match records.len() {
                0 | 1 => records.pop(),
                several => Some(Err(Failure::Backend(format!("the log `{}` at {} holds {several} records, read as one", o.path, o.time)))),
            };
        }
        let mut record = Record::empty();
        match self.decode_into(o, &mut record)? {
            Ok(shown) => shown.then_some(Ok(record)),
            Err(failure) => Some(Err(failure)),
        }
    }

    /// Every record `o` holds, in the order they were written: one evaluation of an `analog` block whose loops write traces gives
    /// them all in one observation (`TraceLog`), any other observation holds one at most. As [`Self::decode`] otherwise.
    pub fn records(&self, o: &SideObservation) -> Vec<Result<Record, Failure>> {
        match self.traces_of(o) {
            Some(Ok(traces)) => traces.iter().filter_map(|trace| self.decode(trace)).collect(),
            Some(Err(failure)) => vec![Err(failure)],
            None => self.decode(o).into_iter().collect(),
        }
    }

    /// The traces of the log `o`, each as the observation its site would give in a block with no loop, in order; `None` when `o` is
    /// no log.
    fn traces_of(&self, o: &SideObservation) -> Option<Result<Vec<SideObservation>, Failure>> {
        let ObservationKind::Trace { iteration, bytes } = &o.kind else { return None };
        let (instance, log) = self.logs.get(&o.path)?;
        let Some(records) = log.records(bytes) else {
            return Some(Err(Failure::Backend(format!("the log `{}` at {}: {} bytes that are not a log of its {}", o.path, o.time, bytes.len(), log.size))));
        };
        let trace = |(site, bytes): (u32, Vec<u8>)| SideObservation {
            path: format!("{instance}.trace:{site}"),
            analysis: o.analysis,
            time: o.time,
            microstep: o.microstep,
            kind: ObservationKind::Trace { iteration: *iteration, bytes },
        };
        Some(Ok(records.into_iter().map(trace).collect()))
    }

    /// As `decode`, into `record`, whose room it reuses: decoding a record with no composite or variant field
    /// allocates nothing once `record` has grown. Whether the host is shown it, for a record of `sim` or of `checks` is decoded
    /// whatever streams the run keeps: the verdict reads it. `None` when `o` is no record, or one of any other stream the run
    /// does not keep; `record` is then left as it was.
    pub(crate) fn decode_into(&self, o: &SideObservation, record: &mut Record) -> Option<Result<bool, Failure>> {
        if let ObservationKind::Trace { iteration, bytes } = &o.kind {
            return self.trace(o, *iteration, bytes).map(|decoded| decoded.map(|trace| {
                *record = trace;
                true
            }));
        }
        // a warning, and what the host forces and releases, are recorded whatever streams the run names (§19 rule 15)
        match &o.kind {
            ObservationKind::Warning { code, message } => {
                *record = Streams::warning_record(o, code, message);
                return Some(Ok(true));
            }
            ObservationKind::Force { .. } | ObservationKind::Release => {
                return self.decode_any(o).map(|decoded| decoded.map(|written| {
                    *record = written;
                    true
                }));
            }
            _ => {}
        }
        let ObservationKind::Record { site, bytes } = &o.kind else { return None };
        if !self.keeps(&o.path) && !self.pins.get(&o.path).is_some_and(|pin| Streams::is_reserved(&pin.stream.name)) {
            return None;
        }
        let decoded = self.record_into(o, *site, bytes, record);
        record.analysis = Some(o.analysis);
        Some(decoded.map(|()| self.shows(&o.path, record)))
    }

    /// The `sim` record of a run-time warning (§19 rule 15): delivered whatever streams the run names.
    fn warning_record(o: &SideObservation, code: &str, message: &str) -> Record {
        Streams::simulator_record(o, &o.path, &[("kind", "warning"), ("code", code), ("msg", message)])
    }

    /// A record of the simulator's own on `sim`, by `instance`: what it says, each field a text.
    fn simulator_record(o: &SideObservation, instance: &str, fields: &[(&str, &str)]) -> Record {
        let fields = fields.iter().map(|(name, text)| (name.to_string(), RecordField::Text(text.to_string()))).collect();
        Record { time: Some(o.time), point: None, microstep: o.microstep, instance: instance.to_string(), stream: ReservedStream::Simulation.name().to_string(), fields, iteration: None, analysis: Some(o.analysis) }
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
        let StreamPin { writer, stream, layout, .. } = self.pins.get(stream_pin).ok_or_else(|| refused("no stream of the design has that path".into()))?;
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
            Ok((f.name.clone(), self.field_of(&f.value_type, slice).map_err(|why| why.in_field(&f.name))?))
        };
        // a field whose text this site fixes is no field of the bytes: another site of the stream chose that one at run time
        let texts = body.trace_texts(site);
        let written = (0..stream.fields.len() as u32).filter(|field| stream.fields.get(*field as usize).is_none_or(|f| texts.iter().all(|(name, _)| *name != f.name)));
        let mut fields = written.map(value).collect::<Result<Vec<_>, Failure>>()?;
        fields.extend(texts.into_iter().map(|(name, text)| (name.to_string(), RecordField::Text(text.to_string()))));
        Ok(Record { time: Some(o.time), point: None, microstep: o.microstep, instance: writer.clone(), stream: stream.name.clone(), fields, iteration: Some(iteration), analysis: Some(o.analysis) })
    }

    /// The value of a record field of type `value_type` held in `slice`. A `str` chosen at run time is the text its index
    /// selects (ABI §1.7); an index past the design's table is a `Failure`.
    fn field_of(&self, value_type: &ValueType, slice: &[u8]) -> Result<RecordField, Failure> {
        let shape = CellShape::of(&self.ir, value_type);
        let cell = match shape {
            Some(shape) if !matches!(shape, CellShape::Scalar(_)) => shape.decode(slice)?,
            _ => TableCell::decode(&self.ir.carried(value_type), slice)?,
        };
        match (value_type, cell) {
            (ValueType::Text, TableCell::Text(text)) => Ok(RecordField::Text(text)),
            (_, cell) => RecordField::of(cell),
        }
    }

    /// The floats `record`, observed on the pin at `path`, holds, in the order of its fields: each part of a composite is one,
    /// and a part the value does not hold is none. One of an extern device or of a trace has no place, for no run carries its
    /// derivative.
    pub(crate) fn real_fields(&self, path: &str, record: &Record) -> Vec<RealField> {
        let pin = self.pins.get(path);
        let place = |name: &str| pin.and_then(|pin| pin.layout.fields.get(pin.stream.fields.iter().position(|field| field.name == name)?));
        record.fields.iter().flat_map(|(name, value)| Streams::reals_of(name, value, place(name))).collect()
    }

    /// The floats of the field `name` holding `value`, which is at `place` in the bytes of its record.
    fn reals_of(name: &str, value: &RecordField, place: Option<&(u32, PinLayout)>) -> Vec<RealField> {
        match (value, place) {
            (RecordField::Real(_), _) => vec![RealField { name: name.to_string(), leaf: place.map(|(offset, _)| *offset) }],
            (RecordField::Float(_), _) => vec![RealField { name: name.to_string(), leaf: None }],
            (RecordField::Composite(whole), _) => whole.leaves().into_iter().filter_map(|(part, cell)| Streams::real_part(name, &part, &cell, place)).collect(),
            _ => Vec::new(),
        }
    }

    /// The part `part` of the composite field `name`, holding `cell`, when it is a float.
    fn real_part(name: &str, part: &str, cell: &TableCell, place: Option<&(u32, PinLayout)>) -> Option<RealField> {
        let is_carried = match cell {
            TableCell::Real(_) => true,
            TableCell::Float(_) => false,
            _ => return None,
        };
        let leaf = match place.filter(|_| is_carried) {
            Some((offset, PinLayout::Composite(layout))) => layout.leaves().iter().find(|held| held.name == part && held.leaf == leaf::F64).map(|held| offset + held.offset),
            _ => None,
        };
        let name = if part.starts_with('[') { format!("{name}{part}") } else { format!("{name}.{part}") };
        Some(RealField { name, leaf })
    }

    /// The instant of `o` when it is a `sim` record whose `finish` is true, whether or not the run
    /// keeps the `sim` stream: a model's `finish()` ends the run whatever streams the host asked for.
    pub fn finish_of(&self, o: &SideObservation) -> Option<f64> {
        let ObservationKind::Record { site, bytes } = &o.kind else { return None };
        let StreamPin { stream, .. } = self.pins.get(&o.path)?;
        if !ReservedStream::Simulation.is(&stream.name) {
            return None;
        }
        let mut record = Record::empty();
        self.record_into(o, *site, bytes, &mut record).ok()?;
        record.holds(ReservedField::Finish.name()).then_some(o.time)
    }

    /// Validates and decodes record bytes into `record`, including the site's literal fields when available.
    fn record_into(&self, o: &SideObservation, site: Option<(u32, u32)>, bytes: &[u8], record: &mut Record) -> Result<(), Failure> {
        let refused = |why: String| Failure::Backend(format!("a record on `{}` at {}: {why}", o.path, o.time));
        let StreamPin { writer, stream, layout, .. } = self.pins.get(&o.path).ok_or_else(|| refused("no stream of the design has that path".into()))?;
        if bytes.len() != layout.size as usize {
            return Err(refused(format!("{} bytes where the stream's layout holds {}", bytes.len(), layout.size)));
        }
        let value = |field: u32| -> Result<(&str, RecordField), Failure> {
            let f = stream.fields.get(field as usize).ok_or_else(|| refused(format!("no value field {field}")))?;
            let (offset, carrier) = &layout.fields[field as usize];
            let slice = &bytes[*offset as usize..(offset + carrier.size()) as usize];
            Ok((f.name.as_str(), self.field_of(&f.value_type, slice).map_err(|why| why.in_field(&f.name))?))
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
        record.time = Some(o.time);
        record.point = None;
        record.microstep = o.microstep;
        record.instance.clear();
        record.instance.push_str(writer);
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
            TableCell::Text(v) | TableCell::Logic(v) => RecordField::Variant(v),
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
    /// The point a `dc` sweep is at, which stamps its records in place of a time; `None` in any other analysis.
    pub(crate) point: Rc<RefCell<Option<SweptPoint>>>,
    /// The record each delivered one is decoded into, reused from record to record.
    pub(crate) decoded: Record,
    /// Whether a warning of the run fails it (`--deny-warnings`): the record is delivered and the run reports it.
    pub(crate) deny_warnings: bool,
    /// The records of the extern devices, each stamped at the instant its commit comes due.
    pub(crate) external: ExternalDelivery,
    /// The verdict of the run, which reads every check and every `fatal`, those the host is not shown included.
    pub(crate) verdict: RunVerdict,
    /// The derivatives of the records the host is given; `None` for a run with no gradient.
    pub(crate) gradients: Option<SharedEntries>,
}

impl RecordDelivery<'_> {
    /// Judges the decoded record and, when the host is `shown` it, hands it to the host's sink, stamped with the point of the
    /// `dc` sweep that wrote it in place of a time. `path` is the pin the solver observed it on.
    fn deliver(&mut self, path: &str, shown: bool) {
        if let Some(point) = &*self.point.borrow() {
            self.decoded.time = None;
            self.decoded.point = Some(point.clone());
        }
        self.verdict.record(&self.decoded);
        if let Some(gradients) = self.gradients.as_ref().filter(|_| shown) {
            gradients.lent().open(&self.decoded, self.streams.real_fields(path, &self.decoded));
        }
        if shown {
            self.sink.record(&self.decoded);
        }
    }

    /// Delivers the records of extern devices that came due since the last call, whose stop was before them.
    pub(crate) fn deliver_released(&mut self) -> Result<(), Failure> {
        for record in self.external.released()? {
            let path = format!("{}.{}", record.instance, record.stream);
            let shown = self.streams.shows(&path, &record);
            self.decoded = record;
            self.deliver(&path, shown);
        }
        Ok(())
    }

    /// Hands the record `o` holds, when it holds one, to the run.
    fn deliver_record_of(&mut self, o: &SideObservation) {
        match self.streams.decode_into(o, &mut self.decoded) {
            Some(Ok(shown)) => self.deliver(&o.path, shown),
            Some(Err(failure)) => {
                self.failure.borrow_mut().get_or_insert(failure);
            }
            None => {}
        }
    }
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
        // the derivatives of a record come before anything else is observed
        if let Some(gradients) = &self.gradients {
            gradients.lent().close();
        }
        // a change with bytes is a net taking a value; one with none is an event firing
        if let (Some(recorder), ObservationKind::Change { bytes }) = (&self.recorder, &o.kind) {
            if !bytes.is_empty() {
                recorder.borrow_mut().change(&o.path, o.time, bytes);
            }
        }
        match self.external.take(o, &mut self.decoded) {
            Some(Ok(true)) => {
                let shown = self.streams.shows(&o.path, &self.decoded);
                return self.deliver(&o.path, shown);
            }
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
        if let (true, ObservationKind::Warning { code, message }) = (self.deny_warnings, &o.kind) {
            let at = self.point.borrow().as_ref().map_or_else(|| o.time.to_string(), |point| Record::stamp_of(None, Some(point)));
            let message = format!("`{}` at {at}: {message} (denied by --deny-warnings)", o.path);
            self.failure.borrow_mut().get_or_insert(Failure::Host { code: *code, message });
        }
        match self.streams.traces_of(o) {
            Some(Ok(traces)) => traces.iter().for_each(|trace| self.deliver_record_of(trace)),
            Some(Err(failure)) => {
                self.failure.borrow_mut().get_or_insert(failure);
            }
            None => self.deliver_record_of(o),
        }
    }

    fn record_gradient(&mut self, _record: &SideObservation, gradient: RecordGradient<'_>) {
        if let Some(gradients) = &self.gradients {
            gradients.lent().fill(gradient);
        }
    }
}
