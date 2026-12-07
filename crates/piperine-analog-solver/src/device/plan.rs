//! The analog half of bind (ABI §9 "bind", design `device::plan`): each
//! instance's shape is validated, its analog functions are taken (F2: a
//! function that writes no pin), every term target is resolved to a row, and
//! the matrix pattern is built from the declarations alone: each term row
//! against each continuous pin a partial of that term names, directly or
//! through a `LIMIT` input's `PROPOSED` partials (`g·p`, abi.md A2). The
//! pattern depends on no value, so it is the same in every solve (C13).

use std::collections::HashSet;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::{RawShape, input, op, watch};
use piperine_abi::shape::index::{ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, LimitIndex, OperatingPointVariableIndex, SmallSignalSourceIndex, TraceIndex, WritePosition};
use piperine_abi::shape::present_numbering::PresentFrameMap;
use piperine_abi::shape::specification::{Aspect, FunctionSpecification, Read, SmallSignalSourceKind, TermEnd, TermOperator, ToleranceSource, Write};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::validate::Validator;

use crate::error::AnalogError;
use crate::netlist::{AnalogReference, AnalogNetlist};

/// What the owner bound one pin of an instance to.
#[derive(Clone, Debug, PartialEq)]
pub enum AnalogBinding {
    /// A continuous pin's unknown (a ground reference counts as `Ground`).
    Unknown(AnalogReference),
    /// The reference node.
    Ground,
    /// A slot of the assembly's own copy of the discrete pins its functions
    /// read (ABI §10: "its own copy, updated only by boundary events").
    Discrete(u32),
    /// Nothing: an unbound optional pin, or a pin the analog side never reads.
    Absent,
}

/// One instance handed to bind: its path, its handle and one binding per pin, one vector per pin table.
#[derive(Debug)]
pub struct AnalogInstance {
    /// Instance path used to identify the device and report errors.
    pub path: String,
    /// Device handle supplying the shape and analog functions.
    pub handle: DeviceHandle,
    /// The binding of each continuous pin, by `ContinuousPinIndex`.
    pub continuous_pins: Vec<AnalogBinding>,
    /// The binding of each discrete pin, by `DiscretePinIndex`.
    pub discrete_pins: Vec<AnalogBinding>,
    /// The binding of each event pin, by `EventPinIndex`.
    pub event_pins: Vec<AnalogBinding>,
}

/// Where the bytes of one read cell come from in a solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DevicePlanSource {
    /// The unknown at this index of the iterate.
    Unknown(usize),
    /// Ground, or an unbound discrete pin: all zero (P3).
    Zero,
    /// A discrete slot's bytes.
    Slot(usize),
    /// A discrete slot's bytes before its most recent change.
    Previous(usize),
    /// A held input's `VALUE` (ABI §4.2).
    Held(usize),
    /// A `LIMIT` input's `LAST`.
    Last(usize),
    /// A `LIMIT` input's `AGE`.
    Age(usize),
    /// An ambient input, by its constant.
    Ambient(u32),
}

/// One analog function taken from a shape.
#[derive(Debug)]
pub(crate) struct FnPlan {
    /// Its index in the shape's `functions`.
    pub function_index: u32,
    pub name: String,
    pub origin: String,
    /// The source and byte length of each read cell.
    pub reads: Vec<(DevicePlanSource, usize)>,
    /// The byte length of each written cell.
    pub write_lens: Vec<usize>,
    /// One byte per partial: 1 when a Newton solve seeds it (against a
    /// continuous pin or a held input; never against a param).
    pub seed: Vec<u8>,
    /// Writes a term or a limit: needed by every Newton solve.
    pub rows: bool,
    /// Writes a limit's `PROPOSED` or `LIMITED`: runs before the readers.
    pub limits: bool,
    /// Writes a `STIM` input's `RE` or `IM`: needed by a small-signal sweep.
    pub stimulus: bool,
    /// Writes a `NOISE` input's `PSD`: needed by a noise sweep only.
    pub noise: bool,
    /// Writes a `VAR`, `CROSS` or `CAP` watch: needed at an accepted solution.
    pub watch: bool,
    /// `(write slot, watch)` of each `TRACE` watch it writes.
    pub traces: Vec<(usize, usize)>,
    /// For each read, the discrete pin it reads, in any part; `None` for any other read.
    pub discrete_reads: Vec<Option<DiscretePinIndex>>,
    /// For each partial, the position of the read it differentiates against.
    pub partial_reads: Vec<usize>,
    /// For each partial, the term whose value it differentiates; `None` for a partial of any other write.
    pub term_partials: Vec<Option<usize>>,
}

