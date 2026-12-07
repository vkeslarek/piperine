//! The reading view (step C of the migration, proposal §7.2): a shape read in the vocabulary of the specification.
//! A consumer reads the eleven tables as the specifications an author gives the builder, each row at its typed
//! index; the kind of each function; and the byte length of any read and write. Until the raw layout flips (step D),
//! the view reads the present raw shape and undoes the lowering: the one list of pins becomes the three pin tables
//! (numbered by [`PresentNumbering`]), the inputs and the watches become the analog tables, a `CAP` watch becomes a
//! step bound, and the two cells `RE` and `IM` of a stimulus become one strength.
//!
//! A present shape the builder could not have written (a cell no aspect names, a where condition on another pin) is
//! refused by entry, never read as something else.

use std::fmt;

use crate::function_kind::FunctionKind;
use crate::raw::{
    DEFAULT, GROUND, Partial, Pin, RawShape, ShapeCell, ShapeFunction, ShapeReaction, ShapeStatement, ShapeTerm, Watch, ambient, cell, fn_flag,
    global, input, kind, op, part, pin_flag, reaction_flag, role, statement_flag, watch,
};
use crate::shape::builder::{AspectLengths, SizedRows};
use crate::shape::index::{
    ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, LimitIndex, OperatingPointVariableIndex, ReactionIndex,
    ReadPosition, SmallSignalSourceIndex, TermIndex, TraceIndex, WritePosition,
};
use crate::shape::present_numbering::{PinRow, PresentNumbering};
use crate::shape::specification::{
    Aspect, CommitSiteSpecification, ShapeTables, ContinuousPinSpecification, CrossingSpecification, DiscretePinFlag, DiscretePinSpecification,
    EventPinSpecification, FunctionSpecification, LimitSpecification, Linkage, OperatingPointVariableSpecification, PartialSpecification, Read,
    ReactionSpecification, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, ToleranceSource,
    TraceSpecification, TypedRead, TypedWrite, Write,
};

/// A present shape the view cannot read in the vocabulary of the specification: an entry the builder could not have
/// written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadableShape {
    /// The entry, as `pin p`, `function f` or `reaction r`.
    pub entry: String,
    /// What the vocabulary has no word for.
    pub reason: String,
}

impl UnreadableShape {
    /// A refusal of `entry` for `reason`.
    fn of(entry: &str, reason: String) -> UnreadableShape {
        UnreadableShape { entry: entry.to_string(), reason }
    }
}

impl fmt::Display for UnreadableShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.entry, self.reason)
    }
}

impl std::error::Error for UnreadableShape {}

/// What one present input is: a row of the limit table or of the small-signal source table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputRow {
    /// A limit.
    Limit(LimitIndex),
    /// A small-signal source of its kind.
    Source(SmallSignalSourceIndex, SmallSignalSourceKind),
}

/// What one present watch is: a row of an analog table, or the cell of a step bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WatchRow {
    /// A crossing.
    Crossing(CrossingIndex),
    /// An operating-point variable.
    Variable(OperatingPointVariableIndex),
    /// A trace.
    Trace(TraceIndex),
    /// The cell a function's step-bound write lowered to.
    StepBound,
}

/// A shape read in the vocabulary of the specification: the eleven tables, each row at its typed index.
#[derive(Clone, Debug)]
pub struct ShapeView<'a> {
    /// The present raw shape read.
    raw: &'a RawShape<'a>,
    /// Both numberings of its pins.
    numbering: PresentNumbering,
    /// What each present input is.
    inputs: Vec<InputRow>,
    /// What each present watch is.
    watches: Vec<WatchRow>,
    /// The eleven tables read.
    tables: ShapeTables<'a>,
}

impl<'a> ShapeView<'a> {
    /// The linkage of each present global, by its `global::*` constant.
    const GLOBALS: [(u32, Linkage); 10] = [
        (global::TEMPERATURE, Linkage::temperature()),
        (global::TEMPERATURE_GIVEN, Linkage::temperature_given()),
        (global::RESOLUTION, Linkage::resolution()),
        (global::DC, Linkage::analysis_dc()),
        (global::TRAN, Linkage::analysis_transient()),
        (global::AC, Linkage::analysis_ac()),
        (global::NOISE, Linkage::analysis_noise()),
        (global::START, Linkage::start()),
        (global::SETTLE, Linkage::settle()),
        (global::NAMED, Linkage::session_parameter()),
    ];

    /// The discrete pin flag of each present pin flag but `HAS_CHECK`.
    const DISCRETE_FLAGS: [(u32, DiscretePinFlag); 4] = [
        (pin_flag::STRUCTURAL, DiscretePinFlag::Structural),
        (pin_flag::QUIET, DiscretePinFlag::Untracked),
        (pin_flag::RELAX, DiscretePinFlag::RelaxedLoopAllowed),
        (pin_flag::RECORD, DiscretePinFlag::RecordStream),
    ];

    /// The aspect of the call environment each present `ambient::*` constant is.
    const ENVIRONMENT: [(u32, Aspect); 7] = [
        (ambient::TIME, Aspect::Time),
        (ambient::FREQ, Aspect::Frequency),
        (ambient::STATIC, Aspect::Equilibrium),
        (ambient::GMIN, Aspect::MinimumConductance),
        (ambient::SOURCE_SCALE, Aspect::SourceScale),
        (ambient::TICK, Aspect::Tick),
        (ambient::HORIZON, Aspect::Horizon),
    ];

    /// The byte where the imaginary part of a stimulus strength starts.
    const IMAGINARY_OFFSET: u32 = 8;

