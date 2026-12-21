//! `ExternalRecords`: the record streams of the extern devices of a compiled design, each read by the layout its device's
//! descriptor gives the pin (ABI §4.2 `RECORD_STREAM`, §1.6 `TEXT`), with no IR stream behind it; and `ExternalDelivery`,
//! which stamps each such record at the instant its commit comes due (the commit and the record of one site are observed
//! together, in the same order), and delivers none that never comes due or comes due after the analysis stops.

use std::collections::{HashMap, VecDeque};

use piperine_abi::raw::{discrete_pin_flag, leaf};
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_abi::shape::specification::{ShapeTables, Write};
use piperine_abi::shape::view::ShapeView;
use piperine_ir::Ir;
use piperine_plan::Modules;
use piperine_solver::protocol::{ObservationKind, SideObservation, Tick};

use crate::failure::Failure;
use crate::record::{ApiRecordField, Record};
use crate::session::ParamPath;

/// One field of a record stream's layout, as the descriptor gives it.
#[derive(Debug, Clone)]
struct ExternalField {
    /// The field's name.
    name: String,
    /// Its `leaf::*` constant.
    leaf: u32,
    /// Its byte offset in the record.
    offset: usize,
    /// Its element count: a `TEXT` field's capacity.
    count: usize,
}

impl ExternalField {
    /// The size in bytes of one element of `leaf`; `None` for a leaf this host does not read.
    fn leaf_size(leaf: u32) -> Option<usize> {
        match leaf {
            leaf::BOOL | leaf::U8 | leaf::I8 | leaf::TEXT => Some(1),
            leaf::U16 | leaf::I16 => Some(2),
            leaf::U32 | leaf::I32 | leaf::F32 => Some(4),
            leaf::U64 | leaf::I64 | leaf::F64 => Some(8),
            _ => None,
        }
    }

    /// The field read from `bytes`, the whole record: a `TEXT` field is its text up to the first zero; a scalar its value.
    /// An array of a scalar leaf, invalid UTF-8 or a leaf this host does not read is refused by name.
    fn read(&self, bytes: &[u8]) -> Result<ApiRecordField, String> {
        let size = ExternalField::leaf_size(self.leaf).ok_or_else(|| format!("the field `{}` has the leaf {}, which this host does not read", self.name, self.leaf))?;
        let slice = bytes.get(self.offset..self.offset + size * self.count).ok_or_else(|| format!("the field `{}` lies past the record's bytes", self.name))?;
        if self.leaf == leaf::TEXT {
            let end = slice.iter().position(|byte| *byte == 0).unwrap_or(slice.len());
            let text = std::str::from_utf8(&slice[..end]).map_err(|error| format!("the text field `{}` is not UTF-8 ({error})", self.name))?;
            return Ok(ApiRecordField::Text(text.to_string()));
        }
        if self.count != 1 {
            return Err(format!("the field `{}` is an array of {} elements, which this host reads only as text", self.name, self.count));
        }
        Ok(ExternalField::scalar(self.leaf, slice))
    }

    /// The scalar of `leaf` in `slice`, little-endian, of the leaf's size.
    fn scalar(leaf: u32, slice: &[u8]) -> ApiRecordField {
        let mut wide = [0u8; 8];
        wide[..slice.len()].copy_from_slice(slice);
        let unsigned = u64::from_le_bytes(wide);
        match leaf {
            leaf::BOOL => ApiRecordField::Bool(unsigned != 0),
            leaf::F32 => ApiRecordField::Real(f64::from(f32::from_bits(unsigned as u32))),
            leaf::F64 => ApiRecordField::Real(f64::from_bits(unsigned)),
            leaf::I8 => ApiRecordField::Integer(i128::from(unsigned as u8 as i8)),
            leaf::I16 => ApiRecordField::Integer(i128::from(unsigned as u16 as i16)),
            leaf::I32 => ApiRecordField::Integer(i128::from(unsigned as u32 as i32)),
            leaf::I64 => ApiRecordField::Integer(i128::from(unsigned as i64)),
            _ => ApiRecordField::Integer(i128::from(unsigned)),
        }
    }
}

/// A record stream of an extern device: its instance, its pin's name and its layout.
#[derive(Debug, Clone)]
struct ExternalStream {
    /// The instance's path.
    instance: String,
    /// The stream's name: the pin's.
    name: String,
    /// The size of one record.
    size: usize,
    /// The fields, in the descriptor's order.
    fields: Vec<ExternalField>,
}