/// One term: its rows and the columns its partials reach.
#[derive(Debug)]
pub(crate) struct TermPlan {
    pub name: String,
    pub origin: String,
    /// `FLOW`, `DDT` or `DELAY`.
    pub op: u32,
    pub plus: Option<AnalogReference>,
    pub minus: Option<AnalogReference>,
    /// The function (index into `DeviceInstancePlan::functions`) and write slot of
    /// its `VALUE`.
    pub value: Option<(usize, usize)>,
    /// The function and write slot of a `DELAY` term's `TIME` (its `td`).
    pub delay: Option<(usize, usize)>,
    /// The discrete slot of a `DELAY` term's `max`; `None`: unbounded.
    pub max: Option<usize>,
    /// The discrete slot of a `DDT` term's own `abstol`; `None`: the run's flow `abstol`.
    pub abstol: Option<usize>,
    /// `(partial, column)`: partials of the value against a continuous pin.
    pub direct: Vec<(usize, AnalogReference)>,
    /// `(partial, input)`: partials of the value against a held input's `VALUE`.
    pub via: Vec<(usize, usize)>,
}

/// One held input.
#[derive(Debug)]
pub(crate) struct InputPlan {
    pub name: String,
    pub origin: String,
    pub kind: u32,
    /// The function and write slot of `PROPOSED` and of `LIMITED`.
    pub proposed: Option<(usize, usize)>,
    pub limited: Option<(usize, usize)>,
    /// The function and write slot of a `STIM` input's `RE` and `IM`.
    pub real: Option<(usize, usize)>,
    pub imaginary: Option<(usize, usize)>,
    /// The function and write slot of a `NOISE` input's `PSD`.
    pub psd: Option<(usize, usize)>,
    /// `(partial, column)`: partials of `PROPOSED` (a `LIMIT`) against a
    /// continuous pin, in the function that writes it.
    pub partial: Vec<(usize, AnalogReference)>,
}

/// One bound instance.
#[derive(Debug)]
pub(crate) struct DeviceInstancePlan {
    pub path: String,
    pub handle: DeviceHandle,
    pub functions: Vec<FnPlan>,
    pub terms: Vec<TermPlan>,
    pub inputs: Vec<InputPlan>,
    pub watches: Vec<WatchPlan>,
}

/// One watch (ABI §4.3).
#[derive(Debug)]
pub(crate) struct WatchPlan {
    pub name: String,
    pub origin: String,
    /// `VAR`, `CROSS`, `CAP` or `TRACE`.
    pub kind: u32,
    /// A `CROSS` watch's event pin.
    pub event: EventPinIndex,
    /// The discrete slots of a `CROSS` watch's `ttol` and `etol` pins; `None`: `DEFAULT`.
    pub ttol: Option<usize>,
    pub etol: Option<usize>,
    /// The function and write slot of its `VALUE`.
    pub value: Option<(usize, usize)>,
}

/// The analog half of bind: every instance's analog functions, their cells'
/// sources and sinks, and the matrix pattern.
#[derive(Debug)]
pub struct AnalogPlan {
    pub(crate) instances: Vec<DeviceInstancePlan>,
    /// The byte size of each discrete slot.
    pub(crate) slots: Vec<usize>,
    /// The unknown each continuous pin read by a reaction samples, in
    /// instance, reaction and read order; `None` for ground.
    pub(crate) samples: Vec<Option<usize>>,
    pattern: Vec<(AnalogReference, AnalogReference)>,
}


impl AnalogPlan {
    /// Binds `instances`. Fails naming the instance and the entry when a
    /// shape breaks a rule of ABI §9 or a binding does not fit its pin.
    pub fn bind(instances: Vec<AnalogInstance>, netlist: &AnalogNetlist) -> Result<AnalogPlan, AnalogError> {
        let mut bound = Vec::with_capacity(instances.len());
        let mut slots = Vec::new();
        let mut samples = Vec::new();
        for inst in instances {
            bound.push(Self::bind_instance(inst, netlist, &mut slots, &mut samples)?);
        }
        let mut seen = HashSet::new();
        let mut pattern = Vec::new();
        for inst in &bound {
            for t in &inst.terms {
                let limits = t.via.iter().filter(|(_, i)| inst.inputs[*i].kind == input::LIMIT);
                let cols =
                    t.direct.iter().map(|(_, c)| c).chain(limits.flat_map(|(_, i)| inst.inputs[*i].partial.iter().map(|(_, c)| c)));
                for col in cols {
                    for row in [&t.plus, &t.minus].into_iter().flatten() {
                        if seen.insert((row.index(), col.index())) {
                            pattern.push((row.clone(), col.clone()));
                        }
                    }
                }
            }
        }
        let slots = slots.into_iter().map(|s| s.unwrap_or(0)).collect();
        Ok(AnalogPlan { instances: bound, slots, samples, pattern })
    }

    /// The matrix positions the declared terms and partials can reach, each once.
    pub fn pattern(&self) -> Vec<(AnalogReference, AnalogReference)> {
        self.pattern.clone()
    }