    /// Reads `raw` in the vocabulary of the specification; refuses an entry the builder could not have written.
    pub fn of(raw: &'a RawShape<'a>) -> Result<ShapeView<'a>, UnreadableShape> {
        let mut view = ShapeView {
            raw,
            numbering: PresentNumbering::of(raw),
            inputs: Vec::new(),
            watches: Vec::new(),
            tables: ShapeTables::default(),
        };
        view.read_pins()?;
        for term in raw.terms.iter() {
            let term = view.term(term)?;
            view.tables.terms.push(term);
        }
        view.read_inputs()?;
        view.read_watches()?;
        for function in raw.functions.iter() {
            let function = view.function(function)?;
            view.tables.functions.push(function);
        }
        for reaction in raw.reactions.iter() {
            let reaction = view.reaction(reaction)?;
            view.tables.reactions.push(reaction);
        }
        Ok(view)
    }

    // ─── What a consumer reads ──────────────────────────────────────────────

    /// The present `ambient::*` constant of a call-environment aspect; `None` for an aspect that is no part of the
    /// environment. A solver that fills a frame cell from its own state reaches the cell's constant through it.
    pub fn ambient_constant(aspect: Aspect) -> Option<u32> {
        Self::ENVIRONMENT.iter().find(|(_, environment)| *environment == aspect).map(|(constant, _)| *constant)
    }

    /// The present raw shape the view reads.
    pub fn raw(&self) -> &'a RawShape<'a> {
        self.raw
    }

    /// Both numberings of the pins: a row of a pin table and the present pin index it lowered to.
    pub fn numbering(&self) -> &PresentNumbering {
        &self.numbering
    }

    /// The eleven tables, each a list in index order.
    pub fn tables(&self) -> &ShapeTables<'a> {
        &self.tables
    }

    /// The continuous pin table, each row with its index.
    pub fn continuous_pins(&self) -> impl Iterator<Item = (ContinuousPinIndex, &ContinuousPinSpecification<'a>)> {
        self.tables.continuous_pins.iter().enumerate().map(|(row, pin)| (ContinuousPinIndex::at(row as u32), pin))
    }

    /// The discrete pin table, each row with its index.
    pub fn discrete_pins(&self) -> impl Iterator<Item = (DiscretePinIndex, &DiscretePinSpecification<'a>)> {
        self.tables.discrete_pins.iter().enumerate().map(|(row, pin)| (DiscretePinIndex::at(row as u32), pin))
    }

    /// The event pin table, each row with its index.
    pub fn event_pins(&self) -> impl Iterator<Item = (EventPinIndex, &EventPinSpecification<'a>)> {
        self.tables.event_pins.iter().enumerate().map(|(row, pin)| (EventPinIndex::at(row as u32), pin))
    }

    /// The term table, each row with its index.
    pub fn terms(&self) -> impl Iterator<Item = (TermIndex, &TermSpecification<'a>)> {
        self.tables.terms.iter().enumerate().map(|(row, term)| (TermIndex::at(row as u32), term))
    }

    /// The limit table, each row with its index.
    pub fn limits(&self) -> impl Iterator<Item = (LimitIndex, &LimitSpecification<'a>)> {
        self.tables.limits.iter().enumerate().map(|(row, limit)| (LimitIndex::at(row as u32), limit))
    }

    /// The small-signal source table, each row with its index.
    pub fn small_signal_sources(&self) -> impl Iterator<Item = (SmallSignalSourceIndex, &SmallSignalSourceSpecification<'a>)> {
        self.tables.small_signal_sources.iter().enumerate().map(|(row, source)| (SmallSignalSourceIndex::at(row as u32), source))
    }

    /// The crossing table, each row with its index.
    pub fn crossings(&self) -> impl Iterator<Item = (CrossingIndex, &CrossingSpecification<'a>)> {
        self.tables.crossings.iter().enumerate().map(|(row, crossing)| (CrossingIndex::at(row as u32), crossing))
    }

    /// The operating-point variable table, each row with its index.
    pub fn operating_point_variables(&self) -> impl Iterator<Item = (OperatingPointVariableIndex, &OperatingPointVariableSpecification<'a>)> {
        self.tables.operating_point_variables.iter().enumerate().map(|(row, variable)| (OperatingPointVariableIndex::at(row as u32), variable))
    }

    /// The trace table, each row with its index.
    pub fn traces(&self) -> impl Iterator<Item = (TraceIndex, &TraceSpecification<'a>)> {
        self.tables.traces.iter().enumerate().map(|(row, trace)| (TraceIndex::at(row as u32), trace))
    }

    /// The function table, each row with its index.
    pub fn functions(&self) -> impl Iterator<Item = (FunctionIndex, &FunctionSpecification<'a>)> {
        self.tables.functions.iter().enumerate().map(|(row, function)| (FunctionIndex::at(row as u32), function))
    }

    /// The reaction table, each row with its index.
    pub fn reactions(&self) -> impl Iterator<Item = (ReactionIndex, &ReactionSpecification<'a>)> {
        self.tables.reactions.iter().enumerate().map(|(row, reaction)| (ReactionIndex::at(row as u32), reaction))
    }

    /// The kind of a function (ABI §7.2); `None` past the function table.
    pub fn function_kind(&self, function: FunctionIndex) -> Option<FunctionKind> {
        self.tables.functions.get(function.position() as usize).map(FunctionKind::of)
    }

    /// The byte length a read of `read` has (ABI §7.1); `None` when the row it names does not exist.
    pub fn read_length(&self, read: Read) -> Option<u32> {
        AspectLengths::length_of(self, read.aspect(), read.index(), read.element_number())
    }

    /// The byte length a write of `write` has (ABI §7.1); `None` when the row it names does not exist.
    pub fn write_length(&self, write: Write) -> Option<u32> {
        AspectLengths::length_of(self, write.aspect(), write.index(), 0)
    }

    // ─── Pins ───────────────────────────────────────────────────────────────

    /// The three pin tables, each in the order of its pins in the present list.
    fn read_pins(&mut self) -> Result<(), UnreadableShape> {
        let mut next_port = 0;
        for (present, pin) in self.raw.pins.iter().enumerate() {
            let entry = format!("pin {}", pin.name.as_str());
            let linkage = Self::linkage(pin, &mut next_port, &entry)?;
            match pin.kind {
                kind::CONTINUOUS => self.tables.continuous_pins.push(Self::continuous_pin(pin, linkage, &entry)?),
                kind::DISCRETE => self.tables.discrete_pins.push(Self::discrete_pin(pin, linkage, present as u32, &entry)?),
                kind::EVENT => self.tables.event_pins.push(Self::event_pin(pin, linkage, &entry)?),
                other => return Err(UnreadableShape::of(&entry, format!("pin kind {other} is no pin table"))),
            }
        }
        Ok(())
    }

    /// The linkage of a present pin: a port's position is its rank among the ports, which the lowering sorts.
    fn linkage(pin: &Pin<'_>, next_port: &mut u32, entry: &str) -> Result<Linkage, UnreadableShape> {
        let linkage = match pin.role {
            role::PRIVATE => Linkage::private(),
            role::PARAM => Linkage::parameter(),
            role::PORT => {
                *next_port += 1;
                Linkage::port(*next_port - 1)
            }
            role::GLOBAL => Self::GLOBALS
                .iter()
                .find(|(constant, _)| *constant == pin.global)
                .map(|(_, linkage)| *linkage)
                .ok_or_else(|| UnreadableShape::of(entry, format!("global {} is no linkage", pin.global)))?,
            other => return Err(UnreadableShape::of(entry, format!("role {other} is no linkage"))),
        };
        Ok(if pin.flags & pin_flag::OPTIONAL != 0 { linkage.optional() } else { linkage })
    }

    /// An event pin: a name, an origin and a linkage. It has no options (ABI §4.3), so any pin flag but `OPTIONAL`,
    /// which is part of its linkage, is refused.
    fn event_pin(pin: &'a Pin<'a>, linkage: Linkage, entry: &str) -> Result<EventPinSpecification<'a>, UnreadableShape> {
        let options = pin.flags & !pin_flag::OPTIONAL;
        if options != 0 {
            return Err(UnreadableShape::of(entry, format!("an event pin has no options, but it sets the pin flags {options:#x}")));
        }
        Ok(EventPinSpecification::new(pin.name.as_str(), linkage).origin(pin.origin.as_str()))
    }

    /// A continuous pin: `HAS_INIT` is its hold potential, a tolerance of 0.0 is one not given.
    fn continuous_pin(pin: &'a Pin<'a>, linkage: Linkage, entry: &str) -> Result<ContinuousPinSpecification<'a>, UnreadableShape> {
        let mut specification = ContinuousPinSpecification::new(pin.name.as_str(), linkage).origin(pin.origin.as_str()).unit(pin.unit.as_str());
        if pin.flags & pin_flag::HAS_INIT != 0 {
            let bytes: [u8; 8] = pin.initial_value.as_slice().try_into().map_err(|_| UnreadableShape::of(entry, "a hold potential is not one real".to_string()))?;
            specification = specification.hold_potential(f64::from_le_bytes(bytes));
        }
        if pin.abstol[0] != 0.0 {
            specification = specification.potential_tolerance(pin.abstol[0]);
        }
        if pin.abstol[1] != 0.0 {
            specification = specification.flow_tolerance(pin.abstol[1]);
        }
        Ok(specification)
    }

    /// A discrete pin: its flags, `HAS_CHECK` on itself as a where condition, `HAS_INIT` as its initial value, a
    /// `count` above 0 as its element count.
    fn discrete_pin(pin: &'a Pin<'a>, linkage: Linkage, itself: u32, entry: &str) -> Result<DiscretePinSpecification<'a>, UnreadableShape> {
        let mut specification =
            DiscretePinSpecification::new(pin.name.as_str(), &pin.layout, linkage).origin(pin.origin.as_str()).unit(pin.unit.as_str());
        for (present, flag) in Self::DISCRETE_FLAGS {
            if pin.flags & present != 0 {
                specification = specification.flag(flag);
            }
        }
        if pin.flags & pin_flag::HAS_CHECK != 0 {
            if pin.check != itself {
                return Err(UnreadableShape::of(entry, format!("its where condition is pin {}, not the pin itself", pin.check)));
            }
            specification = specification.flag(DiscretePinFlag::WhereCondition);
        }
        if pin.flags & pin_flag::HAS_INIT != 0 {
            specification = specification.initial_value(pin.initial_value.as_slice());
        }
        if pin.count > 0 {
            specification = specification.element_count(pin.count);
        }
        Ok(specification)
    }

    // ─── The analog tables ──────────────────────────────────────────────────

    /// A term, its ends and tolerances at the rows of their tables.
    fn term(&self, term: &'a ShapeTerm<'a>) -> Result<TermSpecification<'a>, UnreadableShape> {
        let entry = format!("term {}", term.name.as_str());
        let operator = match term.op {
            op::FLOW => TermOperator::Direct,
            op::DDT => TermOperator::TimeDerivative,
            op::DELAY => TermOperator::Delay,
            other => return Err(UnreadableShape::of(&entry, format!("operator {other} is no term operator"))),
        };
        let (positive, negative) = (self.term_end(term.plus, &entry)?, self.term_end(term.minus, &entry)?);
        let (state, delay) = (self.tolerance(term.abstol, &entry)?, self.tolerance(term.max, &entry)?);
        Ok(TermSpecification::new(term.name.as_str(), operator, positive, negative).origin(term.origin.as_str()).state_tolerance(state).maximum_delay(delay))
    }

    /// A term's end: `GROUND`, or a continuous pin.
    fn term_end(&self, present: u32, entry: &str) -> Result<TermEnd, UnreadableShape> {
        if present == GROUND {
            return Ok(TermEnd::Ground);
        }
        self.numbering.continuous_pin_at(present).map(TermEnd::Pin).ok_or_else(|| UnreadableShape::of(entry, format!("pin {present} is no continuous pin")))
    }

    /// A tolerance or bound: `DEFAULT`, or a discrete pin.
    fn tolerance(&self, present: u32, entry: &str) -> Result<ToleranceSource, UnreadableShape> {
        if present == DEFAULT {
            return Ok(ToleranceSource::SessionDefault);
        }
        self.numbering
            .discrete_pin_at(present)
            .map(ToleranceSource::Pin)
            .ok_or_else(|| UnreadableShape::of(entry, format!("pin {present} is no discrete pin")))
    }

    /// The limits and the small-signal sources, each input in the table of its kind.
    fn read_inputs(&mut self) -> Result<(), UnreadableShape> {
        for item in self.raw.inputs.iter() {
            let (name, origin) = (item.name.as_str(), item.origin.as_str());
            let source_kind = match item.kind {
                input::LIMIT => {
                    self.inputs.push(InputRow::Limit(LimitIndex::at(self.tables.limits.len() as u32)));
                    self.tables.limits.push(LimitSpecification::new(name).origin(origin));
                    continue;
                }
                input::NOISE => SmallSignalSourceKind::Noise,
                input::STIM => SmallSignalSourceKind::Stimulus,
                other => return Err(UnreadableShape::of(&format!("input {name}"), format!("input kind {other} is no analog table"))),
            };
            self.inputs.push(InputRow::Source(SmallSignalSourceIndex::at(self.tables.small_signal_sources.len() as u32), source_kind));
            self.tables.small_signal_sources.push(SmallSignalSourceSpecification::new(name, source_kind).origin(origin));
        }
        Ok(())
    }

    /// The crossings, the operating-point variables and the traces, each watch in the table of its kind; a `CAP`
    /// watch is the cell of a step bound, in no table.
    fn read_watches(&mut self) -> Result<(), UnreadableShape> {
        for item in self.raw.watches.iter() {
            let row = match item.kind {
                watch::CROSS => {
                    let crossing = self.crossing(item)?;
                    self.tables.crossings.push(crossing);
                    WatchRow::Crossing(CrossingIndex::at(self.tables.crossings.len() as u32 - 1))
                }
                watch::VAR => {
                    self.tables.operating_point_variables.push(OperatingPointVariableSpecification::new(item.name.as_str(), &item.layout).origin(item.origin.as_str()));
                    WatchRow::Variable(OperatingPointVariableIndex::at(self.tables.operating_point_variables.len() as u32 - 1))
                }
                watch::TRACE => {
                    self.tables.traces.push(TraceSpecification::new(item.name.as_str(), &item.layout).origin(item.origin.as_str()));
                    WatchRow::Trace(TraceIndex::at(self.tables.traces.len() as u32 - 1))
                }
                watch::CAP => WatchRow::StepBound,
                other => return Err(UnreadableShape::of(&format!("watch {}", item.name.as_str()), format!("watch kind {other} is no analog table"))),
            };
            self.watches.push(row);
        }
        Ok(())
    }

    /// A crossing: the event pin it fires and its two tolerances.
    fn crossing(&self, item: &'a Watch<'a>) -> Result<CrossingSpecification<'a>, UnreadableShape> {
        let entry = format!("crossing {}", item.name.as_str());
        let event = self.numbering.event_pin_at(item.event).ok_or_else(|| UnreadableShape::of(&entry, format!("pin {} is no event pin", item.event)))?;
        let (time, value) = (self.tolerance(item.ttol, &entry)?, self.tolerance(item.etol, &entry)?);
        Ok(CrossingSpecification::new(item.name.as_str(), event).origin(item.origin.as_str()).time_tolerance(time).value_tolerance(value))
    }

    // ─── Code ───────────────────────────────────────────────────────────────

    /// The read a present cell is, of element 0; `None` for a cell no readable aspect names.
    fn read_of(&self, read: &ShapeCell) -> Option<Read> {
        let (aspect, index) = match read.kind {
            cell::PIN => match (self.numbering.row(read.index)?, read.part) {
                (PinRow::Continuous(pin), part::VALUE) => (Aspect::ContinuousPinValue, pin.position()),
                (PinRow::Discrete(pin), part::VALUE) => (Aspect::DiscretePinValue, pin.position()),
                (PinRow::Discrete(pin), part::PREVIOUS) => (Aspect::DiscretePinPrevious, pin.position()),
                (PinRow::Discrete(pin), part::CHANGED) => (Aspect::DiscretePinChanged, pin.position()),
                (PinRow::Event(pin), part::CHANGED) => (Aspect::EventPinFired, pin.position()),
                _ => return None,
            },
            cell::INPUT => match (*self.inputs.get(read.index as usize)?, read.part) {
                (InputRow::Limit(limit), part::VALUE) => (Aspect::LimitValue, limit.position()),
                (InputRow::Limit(limit), part::LAST) => (Aspect::LimitPrevious, limit.position()),
                (InputRow::Limit(limit), part::AGE) => (Aspect::LimitAge, limit.position()),
                (InputRow::Source(source, _), part::VALUE) => (Aspect::SmallSignalSourceValue, source.position()),
                _ => return None,
            },
            cell::AMBIENT if read.part == part::VALUE => (Self::ENVIRONMENT.iter().find(|(constant, _)| *constant == read.index)?.1, 0),
            _ => return None,
        };
        Some(Read { aspect, index, element: 0 })
    }

    /// The reads of a function or reaction, each with its element and the byte length its aspect gives.
    fn reads(&self, cells: &[&ShapeCell], elements: &[u64], entry: &str) -> Result<Vec<TypedRead>, UnreadableShape> {
        let mut reads = Vec::with_capacity(cells.len());
        for (position, read) in cells.iter().enumerate() {
            let element = elements.get(position).copied().unwrap_or(0);
            let unread = || UnreadableShape::of(entry, format!("read {position} names {read:?}, which no readable aspect is"));
            let read = self.read_of(read).ok_or_else(unread)?.element(element);
            let byte_length = self.read_length(read).ok_or_else(unread)?;
            reads.push(TypedRead { read, byte_length });
        }
        Ok(reads)
    }

    /// The write the present cells from `at` begin, and how many cells it takes: two for a stimulus strength (`RE`
    /// then `IM` of one input), one for any other. `None` for a cell no writable aspect names.
    fn write_of(&self, cells: &[&ShapeCell], at: usize) -> Option<(Write, usize)> {
        let written = cells[at];
        let (aspect, index, taken) = match written.kind {
            cell::PIN => match (self.numbering.row(written.index)?, written.part) {
                (PinRow::Discrete(pin), part::VALUE) => (Aspect::DiscretePinValue, pin.position(), 1),
                (PinRow::Event(pin), part::CHANGED) => (Aspect::EventPinFired, pin.position(), 1),
                _ => return None,
            },
            cell::TERM if (written.index as usize) < self.tables.terms.len() => match written.part {
                part::VALUE => (Aspect::TermValue, written.index, 1),
                part::TIME => (Aspect::TermDelay, written.index, 1),
                _ => return None,
            },
            cell::INPUT => match (*self.inputs.get(written.index as usize)?, written.part) {
                (InputRow::Limit(limit), part::LIMITED) => (Aspect::LimitValue, limit.position(), 1),
                (InputRow::Limit(limit), part::PROPOSED) => (Aspect::LimitProposed, limit.position(), 1),
                (InputRow::Source(source, SmallSignalSourceKind::Noise), part::PSD) => (Aspect::SmallSignalSourceStrength, source.position(), 1),
                (InputRow::Source(source, SmallSignalSourceKind::Stimulus), part::RE) => {
                    let imaginary = cells.get(at + 1)?;
                    if (imaginary.kind, imaginary.index, imaginary.part) != (cell::INPUT, written.index, part::IM) {
                        return None;
                    }
                    (Aspect::SmallSignalSourceStrength, source.position(), 2)
                }
                _ => return None,
            },
            cell::WATCH if written.part == part::VALUE => match *self.watches.get(written.index as usize)? {
                WatchRow::Crossing(crossing) => (Aspect::CrossingValue, crossing.position(), 1),
                WatchRow::Variable(variable) => (Aspect::OperatingPointVariableValue, variable.position(), 1),
                WatchRow::Trace(trace) => (Aspect::TraceRecord, trace.position(), 1),
                WatchRow::StepBound => (Aspect::StepBound, 0, 1),
            },
            _ => return None,
        };
        Some((Write { aspect, index }, taken))
    }

    /// The writes of a function, each with its byte length, and for each present cell the write it belongs to and the
    /// byte of that write where the cell starts.
    fn writes(&self, cells: &[&ShapeCell], entry: &str) -> Result<(Vec<TypedWrite>, Vec<(u32, u32)>), UnreadableShape> {
        let (mut writes, mut cell_starts) = (Vec::new(), Vec::new());
        let mut at = 0;
        while at < cells.len() {
            let unwritten = || UnreadableShape::of(entry, format!("write cell {at} names {:?}, which no writable aspect is", cells[at]));
            let (write, taken) = self.write_of(cells, at).ok_or_else(unwritten)?;
            let byte_length = self.write_length(write).ok_or_else(unwritten)?;
            let position = writes.len() as u32;
            cell_starts.extend((0..taken as u32).map(|part| (position, part * Self::IMAGINARY_OFFSET)));
            writes.push(TypedWrite { write, byte_length });
            at += taken;
        }
        Ok((writes, cell_starts))
    }

    /// A partial with its write moved back from the present cell to the write it belongs to.
    fn partial(partial: &Partial, cell_starts: &[(u32, u32)], entry: &str) -> Result<PartialSpecification, UnreadableShape> {
        let &(write, start) =
            cell_starts.get(partial.write as usize).ok_or_else(|| UnreadableShape::of(entry, format!("a partial names write cell {}, past the writes", partial.write)))?;
        Ok(PartialSpecification { write: WritePosition::at(write), write_offset: start + partial.to, read: ReadPosition::at(partial.read), read_offset: partial.at })
    }

    /// One function in the vocabulary of the specification.
    fn function(&self, function: &'a ShapeFunction<'a>) -> Result<FunctionSpecification<'a>, UnreadableShape> {
        let entry = format!("function {}", function.name.as_str());
        let elements: Vec<u64> = function.elements.iter().copied().collect();
        let reads = self.reads(&function.reads.iter().collect::<Vec<_>>(), &elements, &entry)?;
        let (writes, cell_starts) = self.writes(&function.writes.iter().collect::<Vec<_>>(), &entry)?;
        let partials = function.partials.iter().map(|partial| Self::partial(partial, &cell_starts, &entry)).collect::<Result<Vec<_>, _>>()?;
        let mut specification = FunctionSpecification::new(function.name.as_str()).origin(function.origin.as_str());
        specification.owns_limit_correction = function.flags & fn_flag::OWNS_CORRECTION != 0;
        (specification.reads, specification.writes, specification.partials) = (reads, writes, partials);
        Ok(specification)
    }

    /// The commit site a statement is: its target pin, its byte range, `REPLACE` and `LATER`.
    fn commit_site(&self, statement: &ShapeStatement, entry: &str) -> Result<CommitSiteSpecification, UnreadableShape> {
        let target = match self.numbering.row(statement.pin) {
            Some(PinRow::Discrete(pin)) => Write::discrete_pin_value(pin),
            Some(PinRow::Event(pin)) => Write::event_pin_fired(pin),
            _ => return Err(UnreadableShape::of(entry, format!("a commit site names pin {}, which no commit target is", statement.pin))),
        };
        let mut site = CommitSiteSpecification::new(target, statement.offset, statement.len);
        if statement.flags & statement_flag::REPLACE != 0 {
            site = site.replaces_pending();
        }
        if statement.flags & statement_flag::LATER != 0 {
            site = site.minimum_delay(statement.min_after);
        }
        Ok(site)
    }

    /// One reaction in the vocabulary of the specification.
    fn reaction(&self, reaction: &'a ShapeReaction<'a>) -> Result<ReactionSpecification<'a>, UnreadableShape> {
        let entry = format!("reaction {}", reaction.name.as_str());
        let mut specification = ReactionSpecification::new(reaction.name.as_str()).origin(reaction.origin.as_str());
        for present in reaction.on.iter() {
            let event = self.numbering.event_pin_at(*present).ok_or_else(|| UnreadableShape::of(&entry, format!("pin {present} is no event pin")))?;
            specification.triggered_by(event);
        }
        let elements: Vec<u64> = reaction.elements.iter().copied().collect();
        specification.reads = self.reads(&reaction.reads.iter().collect::<Vec<_>>(), &elements, &entry)?;
        specification.commit_sites = reaction.writes.iter().map(|statement| self.commit_site(statement, &entry)).collect::<Result<Vec<_>, _>>()?;
        specification.irreversible = reaction.flags & reaction_flag::IRREVERSIBLE != 0;
        Ok(specification)
    }
}