/// The record streams of a compiled design's extern devices, read from their descriptors.
#[derive(Debug, Clone, Default)]
pub(crate) struct ExternalRecords {
    /// `<instance path>.<pin>` to its stream.
    streams: HashMap<String, ExternalStream>,
    /// Per instance path, the commit sites `(reaction, site)` that write one of its record streams, each to the stream's
    /// path.
    sites: HashMap<String, HashMap<(u32, u32), String>>,
}

impl ExternalRecords {
    /// The record streams of every extern instance of `ir`, each from the device type `modules` binds its body to.
    pub(crate) fn of(ir: &Ir, modules: &dyn Modules) -> Result<ExternalRecords, Failure> {
        let mut records = ExternalRecords::default();
        for instance in ir.instances() {
            if instance.body().external().is_none() {
                continue;
            }
            let device = modules.module(instance.body().id()).ok_or_else(|| Failure::Backend(format!("the extern instance `{}` has no device type bound", instance.path())))?;
            let view = ShapeView::of(device.default_shape()).map_err(|unreadable| Failure::Backend(format!("the device of `{}` has a shape this host cannot read ({unreadable})", instance.path())))?;
            records.add(instance.path(), view.tables());
        }
        Ok(records)
    }

    /// Adds the record streams of the instance at `path`, whose device's tables are `tables`.
    fn add(&mut self, path: &str, tables: &ShapeTables<'_>) {
        for (index, pin) in tables.discrete_pins.iter().enumerate() {
            if pin.flags & discrete_pin_flag::RECORD_STREAM == 0 {
                continue;
            }
            let fields = pin.layout.fields.iter().map(|field| ExternalField { name: field.name.as_str().to_string(), leaf: field.leaf, offset: field.offset as usize, count: field.count as usize }).collect();
            let stream = format!("{path}.{}", pin.name);
            self.streams.insert(stream.clone(), ExternalStream { instance: path.to_string(), name: pin.name.to_string(), size: pin.layout.size as usize, fields });
            let target = Write::discrete_pin_value(DiscretePinIndex::at(index as u32));
            for (reaction, specification) in tables.reactions.iter().enumerate() {
                for (site, commit) in specification.commit_sites.iter().enumerate() {
                    if commit.target == target {
                        self.sites.entry(path.to_string()).or_default().insert((reaction as u32, site as u32), stream.clone());
                    }
                }
            }
        }
    }

    /// The streams whose path `keeps` holds, with the sites that write them.
    pub(crate) fn kept(&self, keeps: impl Fn(&str) -> bool) -> ExternalRecords {
        let streams: HashMap<String, ExternalStream> = self.streams.iter().filter(|(path, _)| keeps(path)).map(|(path, stream)| (path.clone(), stream.clone())).collect();
        let sites = self
            .sites
            .iter()
            .map(|(instance, sites)| (instance.clone(), sites.iter().filter(|(_, stream)| streams.contains_key(*stream)).map(|(site, stream)| (*site, stream.clone())).collect::<HashMap<_, _>>()))
            .filter(|(_, sites)| !sites.is_empty())
            .collect();
        ExternalRecords { streams, sites }
    }

    /// The path `<instance path>.<pin>` of every record stream.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &String> {
        self.streams.keys()
    }

    /// The name of the stream at `path`, when it is one.
    pub(crate) fn stream_name(&self, path: &str) -> Option<&str> {
        self.streams.get(path).map(|stream| stream.name.as_str())
    }

    /// Whether the design has an extern record stream.
    pub(crate) fn any(&self) -> bool {
        !self.streams.is_empty()
    }

    /// Whether `(reaction, site)` of the instance at `instance` writes a record stream.
    fn writes_records(&self, instance: &str, reaction: u32, site: u32) -> bool {
        self.sites.get(instance).is_some_and(|sites| sites.contains_key(&(reaction, site)))
    }

    /// `bytes`, a record on `path` stamped at `time`, decoded into `record`.
    fn decode(&self, path: &str, time: f64, bytes: &[u8], record: &mut Record) -> Result<(), Failure> {
        let refused = |why: String| Failure::Backend(format!("a record on `{path}` at {time}: {why}"));
        let stream = self.streams.get(path).ok_or_else(|| refused("no extern stream has that path".into()))?;
        if bytes.len() != stream.size {
            return Err(refused(format!("{} bytes where the descriptor's layout holds {}", bytes.len(), stream.size)));
        }
        let fields = stream.fields.iter().map(|field| field.read(bytes).map(|value| (field.name.clone(), value))).collect::<Result<Vec<_>, String>>().map_err(refused)?;
        *record = Record { time, instance: stream.instance.clone(), stream: stream.name.clone(), fields, iteration: None, analysis: None };
        Ok(())
    }
}