    /// The number of bound instances, in the order `bind` received them.
    pub fn instances(&self) -> usize {
        self.instances.len()
    }

    /// The path of instance `i`.
    pub fn path(&self, i: usize) -> &str {
        &self.instances[i].path
    }

    /// The shape of instance `i`.
    pub fn shape(&self, i: usize) -> &RawShape<'_> {
        self.instances[i].handle.shape()
    }

    /// The shape indices of the analog functions taken from instance `i`.
    /// Kept for a host that lists the analog functions of an instance, as the plan tests do.
    pub fn analog_functions(&self, i: usize) -> Vec<u32> {
        self.instances[i].functions.iter().map(|f| f.function_index).collect()
    }
}

/// One pin as bind reads it: the owner's binding of it, and what the view says of it, enough to bind it and to name
/// it in an error.
struct BoundPin<'v> {
    /// What the owner bound the pin to.
    binding: &'v AnalogBinding,
    /// The pin's name.
    name: String,
    /// The pin's origin.
    origin: String,
    /// Which pin table the pin is in.
    table: PinTable,
    /// The byte size of a discrete pin's value; 0 for any other.
    size: usize,
}

/// The pin table a pin is a row of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PinTable {
    /// The continuous pins.
    Continuous,
    /// The discrete pins.
    Discrete,
    /// The event pins.
    Event,
}

impl PinTable {
    /// The table's name in an error.
    fn name(self) -> &'static str {
        match self {
            PinTable::Continuous => "continuous",
            PinTable::Discrete => "discrete",
            PinTable::Event => "event",
        }
    }
}

/// One instance's shape as the plan reads it: the view for what the shape says, the frame map for the cells of
/// the call, and each pin table's rows with the owner's bindings.
struct ShapeReading<'v, 'a> {
    /// The instance path, for errors.
    path: &'v str,
    /// The shape in the vocabulary of the specification.
    view: &'v ShapeView<'a>,
    /// The present call cells, inputs and watches of the view's rows.
    map: PresentFrameMap,
    /// The continuous pins, by `ContinuousPinIndex`.
    continuous: Vec<BoundPin<'v>>,
    /// The discrete pins, by `DiscretePinIndex`.
    discrete: Vec<BoundPin<'v>>,
    /// The event pins, by `EventPinIndex`.
    event: Vec<BoundPin<'v>>,
}

impl<'v, 'a> ShapeReading<'v, 'a> {
    /// Reads the shape `view` of `instance`, whose bindings must give one binding per row of each pin table.
    fn of(instance: &'v AnalogInstance, view: &'v ShapeView<'a>) -> Result<Self, AnalogError> {
        let path = instance.path.as_str();
        let table = |bindings: &'v [AnalogBinding], facts: Vec<(&str, &str, usize)>, table: PinTable| {
            if bindings.len() != facts.len() {
                return Err(AnalogError::device(format!("instance `{path}`: {} bindings for {} {} pins", bindings.len(), facts.len(), table.name())));
            }
            let pins = bindings.iter().zip(facts).map(|(binding, (name, origin, size))| BoundPin { binding, name: name.into(), origin: origin.into(), table, size });
            Ok(pins.collect::<Vec<_>>())
        };
        let continuous = view.continuous_pins().map(|(_, pin)| (pin.name, pin.origin, 0)).collect();
        let discrete = view.discrete_pins().map(|(_, pin)| (pin.name, pin.origin, pin.layout.size as usize)).collect();
        let event = view.event_pins().map(|(_, pin)| (pin.name, pin.origin, 0)).collect();
        Ok(Self {
            path,
            view,
            map: PresentFrameMap::of(view.raw()),
            continuous: table(&instance.continuous_pins, continuous, PinTable::Continuous)?,
            discrete: table(&instance.discrete_pins, discrete, PinTable::Discrete)?,
            event: table(&instance.event_pins, event, PinTable::Event)?,
        })
    }

    /// The continuous pin at `pin`.
    fn continuous(&self, pin: ContinuousPinIndex) -> Result<&BoundPin<'v>, AnalogError> {
        self.continuous.get(pin.position() as usize).ok_or_else(|| self.outside("continuous pin", pin.position()))
    }

    /// The discrete pin at `pin`.
    fn discrete(&self, pin: DiscretePinIndex) -> Result<&BoundPin<'v>, AnalogError> {
        self.discrete.get(pin.position() as usize).ok_or_else(|| self.outside("discrete pin", pin.position()))
    }

    /// The event pin at `pin`.
    fn event(&self, pin: EventPinIndex) -> Result<&BoundPin<'v>, AnalogError> {
        self.event.get(pin.position() as usize).ok_or_else(|| self.outside("event pin", pin.position()))
    }

    /// Every pin: the continuous table, then the discrete, then the event table.
    fn pins(&self) -> impl Iterator<Item = &BoundPin<'v>> {
        self.continuous.iter().chain(&self.discrete).chain(&self.event)
    }

    /// The error of an entry past its table.
    fn outside(&self, what: &str, index: u32) -> AnalogError {
        AnalogError::device(format!("instance `{}`: {what} {index} is outside its shape", self.path))
    }

    /// The slot a tolerance or bound names: the binding of its discrete pin; `None` for the session's own.
    fn slot(&self, source: ToleranceSource) -> Result<Option<usize>, AnalogError> {
        let ToleranceSource::Pin(pin) = source else { return Ok(None) };
        Ok(match self.discrete(pin)?.binding {
            AnalogBinding::Discrete(slot) => Some(*slot as usize),
            _ => None,
        })
    }

    /// The present input of a read or a write of a limit or of a small-signal source.
    fn input(&self, aspect: Aspect, index: u32) -> Result<usize, AnalogError> {
        let found = match aspect {
            Aspect::LimitValue | Aspect::LimitPrevious | Aspect::LimitAge | Aspect::LimitProposed => self.map.limit_input(LimitIndex::at(index)),
            _ => self.map.small_signal_source_input(SmallSignalSourceIndex::at(index)),
        };
        found.map(|present| present as usize).ok_or_else(|| self.outside("input", index))
    }

    /// The present watch a write of a watch aspect names, or `None` for any other write.
    fn watch(&self, function: FunctionIndex, position: WritePosition, write: Write) -> Result<Option<usize>, AnalogError> {
        let found = match write.aspect() {
            Aspect::CrossingValue => self.map.crossing_watch(CrossingIndex::at(write.index())),
            Aspect::OperatingPointVariableValue => self.map.operating_point_variable_watch(OperatingPointVariableIndex::at(write.index())),
            Aspect::TraceRecord => self.map.trace_watch(TraceIndex::at(write.index())),
            Aspect::StepBound => self.map.step_bound_watch(function, position),
            _ => return Ok(None),
        };
        found.map(|present| Some(present as usize)).ok_or_else(|| self.outside("watch", write.index()))
    }

    /// The first present cell of a write: the slot the plan keeps for it.
    fn cell(&self, function: FunctionIndex, position: WritePosition) -> Result<usize, AnalogError> {
        let cells = self.map.write_cells(function, position).ok_or_else(|| self.outside("write of function", function.position()))?;
        cells.first().map(|first| first.cell as usize).ok_or_else(|| self.outside("write of function", function.position()))
    }
}