impl SizedRows for ShapeView<'_> {
    fn discrete_pin_size(&self, row: usize) -> Option<u32> {
        self.tables.discrete_pins.get(row).map(|pin| pin.layout.size)
    }

    fn small_signal_source_kind(&self, row: usize) -> Option<SmallSignalSourceKind> {
        self.tables.small_signal_sources.get(row).map(|source| source.kind)
    }

    fn operating_point_variable_size(&self, row: usize) -> Option<u32> {
        self.tables.operating_point_variables.get(row).map(|variable| variable.layout.size)
    }

    fn trace_size(&self, row: usize) -> Option<u32> {
        self.tables.traces.get(row).map(|trace| trace.layout.size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{BIT, BYTE, F64, HIGH};
    use crate::raw::ArrayView;
    use crate::shape::builder::ShapeBuilder;
    use crate::shape::lowering::Lowering;
    use crate::shape::specification::{
        CrossingSpecification, LimitSpecification, OperatingPointVariableSpecification, SmallSignalSourceSpecification, TermSpecification,
        TraceSpecification,
    };
    use crate::shape::{PinSpec, ShapeBuffer, ShapeFunctionSpec, TermSpec};

    /// A builder lowered without the validator, so one test can hold rows no single device would.
    struct Lowered {
        buffer: ShapeBuffer,
    }

    impl Lowered {
        fn of(builder: &ShapeBuilder) -> Lowered {
            Lowered { buffer: Lowering::of(builder).expect("the shape lowers").buffer }
        }

        fn view(&self) -> ShapeView<'_> {
            ShapeView::of(self.buffer.shape()).expect("the view reads the shape")
        }

        /// The view of the lowered builder reads back every table as the builder was given it.
        fn reads_back(builder: &ShapeBuilder) {
            let lowered = Lowered::of(builder);
            assert_eq!(lowered.view().tables(), &builder.tables());
        }

        /// A builder whose one analog function reads every readable aspect but the pins' and writes every analog one.
        fn analog_function_builder() -> ShapeBuilder {
            let mut builder = ShapeBuilder::new();
            let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
            let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
            let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
            let d = builder.term(TermSpecification::new("d", TermOperator::Delay, TermEnd::Pin(p), TermEnd::Ground));
            let vd = builder.limit(LimitSpecification::new("vd"));
            let shot = builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
            let drive = builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus));
            let rise = builder.crossing(CrossingSpecification::new("rise", up));
            let gm = builder.operating_point_variable(OperatingPointVariableSpecification::new("gm", &F64));
            let record = builder.trace(TraceSpecification::new("record", &F64));
            let mut function = FunctionSpecification::new("analog").origin("f.msl:9:1");
            let v = function.read::<f64>(Read::continuous_pin_value(p));
            function.read::<f64>(Read::limit_value(vd));
            function.read::<f64>(Read::limit_previous(vd));
            function.read::<u8>(Read::limit_age(vd));
            function.read::<f64>(Read::small_signal_source_value(drive));
            for read in [Read::time(), Read::frequency(), Read::minimum_conductance(), Read::source_scale(), Read::tick(), Read::horizon()] {
                function.read::<f64>(read);
            }
            let equilibrium = function.read::<u8>(Read::equilibrium());
            let strength = function.write_bytes(Write::small_signal_source_strength(drive), 16);
            let current = function.write::<f64>(Write::term_value(i));
            function.write::<f64>(Write::term_delay(d));
            function.write::<f64>(Write::limit_value(vd));
            function.write::<f64>(Write::limit_proposed(vd));
            function.write::<f64>(Write::small_signal_source_strength(shot));
            function.write::<f64>(Write::crossing_value(rise));
            function.write::<f64>(Write::operating_point_variable_value(gm));
            function.write::<f64>(Write::trace_record(record));
            function.write::<f64>(Write::step_bound());
            function.partial(current, v);
            function.partial_at(strength, 8, v, 0);
            function.partial_at(strength, 0, equilibrium, 0);
            function.owns_limit_correction();
            builder.function(function);
            builder
        }
    }

    #[test]
    fn every_linkage_and_every_field_of_the_three_pin_tables_read_back() {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("gain", &F64, Linkage::parameter()).initial_value(&[0, 0, 0, 0, 0, 0, 240, 63]).unit("V"));
        builder.discrete_pin(DiscretePinSpecification::new("mode", &BYTE, Linkage::parameter().optional()));
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)).unit("V").hold_potential(0.5).potential_tolerance(1e-6).flow_tolerance(1e-12));
        builder.discrete_pin(
            DiscretePinSpecification::new("q", &BIT, Linkage::port(1).optional())
                .origin("q.msl:3:7")
                .flag(DiscretePinFlag::Structural)
                .flag(DiscretePinFlag::Untracked)
                .flag(DiscretePinFlag::RelaxedLoopAllowed)
                .flag(DiscretePinFlag::RecordStream)
                .initial_value(&HIGH),
        );
        builder.event_pin(EventPinSpecification::new("fire", Linkage::port(2)).origin("e.msl:1:1"));
        builder.continuous_pin(ContinuousPinSpecification::new("inner", Linkage::private()));
        builder.discrete_pin(DiscretePinSpecification::new("enable", &BIT, Linkage::private()).flag(DiscretePinFlag::WhereCondition));
        builder.discrete_pin(DiscretePinSpecification::new("bank", &F64, Linkage::private()).element_count(4));
        let globals = [
            Linkage::temperature(),
            Linkage::temperature_given(),
            Linkage::resolution(),
            Linkage::analysis_dc(),
            Linkage::analysis_transient(),
            Linkage::analysis_ac(),
            Linkage::analysis_noise(),
            Linkage::start().optional(),
            Linkage::settle(),
            Linkage::session_parameter(),
        ];
        for linkage in globals {
            builder.discrete_pin(DiscretePinSpecification::new("global", &F64, linkage));
        }
        builder.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        Lowered::reads_back(&builder);
    }

    #[test]
    fn the_analog_tables_read_back_from_the_terms_the_inputs_and_the_watches() {
        let mut builder = ShapeBuilder::new();
        let tolerance = builder.discrete_pin(DiscretePinSpecification::new("tolerance", &F64, Linkage::parameter()));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin("t.msl:1:1"));
        builder.term(TermSpecification::new("q", TermOperator::TimeDerivative, TermEnd::Pin(p), TermEnd::Ground).state_tolerance(ToleranceSource::Pin(tolerance)));
        builder.term(TermSpecification::new("d", TermOperator::Delay, TermEnd::Ground, TermEnd::Pin(n)).maximum_delay(ToleranceSource::Pin(tolerance)));
        builder.limit(LimitSpecification::new("vd").origin("l.msl:2:2"));
        builder.limit(LimitSpecification::new("vg"));
        builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
        builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus).origin("s.msl:3:3"));
        builder.crossing(CrossingSpecification::new("rise", up).time_tolerance(ToleranceSource::Pin(tolerance)).value_tolerance(ToleranceSource::Pin(tolerance)));
        builder.operating_point_variable(OperatingPointVariableSpecification::new("gm", &F64).origin("v.msl:4:4"));
        builder.trace(TraceSpecification::new("record", &BYTE));
        Lowered::reads_back(&builder);
    }

    #[test]
    fn an_analog_function_reads_back_with_one_strength_for_the_two_cells_of_a_stimulus_and_its_partials_moved_back() {
        let builder = Lowered::analog_function_builder();
        Lowered::reads_back(&builder);
        let lowered = Lowered::of(&builder);
        let view = lowered.view();
        assert_eq!(view.function_kind(FunctionIndex::at(0)), Some(FunctionKind::Analog));
        assert_eq!(view.function_kind(FunctionIndex::at(1)), None);
        assert_eq!(view.write_length(Write::small_signal_source_strength(SmallSignalSourceIndex::at(1))), Some(16));
    }

    #[test]
    fn a_digital_function_and_a_reaction_read_back_with_their_elements_and_commit_sites() {
        let mut builder = ShapeBuilder::new();
        let clock = builder.discrete_pin(DiscretePinSpecification::new("clock", &BIT, Linkage::port(0)));
        let bank = builder.discrete_pin(DiscretePinSpecification::new("bank", &F64, Linkage::port(1)).element_count(4));
        let stored = builder.discrete_pin(DiscretePinSpecification::new("stored", &F64, Linkage::private()));
        let rise = builder.event_pin(EventPinSpecification::new("rise", Linkage::private()));
        let fall = builder.event_pin(EventPinSpecification::new("fall", Linkage::private()));
        let mut edge = FunctionSpecification::new("edge");
        edge.read::<u8>(Read::discrete_pin_value(clock));
        edge.read::<u8>(Read::discrete_pin_previous(clock));
        edge.read::<u8>(Read::discrete_pin_changed(clock));
        edge.read::<u8>(Read::event_pin_fired(fall));
        edge.write::<u8>(Write::event_pin_fired(rise));
        edge.write::<f64>(Write::discrete_pin_value(stored));
        builder.function(edge);
        let mut sample = ReactionSpecification::new("sample").origin("r.msl:5:5");
        sample.triggered_by(rise);
        sample.triggered_by(fall);
        sample.read_array(Read::discrete_pin_value(bank));
        sample.read::<f64>(Read::discrete_pin_value(bank).element(2));
        sample.read::<u64>(Read::tick());
        sample.commit_site(CommitSiteSpecification::discrete_pin(stored, 0, 8).replaces_pending().minimum_delay(1e-9));
        sample.commit_site(CommitSiteSpecification::new(Write::discrete_pin_value(bank), 8, 8));
        sample.commit_site(CommitSiteSpecification::event_pin(fall));
        sample.irreversible();
        builder.reaction(sample);
        Lowered::reads_back(&builder);
        let lowered = Lowered::of(&builder);
        let view = lowered.view();
        assert_eq!(view.function_kind(FunctionIndex::at(0)), Some(FunctionKind::Digital));
        assert_eq!(view.read_length(Read::discrete_pin_value(bank).whole_array()), Some(size_of::<ArrayView>() as u32));
        assert_eq!(view.read_length(Read::discrete_pin_value(DiscretePinIndex::at(3))), None);
    }

    #[test]
    fn the_tables_iterate_each_row_with_its_index() {
        let builder = Lowered::analog_function_builder();
        let lowered = Lowered::of(&builder);
        let view = lowered.view();
        assert_eq!(view.continuous_pins().map(|(index, pin)| (index.position(), pin.name)).collect::<Vec<_>>(), [(0, "p")]);
        assert_eq!(view.event_pins().map(|(index, pin)| (index.position(), pin.name)).collect::<Vec<_>>(), [(0, "up")]);
        assert_eq!(view.terms().map(|(index, term)| (index.position(), term.name)).collect::<Vec<_>>(), [(0, "i"), (1, "d")]);
        assert_eq!(view.limits().map(|(index, limit)| (index.position(), limit.name)).collect::<Vec<_>>(), [(0, "vd")]);
        assert_eq!(view.small_signal_sources().map(|(index, source)| (index.position(), source.name)).collect::<Vec<_>>(), [(0, "shot"), (1, "drive")]);
        assert_eq!(view.crossings().map(|(index, crossing)| (index.position(), crossing.name)).collect::<Vec<_>>(), [(0, "rise")]);
        assert_eq!(view.operating_point_variables().map(|(index, variable)| (index.position(), variable.name)).collect::<Vec<_>>(), [(0, "gm")]);
        assert_eq!(view.traces().map(|(index, trace)| (index.position(), trace.name)).collect::<Vec<_>>(), [(0, "record")]);
        assert_eq!(view.functions().map(|(index, function)| (index.position(), function.name)).collect::<Vec<_>>(), [(0, "analog")]);
        assert_eq!((view.discrete_pins().count(), view.reactions().count()), (0, 0));
        assert_eq!(view.numbering().row(view.raw().pins.len() as u32 - 1), Some(PinRow::Event(EventPinIndex::at(0))));
    }

    #[test]
    fn an_event_pin_with_an_option_is_refused_by_the_pin_and_an_optional_one_is_read() {
        for option in [pin_flag::STRUCTURAL, pin_flag::QUIET, pin_flag::RECORD, pin_flag::RELAX, pin_flag::HAS_INIT, pin_flag::HAS_CHECK] {
            let mut buffer = ShapeBuffer::new();
            buffer.pin(PinSpec { flags: option | pin_flag::OPTIONAL, ..PinSpec::event("tick", role::PRIVATE) });
            let refused = ShapeView::of(buffer.shape()).expect_err("an event pin has no options");
            assert_eq!(refused.to_string(), format!("pin tick: an event pin has no options, but it sets the pin flags {option:#x}"));
        }
        let mut buffer = ShapeBuffer::new();
        buffer.pin(PinSpec { flags: pin_flag::OPTIONAL, ..PinSpec::event("tick", role::PORT) });
        let view = ShapeView::of(buffer.shape()).expect("an optional event pin is read");
        assert_eq!(view.tables().event_pins, [EventPinSpecification::new("tick", Linkage::port(0).optional())]);
    }

    #[test]
    fn a_where_condition_on_another_pin_is_refused_by_the_pin() {
        let mut buffer = ShapeBuffer::new();
        buffer.pin(PinSpec { flags: pin_flag::HAS_CHECK, check: 1, ..PinSpec::discrete("guarded", role::PRIVATE, &BIT) });
        buffer.pin(PinSpec::discrete("enable", role::PRIVATE, &BIT));
        let refused = ShapeView::of(buffer.shape()).expect_err("another pin's condition has no word");
        assert_eq!(refused.entry, "pin guarded");
        assert_eq!(refused.to_string(), "pin guarded: its where condition is pin 1, not the pin itself");
    }

    #[test]
    fn a_cell_no_aspect_names_is_refused_by_the_function_that_reads_it() {
        let mut buffer = ShapeBuffer::new();
        let p = buffer.pin(PinSpec::continuous("p", role::PORT));
        buffer.term(TermSpec { name: "i", origin: "", op: op::FLOW, plus: p, minus: GROUND, abstol: DEFAULT, max: DEFAULT });
        let term_read = ShapeCell { kind: cell::TERM, index: 0, part: part::VALUE };
        buffer.function(ShapeFunctionSpec { name: "f", reads: vec![term_read], ..ShapeFunctionSpec::default() });
        let refused = ShapeView::of(buffer.shape()).expect_err("a term is not read");
        assert_eq!(refused.entry, "function f");
        assert!(refused.reason.starts_with("read 0 names"), "{}", refused.reason);
    }
}