/// The records of extern devices as a run delivers them: each paired with its commit, stamped at the instant the commit
/// comes due.
pub(crate) struct ExternalDelivery {
    /// The streams and their layouts.
    records: ExternalRecords,
    /// Per `(instance path, reaction, site)`, the due ticks of the commits observed whose records are not yet.
    dues: HashMap<(String, u32, u32), VecDeque<Tick>>,
    /// The seconds of one tick of the run's digital engine.
    seconds_per_tick: f64,
    /// The analysis's stop time: a record due after it is not delivered. `None` while no analysis set one.
    pub(crate) stop: Option<f64>,
}

impl ExternalDelivery {
    /// The delivery of `records` over an engine of `seconds_per_tick`.
    pub(crate) fn new(records: ExternalRecords, seconds_per_tick: f64) -> ExternalDelivery {
        ExternalDelivery { records, dues: HashMap::new(), seconds_per_tick, stop: None }
    }

    /// Whether the run must read the commits: some extern device writes records.
    pub(crate) fn reads_commits(&self) -> bool {
        self.records.any()
    }

    /// Takes `o` when it is the commit or the record of an extern record stream: `None` for any other observation, and
    /// for a commit; `Some(Ok(true))` when `record` holds a record to deliver, `Some(Ok(false))` for one that is never
    /// delivered (due never, or after the stop). A record with no commit before it is a `Failure`.
    pub(crate) fn take(&mut self, o: &SideObservation, record: &mut Record) -> Option<Result<bool, Failure>> {
        match &o.kind {
            ObservationKind::Commit { reaction, statement, due, .. } if self.records.writes_records(&o.path, *reaction, *statement) => {
                self.dues.entry((o.path.clone(), *reaction, *statement)).or_default().push_back(*due);
                None
            }
            ObservationKind::Record { site: Some((reaction, statement)), bytes } if self.records.stream_name(&o.path).is_some() => Some(self.record(o, (*reaction, *statement), bytes, record)),
            _ => None,
        }
    }

    /// The record `bytes` on `o.path` made through `site`, stamped at its commit's due instant.
    fn record(&mut self, o: &SideObservation, site: (u32, u32), bytes: &[u8], record: &mut Record) -> Result<bool, Failure> {
        let instance = self.records.streams.get(&o.path).map(|stream| stream.instance.clone()).unwrap_or_default();
        let due = self.dues.get_mut(&(instance, site.0, site.1)).and_then(VecDeque::pop_front).ok_or_else(|| {
            Failure::Backend(format!("a record on `{}` at {} through reaction {} site {} has no commit observed before it", o.path, o.time, site.0, site.1))
        })?;
        if due == Tick::MAX {
            return Ok(false);
        }
        let time = due as f64 * self.seconds_per_tick;
        if self.stop.is_some_and(|stop| time > stop) {
            return Ok(false);
        }
        self.records.decode(&o.path, time, bytes, record)?;
        record.analysis = Some(o.analysis);
        Ok(true)
    }
}

/// The params of the extern devices of a compiled design, as their descriptors declare them.
pub(crate) struct ExternalParams;

impl ExternalParams {
    /// `E0803` when `param` is a param of an extern instance whose descriptor marks it `STRUCTURAL` (a change re-creates
    /// the instance): a host `set` that would change the structure of an extern module is refused like a structural
    /// param (Part III §8.5.10, §23.1 rule 7). A param of a body of the language, or one its descriptor does not mark,
    /// passes.
    pub(crate) fn refuse_structural(ir: &Ir, modules: &dyn Modules, param: &ParamPath) -> Result<(), Failure> {
        let Some(instance) = ir.instance_at(&param.instance) else { return Ok(()) };
        if instance.body().external().is_none() {
            return Ok(());
        }
        let device = modules.module(instance.body().id()).ok_or_else(|| Failure::Backend(format!("the extern instance `{}` has no device type bound", param.instance)))?;
        let view = ShapeView::of(device.default_shape()).map_err(|unreadable| Failure::Backend(format!("the device of `{}` has a shape this host cannot read ({unreadable})", param.instance)))?;
        let structural = view.tables().discrete_pins.iter().any(|pin| pin.name.to_string() == param.param && pin.flags & discrete_pin_flag::STRUCTURAL != 0);
        if structural {
            return Err(Failure::Host {
                code: "E0803",
                message: format!("`{}` is a structural param of the extern device: its descriptor reads it when the instance is created, so a write after the session opened would not reach the running device: give it as a request param (before `open`)", param.label()),
            });
        }
        Ok(())
    }
}