impl AnalogPlan {
    /// Whether a write is a pin's (a discrete pin's value or an event pin's firing).
    fn writes_a_pin(write: Write) -> bool {
        matches!(write.aspect(), Aspect::DiscretePinValue | Aspect::EventPinFired)
    }

    /// Whether a function is analog (F2): it writes, and writes no pin.
    fn is_analog(specification: &FunctionSpecification<'_>) -> bool {
        !specification.writes.is_empty() && specification.writes.iter().all(|typed| !Self::writes_a_pin(typed.write))
    }

    /// The column a continuous pin read reaches: `None` for ground and for any other read.
    fn column(reading: &ShapeReading<'_, '_>, read: Read) -> Result<Option<AnalogReference>, AnalogError> {
        if read.aspect() != Aspect::ContinuousPinValue {
            return Ok(None);
        }
        Ok(match reading.continuous(ContinuousPinIndex::at(read.index()))?.binding {
            AnalogBinding::Unknown(r) if r.index().is_some() => Some(r.clone()),
            _ => None,
        })
    }

    /// The source of the read `read` of function `specification`.
    fn source(reading: &ShapeReading<'_, '_>, specification: &FunctionSpecification<'_>, read: Read) -> Result<DevicePlanSource, AnalogError> {
        let (aspect, index) = (read.aspect(), read.index());
        let pin = match aspect {
            Aspect::ContinuousPinValue => reading.continuous(ContinuousPinIndex::at(index))?,
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged => reading.discrete(DiscretePinIndex::at(index))?,
            Aspect::EventPinFired => reading.event(EventPinIndex::at(index))?,
            Aspect::LimitPrevious => return Ok(DevicePlanSource::Last(reading.input(aspect, index)?)),
            Aspect::LimitAge => return Ok(DevicePlanSource::Age(reading.input(aspect, index)?)),
            Aspect::LimitValue | Aspect::LimitProposed | Aspect::SmallSignalSourceValue => {
                return Ok(DevicePlanSource::Held(reading.input(aspect, index)?));
            }
            other => {
                let constant = ShapeView::ambient_constant(other).ok_or_else(|| {
                    AnalogError::device_entry(reading.path, "function", specification.name, specification.origin, format!("reads {other:?}, which no solve supplies"))
                })?;
                return Ok(DevicePlanSource::Ambient(constant));
            }
        };
        let slot = match pin.binding {
            AnalogBinding::Discrete(s) => *s as usize,
            AnalogBinding::Unknown(r) => return Ok(r.index().map_or(DevicePlanSource::Zero, DevicePlanSource::Unknown)),
            AnalogBinding::Ground => return Ok(DevicePlanSource::Zero),
            AnalogBinding::Absent if pin.table == PinTable::Continuous => {
                return Err(AnalogError::device_entry(
                    reading.path,
                    "function",
                    specification.name,
                    specification.origin,
                    format!("reads continuous pin `{}`, which is bound to no unknown", pin.name),
                ));
            }
            AnalogBinding::Absent => return Ok(DevicePlanSource::Zero),
        };
        if aspect == Aspect::DiscretePinPrevious { Ok(DevicePlanSource::Previous(slot)) } else { Ok(DevicePlanSource::Slot(slot)) }
    }

    /// Binds one instance: validates its shape, resolves its terms, pins, watches and inputs, and takes
    /// its analog functions.
    fn bind_instance(
        inst: AnalogInstance,
        netlist: &AnalogNetlist,
        slots: &mut Vec<Option<usize>>,
        samples: &mut Vec<Option<usize>>,
    ) -> Result<DeviceInstancePlan, AnalogError> {
        let shape = inst.handle.shape();
        Validator::validate(shape).map_err(|e| AnalogError::device(format!("instance `{}`: {e}", inst.path)))?;
        let view = ShapeView::of(shape).map_err(|e| AnalogError::device(format!("instance `{}`: {e}", inst.path)))?;
        let reading = ShapeReading::of(&inst, &view)?;
        // Terms first, so a target bound to a discrete net is named by its term.
        let terms = Self::bind_terms(&reading)?;
        Self::bind_pins(&reading, netlist, slots)?;
        Self::sample_reactions(&reading, samples)?;
        let mut tables = InstanceTables { terms, inputs: Self::bind_inputs(&reading)?, watches: Self::bind_watches(&reading)? };
        let functions = Self::bind_functions(&mut tables, &reading)?;
        let InstanceTables { mut terms, mut inputs, mut watches } = tables;
        if functions.is_empty() {
            terms.clear();
            inputs.clear();
            watches.clear();
        }
        let AnalogInstance { path, handle, .. } = inst;
        Ok(DeviceInstancePlan { path, handle, functions, terms, inputs, watches })
    }

    /// The terminals: one plan per term of the shape, its two targets resolved to rows.
    fn bind_terms(reading: &ShapeReading<'_, '_>) -> Result<Vec<TermPlan>, AnalogError> {
        let mut terms = Vec::new();
        for (_, t) in reading.view.terms() {
            let side = |which: &str, end: TermEnd| -> Result<Option<AnalogReference>, AnalogError> {
                let TermEnd::Pin(pin) = end else { return Ok(None) };
                let pin = reading.continuous(pin)?;
                match pin.binding {
                    AnalogBinding::Unknown(r) if r.index().is_some() => Ok(Some(r.clone())),
                    AnalogBinding::Unknown(_) | AnalogBinding::Ground => Ok(None),
                    b => Err(AnalogError::device_entry(
                        reading.path,
                        "term",
                        t.name,
                        t.origin,
                        format!("{which} is pin `{}`, bound to {b:?}: a term targets an unknown", pin.name),
                    )),
                }
            };
            let plus = side("plus", t.positive)?;
            let minus = side("minus", t.negative)?;
            terms.push(TermPlan {
                name: t.name.into(),
                origin: t.origin.into(),
                op: match t.operator {
                    TermOperator::Direct => op::FLOW,
                    TermOperator::TimeDerivative => op::DDT,
                    TermOperator::Delay => op::DELAY,
                },
                plus,
                minus,
                value: None,
                delay: None,
                max: reading.slot(t.maximum_delay)?,
                abstol: reading.slot(t.state_tolerance)?,
                direct: Vec::new(),
                via: Vec::new(),
            });
        }
        Ok(terms)
    }

    /// The pins: each binding fits its pin's kind, an unknown is one the netlist holds, and a discrete
    /// slot has one size across every pin that binds it.
    fn bind_pins(reading: &ShapeReading<'_, '_>, netlist: &AnalogNetlist, slots: &mut Vec<Option<usize>>) -> Result<(), AnalogError> {
        let path = reading.path;
        for pin in reading.pins() {
            let b = pin.binding;
            let fits = match b {
                AnalogBinding::Unknown(r) => {
                    if r.index().is_some() && netlist.variable_for(r).is_none() {
                        return Err(AnalogError::device_entry(
                            path,
                            "pin",
                            &pin.name,
                            &pin.origin,
                            format!("bound to an unknown the netlist does not hold: {r:?}"),
                        ));
                    }
                    pin.table == PinTable::Continuous
                }
                AnalogBinding::Ground => pin.table == PinTable::Continuous,
                AnalogBinding::Discrete(slot) if pin.table == PinTable::Discrete => {
                    let (slot, size) = (*slot as usize, pin.size);
                    if slots.len() <= slot {
                        slots.resize(slot + 1, None);
                    }
                    match slots[slot] {
                        Some(other) if other != size => {
                            return Err(AnalogError::device_entry(
                                path,
                                "pin",
                                &pin.name,
                                &pin.origin,
                                format!("{size} bytes on discrete slot {slot}, which another pin binds with {other} (P4)"),
                            ));
                        }
                        _ => slots[slot] = Some(size),
                    }
                    true
                }
                AnalogBinding::Discrete(_) => false,
                AnalogBinding::Absent => true,
            };
            if !fits {
                let what = if pin.table == PinTable::Continuous { "continuous" } else { "discrete" };
                return Err(AnalogError::device_entry(path, "pin", &pin.name, &pin.origin, format!("a {what} pin bound to {b:?}")));
            }
        }
        Ok(())
    }

    /// The continuous pins the digital side's reactions read (abi.md R2), appended to `samples`.
    fn sample_reactions(reading: &ShapeReading<'_, '_>, samples: &mut Vec<Option<usize>>) -> Result<(), AnalogError> {
        for (_, reaction) in reading.view.reactions() {
            for typed in &reaction.reads {
                if typed.read.aspect() != Aspect::ContinuousPinValue {
                    continue;
                }
                samples.push(match reading.continuous(ContinuousPinIndex::at(typed.read.index()))?.binding {
                    AnalogBinding::Unknown(r) => r.index(),
                    _ => None,
                });
            }
        }
        Ok(())
    }

    /// The watches: one plan per watch of the shape, by present index, its `CROSS` tolerances resolved to slots.
    /// A `CAP` watch is no row of a table: the function that writes it is its only mention, and an unwritten one
    /// is a placeholder no function fills.
    fn bind_watches(reading: &ShapeReading<'_, '_>) -> Result<Vec<WatchPlan>, AnalogError> {
        let mut placed: Vec<(usize, WatchPlan)> = Vec::new();
        for (crossing, c) in reading.view.crossings() {
            let present = reading.map.crossing_watch(crossing).ok_or_else(|| reading.outside("crossing", crossing.position()))? as usize;
            let event = reading.event(c.event_pin).map(|_| c.event_pin)?;
            let plan = WatchPlan {
                name: c.name.into(),
                origin: c.origin.into(),
                kind: watch::CROSS,
                event,
                ttol: reading.slot(c.time_tolerance)?,
                etol: reading.slot(c.value_tolerance)?,
                value: None,
            };
            placed.push((present, plan));
        }
        for (variable, v) in reading.view.operating_point_variables() {
            let present = reading.map.operating_point_variable_watch(variable).ok_or_else(|| reading.outside("variable", variable.position()))? as usize;
            placed.push((present, Self::plain_watch(v.name, v.origin, watch::VAR)));
        }
        for (trace, t) in reading.view.traces() {
            let present = reading.map.trace_watch(trace).ok_or_else(|| reading.outside("trace", trace.position()))? as usize;
            placed.push((present, Self::plain_watch(t.name, t.origin, watch::TRACE)));
        }
        for (function, specification) in reading.view.functions() {
            for (position, typed) in specification.writes.iter().enumerate() {
                if typed.write.aspect() == Aspect::StepBound {
                    let write = WritePosition::at(position as u32);
                    let present = reading.watch(function, write, typed.write)?.unwrap_or_default();
                    // A step bound is no row of a table and the view names it by nothing: its present watch still
                    // carries the name and origin the author gave, which E0509 reports.
                    let (name, origin) = match reading.view.raw().watches.get(present) {
                        Some(raw) => (raw.name.as_str(), raw.origin.as_str()),
                        None => (specification.name, specification.origin),
                    };
                    placed.push((present, Self::plain_watch(name, origin, watch::CAP)));
                }
            }
        }
        let length = placed.iter().map(|(present, _)| present + 1).max().unwrap_or(0);
        let mut watches: Vec<Option<WatchPlan>> = (0..length).map(|_| None).collect();
        for (present, plan) in placed {
            watches[present] = Some(plan);
        }
        Ok(watches.into_iter().map(|plan| plan.unwrap_or_else(|| Self::plain_watch("", "", watch::CAP))).collect())
    }

    /// A watch with no tolerance pins and no event.
    fn plain_watch(name: &str, origin: &str, kind: u32) -> WatchPlan {
        WatchPlan { name: name.into(), origin: origin.into(), kind, event: EventPinIndex::at(0), ttol: None, etol: None, value: None }
    }

    /// The held inputs: one plan per input of the shape, by present index, its cells filled in by the functions.
    fn bind_inputs(reading: &ShapeReading<'_, '_>) -> Result<Vec<InputPlan>, AnalogError> {
        let mut placed: Vec<(usize, InputPlan)> = Vec::new();
        for (limit, l) in reading.view.limits() {
            let present = reading.map.limit_input(limit).ok_or_else(|| reading.outside("limit", limit.position()))? as usize;
            placed.push((present, Self::plain_input(l.name, l.origin, input::LIMIT)));
        }
        for (source, s) in reading.view.small_signal_sources() {
            let present = reading.map.small_signal_source_input(source).ok_or_else(|| reading.outside("source", source.position()))? as usize;
            let kind = if s.kind == SmallSignalSourceKind::Noise { input::NOISE } else { input::STIM };
            placed.push((present, Self::plain_input(s.name, s.origin, kind)));
        }
        placed.sort_by_key(|(present, _)| *present);
        Ok(placed.into_iter().map(|(_, plan)| plan).collect())
    }

    /// An input no function has written yet.
    fn plain_input(name: &str, origin: &str, kind: u32) -> InputPlan {
        InputPlan { name: name.into(), origin: origin.into(), kind, proposed: None, limited: None, real: None, imaginary: None, psd: None, partial: Vec::new() }
    }

    /// The analog functions of the shape, in order; each one also records in `tables` what it writes
    /// and the partials it declares.
    fn bind_functions(tables: &mut InstanceTables, reading: &ShapeReading<'_, '_>) -> Result<Vec<FnPlan>, AnalogError> {
        let mut functions = Vec::new();
        for (function, specification) in reading.view.functions() {
            if !Self::is_analog(specification) {
                continue;
            }
            tables.claim_writes(reading, function, specification, functions.len())?;
            tables.link_partials(reading, function, specification)?;
            functions.push(Self::bind_function(reading, function, specification)?);
        }
        Ok(functions)
    }

    /// The byte length of each present cell a function writes: a write's length, split in two for a stimulus
    /// strength.
    fn cell_lengths(reading: &ShapeReading<'_, '_>, function: FunctionIndex, specification: &FunctionSpecification<'_>) -> Result<Vec<usize>, AnalogError> {
        let mut lengths = Vec::new();
        for (position, typed) in specification.writes.iter().enumerate() {
            let cells = reading.map.write_cells(function, WritePosition::at(position as u32)).ok_or_else(|| reading.outside("write of function", function.position()))?;
            if cells.len() == 1 {
                lengths.push(typed.byte_length as usize);
            } else {
                lengths.extend(cells.iter().map(|_| typed.byte_length as usize / cells.len()));
            }
        }
        Ok(lengths)
    }

    /// The plan of analog function `function`: where each read comes from, how long each cell is, which
    /// partials a Newton solve seeds, and what the function is needed for.
    fn bind_function(reading: &ShapeReading<'_, '_>, function: FunctionIndex, specification: &FunctionSpecification<'_>) -> Result<FnPlan, AnalogError> {
        let mut reads = Vec::with_capacity(specification.reads.len());
        let mut discrete_reads = Vec::with_capacity(specification.reads.len());
        for typed in &specification.reads {
            reads.push((Self::source(reading, specification, typed.read)?, typed.byte_length as usize));
            let aspect = typed.read.aspect();
            let discrete = matches!(aspect, Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged);
            let pin = DiscretePinIndex::at(typed.read.index());
            discrete_reads.push(if discrete { reading.discrete(pin).map(|_| Some(pin))? } else { None });
        }
        let mut seed = Vec::with_capacity(specification.partials.len());
        let mut partial_reads = Vec::with_capacity(specification.partials.len());
        let mut term_partials = Vec::with_capacity(specification.partials.len());
        for (position, partial) in specification.partials.iter().enumerate() {
            let missing = || reading.outside("partial of function", function.position());
            let read = specification.reads.get(partial.read.position() as usize).ok_or_else(missing)?.read;
            let write = specification.writes.get(partial.write.position() as usize).ok_or_else(missing)?.write;
            reading.map.partial_seed(function, position as u32).ok_or_else(missing)?;
            let wanted = matches!(read.aspect(), Aspect::ContinuousPinValue | Aspect::LimitValue | Aspect::SmallSignalSourceValue);
            seed.push(u8::from(wanted));
            partial_reads.push(partial.read.position() as usize);
            term_partials.push((write.aspect() == Aspect::TermValue).then_some(write.index() as usize));
        }
        let writes = |wanted: &[Aspect]| specification.writes.iter().any(|typed| wanted.contains(&typed.write.aspect()));
        let limits = writes(&[Aspect::LimitProposed, Aspect::LimitValue]);
        let source_writes = |kind: SmallSignalSourceKind| {
            specification.writes.iter().any(|typed| {
                typed.write.aspect() == Aspect::SmallSignalSourceStrength
                    && reading.view.small_signal_sources().any(|(source, s)| source.position() == typed.write.index() && s.kind == kind)
            })
        };
        let mut traces = Vec::new();
        for (position, typed) in specification.writes.iter().enumerate() {
            if typed.write.aspect() == Aspect::TraceRecord {
                let write = WritePosition::at(position as u32);
                let watch = reading.watch(function, write, typed.write)?.unwrap_or_default();
                traces.push((reading.cell(function, write)?, watch));
            }
        }
        Ok(FnPlan {
            function_index: function.position(),
            name: specification.name.into(),
            origin: specification.origin.into(),
            reads,
            write_lens: Self::cell_lengths(reading, function, specification)?,
            seed,
            rows: limits || writes(&[Aspect::TermValue]),
            limits,
            stimulus: source_writes(SmallSignalSourceKind::Stimulus),
            noise: source_writes(SmallSignalSourceKind::Noise),
            watch: writes(&[Aspect::CrossingValue, Aspect::OperatingPointVariableValue, Aspect::StepBound]),
            traces,
            discrete_reads,
            partial_reads,
            term_partials,
        })
    }
}

/// The terms, inputs and watches of one instance while its functions are taken: each function
/// records in them the cells it writes and the partials it declares.
struct InstanceTables {
    /// One plan per term of the shape.
    terms: Vec<TermPlan>,
    /// One plan per input of the shape.
    inputs: Vec<InputPlan>,
    /// One plan per watch of the shape.
    watches: Vec<WatchPlan>,
}

impl InstanceTables {
    /// Records that function `function` (the `fi`th analog one) writes what `specification` lists: each write fills its
    /// term, input or watch; a term's `VALUE` written by two functions is an error.
    fn claim_writes(&mut self, reading: &ShapeReading<'_, '_>, function: FunctionIndex, specification: &FunctionSpecification<'_>, fi: usize) -> Result<(), AnalogError> {
        for (position, typed) in specification.writes.iter().enumerate() {
            let write = WritePosition::at(position as u32);
            let (aspect, index) = (typed.write.aspect(), typed.write.index());
            let cells = reading.map.write_cells(function, write).ok_or_else(|| reading.outside("write of function", function.position()))?;
            let slot = |at: usize| cells.get(at).map(|cell| (fi, cell.cell as usize));
            match aspect {
                Aspect::LimitProposed => self.inputs[reading.input(aspect, index)?].proposed = slot(0),
                Aspect::LimitValue => self.inputs[reading.input(aspect, index)?].limited = slot(0),
                Aspect::SmallSignalSourceStrength => {
                    let present = reading.input(aspect, index)?;
                    if self.inputs[present].kind == input::STIM {
                        self.inputs[present].real = slot(0);
                        self.inputs[present].imaginary = slot(1);
                    } else {
                        self.inputs[present].psd = slot(0);
                    }
                }
                Aspect::TermDelay => self.terms[index as usize].delay = slot(0),
                Aspect::TermValue => {
                    let term = &mut self.terms[index as usize];
                    if term.value.is_some() {
                        return Err(AnalogError::device_entry(reading.path, "term", &term.name, &term.origin, "written by two functions".into()));
                    }
                    term.value = slot(0);
                }
                _ => {
                    if let Some(present) = reading.watch(function, write, typed.write)? {
                        self.watches[present].value = slot(0);
                    }
                }
            }
        }
        Ok(())
    }

    /// Records the partials of function `function`: a partial of a term's `VALUE` against a continuous pin is
    /// a direct column, against a held input a `via`; a partial of a `PROPOSED` is one of its columns.
    fn link_partials(&mut self, reading: &ShapeReading<'_, '_>, function: FunctionIndex, specification: &FunctionSpecification<'_>) -> Result<(), AnalogError> {
        for (position, partial) in specification.partials.iter().enumerate() {
            let seed = reading.map.partial_seed(function, position as u32).ok_or_else(|| reading.outside("partial of function", function.position()))? as usize;
            let missing = || reading.outside("partial of function", function.position());
            let read = specification.reads.get(partial.read.position() as usize).ok_or_else(missing)?.read;
            let write = specification.writes.get(partial.write.position() as usize).ok_or_else(missing)?.write;
            let column = AnalogPlan::column(reading, read)?;
            let held = match read.aspect() {
                Aspect::LimitValue | Aspect::SmallSignalSourceValue => Some(reading.input(read.aspect(), read.index())?),
                _ => None,
            };
            match write.aspect() {
                Aspect::TermValue => {
                    let term = &mut self.terms[write.index() as usize];
                    if let Some(column) = column {
                        term.direct.push((seed, column));
                    } else if let Some(input) = held {
                        term.via.push((seed, input));
                    }
                }
                Aspect::LimitProposed => {
                    if let Some(column) = column {
                        let present = reading.input(write.aspect(), write.index())?;
                        self.inputs[present].partial.push((seed, column));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
