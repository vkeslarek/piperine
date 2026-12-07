//! The lowering of step A of the migration (proposal §7.2): what a
//! [`ShapeBuilder`] holds, written as the present raw `Shape`, item by item.
//! The three pin tables become one list of pins (the parameters in the order
//! they were declared, then every other pin in the order of the builder calls,
//! across the tables, the ports among them sorted by position); a linkage becomes a role and a global; the analog tables become
//! inputs and watches; a step bound becomes a `CAP` watch; a stimulus
//! strength becomes the two cells `RE` and `IM`. Written to be deleted when
//! the raw layout flips (step D).

use crate::layout::F64;
use crate::raw::{
    DEFAULT, GROUND, Partial, ShapeCell, ShapeLayout, ShapeStatement, ambient, cell, fn_flag, global, input, op, part, pin_flag,
    reaction_flag, role, statement_flag, watch,
};
use crate::shape::builder::{ShapeBuilder, ShapeRefused};
use crate::shape::index::DiscretePinIndex;
use crate::shape::kept::{KeptCrossing, KeptFunction, KeptLayoutRow, KeptLimit, KeptReaction, KeptSmallSignalSource, KeptTerm};
use crate::shape::specification::{
    Aspect, CommitSiteSpecification, ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification,
    FunctionSpecification, LinkageKind, Linkage, PartialSpecification, Read, ReactionSpecification, SmallSignalSourceKind, TermEnd,
    TermOperator, ToleranceSource, TypedRead, Write,
};
use crate::shape::{InputSpec, PinSpec, ReactionSpec, ShapeBuffer, ShapeFunctionSpec, TermSpec, WatchSpec};

/// One row of one of the three pin tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TablePin {
    /// A row of the continuous pin table.
    Continuous(usize),
    /// A row of the discrete pin table.
    Discrete(usize),
    /// A row of the event pin table.
    Event(usize),
}

/// Where each row of the three pin tables lands in the present list of pins: the numbering a frozen shape keeps,
/// because the present list alone does not say which row of its table a pin was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LoweredPins {
    /// The present index of each continuous pin.
    continuous: Vec<u32>,
    /// The present index of each discrete pin.
    discrete: Vec<u32>,
    /// The present index of each event pin.
    event: Vec<u32>,
}

impl LoweredPins {
    /// The present index at `position` of one pin table's list; past its end, a refusal naming `entry` and `table`.
    fn of(list: &[u32], table: &'static str, entry: &str, position: u32) -> Result<u32, ShapeRefused> {
        list.get(position as usize).copied().ok_or_else(|| ShapeRefused::IndexOutOfRange { entry: entry.to_string(), table, position })
    }

    /// The discrete pin that lowered to the present pin `present`; `None` for a pin of another table or none.
    pub(crate) fn discrete_pin_at(&self, present: u32) -> Option<DiscretePinIndex> {
        self.discrete.iter().position(|lowered| *lowered == present).map(|row| DiscretePinIndex::at(row as u32))
    }
}

/// What the lowering wrote: the present shape and the numbering of its pins.
pub struct PresentShape {
    /// The present raw shape.
    pub(crate) buffer: ShapeBuffer,
    /// Where each row of the three pin tables landed.
    pub(crate) pins: LoweredPins,
}

/// The writes of one function lowered to cells, with the present position of each write's first cell.
struct LoweredWrites {
    /// The cells, in frame order.
    cells: Vec<ShapeCell>,
    /// For each write, the position of its first cell and whether it is two cells (a stimulus strength).
    starts: Vec<(u32, bool)>,
}

/// The lowering of one shape: the present buffer being written and the numbering of pins it uses.
pub struct Lowering<'b> {
    /// The shape as the author built it.
    builder: &'b ShapeBuilder,
    /// The present shape being written.
    buffer: ShapeBuffer,
    /// The present index of every pin.
    pins: LoweredPins,
    /// The `CAP` watches, one per step-bound write: where the next one the writes name is, and how many there are.
    caps: CapWatches,
}

/// The `CAP` watches of a shape: written after the crossings, one per step-bound write in function and write order,
/// and handed out in that order as the writes are lowered.
#[derive(Clone, Copy, Debug, Default)]
struct CapWatches {
    /// The present index of the next `CAP` watch a step-bound write names.
    next: u32,
    /// How many there are.
    count: usize,
}

impl<'b> Lowering<'b> {
    /// The byte where the imaginary part of a stimulus strength starts.
    const IMAGINARY_OFFSET: u32 = 8;

    /// Writes what `builder` holds as a present raw shape, every table in the order of proposal §7.2.
    pub fn of(builder: &'b ShapeBuilder) -> Result<PresentShape, ShapeRefused> {
        let mut lowering = Lowering { builder, buffer: ShapeBuffer::new(), pins: LoweredPins::default(), caps: CapWatches::default() };
        lowering.lower_pins()?;
        lowering.lower_terms()?;
        lowering.lower_inputs();
        lowering.lower_watches()?;
        for function in builder.functions.iter().map(KeptFunction::view) {
            lowering.lower_function(&function)?;
        }
        for reaction in builder.reactions.iter().map(KeptReaction::view) {
            lowering.lower_reaction(&reaction)?;
        }
        Ok(PresentShape { buffer: lowering.buffer, pins: lowering.pins })
    }

    // ─── Pins ───────────────────────────────────────────────────────────────

    /// The rows of the three pin tables in present order: the parameters in the order they were declared, then every
    /// other pin in the order of the builder calls, across the three tables, the ports among them filling the places
    /// of the ports sorted by position. A producer that calls its ports in position order keeps its present order. A
    /// parameter is linked and written by its name (ABI §5.2), so two of one name are refused.
    fn pin_order(&self) -> Result<Vec<TablePin>, ShapeRefused> {
        let every = self.every_pin();
        let parameters: Vec<&(TablePin, Linkage, &str)> = every.iter().filter(|row| row.1.kind() == LinkageKind::Parameter).collect();
        let repeated = parameters.iter().enumerate().find(|(at, row)| parameters[..*at].iter().any(|earlier| earlier.2 == row.2));
        if let Some((_, row)) = repeated {
            return Err(ShapeRefused::ParameterNamedTwice { name: row.2.to_string() });
        }
        let mut ports: Vec<&(TablePin, Linkage, &str)> = every.iter().filter(|row| row.1.kind() == LinkageKind::Port).collect();
        let positions: Vec<u32> = ports.iter().map(|row| row.1.port_position()).collect();
        ports.sort_by_key(|row| row.1.port_position());
        if ports.iter().enumerate().any(|(rank, row)| row.1.port_position() as usize != rank) {
            return Err(ShapeRefused::PortPositions { positions });
        }
        let mut sorted_ports = ports.into_iter();
        let rest = every.iter().filter(|row| row.1.kind() != LinkageKind::Parameter).map(|row| match row.1.kind() {
            LinkageKind::Port => sorted_ports.next().map_or(row.0, |port| port.0),
            _ => row.0,
        });
        Ok(parameters.into_iter().map(|row| row.0).chain(rest.collect::<Vec<_>>()).collect())
    }

    /// Every row of the three pin tables with its linkage and name, in the order of the builder calls that added
    /// them, across the three tables.
    fn every_pin(&self) -> Vec<(TablePin, Linkage, &'b str)> {
        let builder = self.builder;
        builder
            .pin_calls
            .iter()
            .map(|pin| match *pin {
                TablePin::Continuous(row) => (*pin, builder.continuous_pins[row].view().linkage, builder.continuous_pins[row].view().name),
                TablePin::Discrete(row) => (*pin, builder.discrete_pins[row].view().linkage, builder.discrete_pins[row].view().name),
                TablePin::Event(row) => (*pin, builder.event_pins[row].view().linkage, builder.event_pins[row].view().name),
            })
            .collect()
    }

    /// Adds every pin in present order, after numbering them all, so a where condition can name itself.
    fn lower_pins(&mut self) -> Result<(), ShapeRefused> {
        let order = self.pin_order()?;
        self.pins.continuous = vec![0; self.builder.continuous_pins.len()];
        self.pins.discrete = vec![0; self.builder.discrete_pins.len()];
        self.pins.event = vec![0; self.builder.event_pins.len()];
        for (present, pin) in order.iter().enumerate() {
            let present = present as u32;
            match *pin {
                TablePin::Continuous(row) => self.pins.continuous[row] = present,
                TablePin::Discrete(row) => self.pins.discrete[row] = present,
                TablePin::Event(row) => self.pins.event[row] = present,
            }
        }
        let builder = self.builder;
        for pin in order {
            match pin {
                TablePin::Continuous(row) => self.lower_continuous_pin(&builder.continuous_pins[row].view()),
                TablePin::Discrete(row) => self.lower_discrete_pin(&builder.discrete_pins[row].view(), self.pins.discrete[row]),
                TablePin::Event(row) => self.lower_event_pin(&builder.event_pins[row].view()),
            }
        }
        Ok(())
    }

    /// The role, the global and the pin flag `OPTIONAL` of a linkage.
    fn linkage(linkage: Linkage) -> (u32, u32, u32) {
        let (role, global) = match linkage.kind() {
            LinkageKind::Private => (role::PRIVATE, 0),
            LinkageKind::Port => (role::PORT, 0),
            LinkageKind::Parameter => (role::PARAM, 0),
            LinkageKind::Temperature => (role::GLOBAL, global::TEMPERATURE),
            LinkageKind::TemperatureGiven => (role::GLOBAL, global::TEMPERATURE_GIVEN),
            LinkageKind::Resolution => (role::GLOBAL, global::RESOLUTION),
            LinkageKind::AnalysisDc => (role::GLOBAL, global::DC),
            LinkageKind::AnalysisTransient => (role::GLOBAL, global::TRAN),
            LinkageKind::AnalysisAc => (role::GLOBAL, global::AC),
            LinkageKind::AnalysisNoise => (role::GLOBAL, global::NOISE),
            LinkageKind::Start => (role::GLOBAL, global::START),
            LinkageKind::Settle => (role::GLOBAL, global::SETTLE),
            LinkageKind::SessionParameter => (role::GLOBAL, global::NAMED),
        };
        (role, global, if linkage.is_optional() { pin_flag::OPTIONAL } else { 0 })
    }

    /// A continuous pin: its hold potential as `HAS_INIT`, its tolerances as `abstol`, 0.0 when absent.
    fn lower_continuous_pin(&mut self, pin: &ContinuousPinSpecification<'_>) {
        let (role, global, optional) = Self::linkage(pin.linkage);
        let hold = pin.hold_potential.map(f64::to_le_bytes);
        let flags = optional | if hold.is_some() { pin_flag::HAS_INIT } else { 0 };
        let abstol = [pin.potential_tolerance.unwrap_or(0.0), pin.flow_tolerance.unwrap_or(0.0)];
        let initial_value = hold.as_ref().map_or(&[][..], |bytes| &bytes[..]);
        self.buffer.pin(PinSpec { origin: pin.origin, global, flags, unit: pin.unit, initial_value, abstol, ..PinSpec::continuous(pin.name, role) });
    }

    /// The present pin flag of each discrete pin flag but `WHERE_CONDITION`.
    const DISCRETE_FLAGS: [(DiscretePinFlag, u32); 4] = [
        (DiscretePinFlag::Structural, pin_flag::STRUCTURAL),
        (DiscretePinFlag::Untracked, pin_flag::QUIET),
        (DiscretePinFlag::RelaxedLoopAllowed, pin_flag::RELAX),
        (DiscretePinFlag::RecordStream, pin_flag::RECORD),
    ];

    /// A discrete pin: its flags, a where condition as `HAS_CHECK` on itself, its initial value as `HAS_INIT`, its
    /// element count as `count`, 0 when absent.
    fn lower_discrete_pin(&mut self, pin: &DiscretePinSpecification<'_>, itself: u32) {
        let (role, global, optional) = Self::linkage(pin.linkage);
        let mut flags = optional;
        for (flag, present) in Self::DISCRETE_FLAGS {
            if pin.has_flag(flag) {
                flags |= present;
            }
        }
        let where_condition = pin.has_flag(DiscretePinFlag::WhereCondition);
        if where_condition {
            flags |= pin_flag::HAS_CHECK;
        }
        if pin.initial_value.is_some() {
            flags |= pin_flag::HAS_INIT;
        }
        let check = if where_condition { itself } else { 0 };
        let initial_value = pin.initial_value.unwrap_or(&[]);
        let count = pin.element_count.unwrap_or(0);
        self.buffer.pin(PinSpec { origin: pin.origin, global, flags, unit: pin.unit, initial_value, check, count, ..PinSpec::discrete(pin.name, role, pin.layout) });
    }

    /// An event pin: no bytes and no unit.
    fn lower_event_pin(&mut self, pin: &EventPinSpecification<'_>) {
        let (role, global, flags) = Self::linkage(pin.linkage);
        self.buffer.pin(PinSpec { origin: pin.origin, global, flags, ..PinSpec::event(pin.name, role) });
    }

    // ─── The analog tables ──────────────────────────────────────────────────

    /// The present `plus` or `minus` of a term's end.
    fn term_end(&self, end: TermEnd, entry: &str) -> Result<u32, ShapeRefused> {
        match end {
            TermEnd::Pin(pin) => LoweredPins::of(&self.pins.continuous, "continuous_pins", entry, pin.position()),
            TermEnd::Ground => Ok(GROUND),
        }
    }

    /// The present index of a tolerance or bound: a discrete pin's, or `DEFAULT`.
    fn tolerance(&self, source: ToleranceSource, entry: &str) -> Result<u32, ShapeRefused> {
        match source {
            ToleranceSource::Pin(pin) => LoweredPins::of(&self.pins.discrete, "discrete_pins", entry, pin.position()),
            ToleranceSource::SessionDefault => Ok(DEFAULT),
        }
    }

    /// Every term, its operator, ends and tolerances in present form.
    fn lower_terms(&mut self) -> Result<(), ShapeRefused> {
        let builder = self.builder;
        for term in builder.terms.iter().map(KeptTerm::view) {
            let entry = format!("term {}", term.name);
            let op = match term.operator {
                TermOperator::Direct => op::FLOW,
                TermOperator::TimeDerivative => op::DDT,
                TermOperator::Delay => op::DELAY,
            };
            let (plus, minus) = (self.term_end(term.positive, &entry)?, self.term_end(term.negative, &entry)?);
            let (abstol, max) = (self.tolerance(term.state_tolerance, &entry)?, self.tolerance(term.maximum_delay, &entry)?);
            self.buffer.term(TermSpec { name: term.name, origin: term.origin, op, plus, minus, abstol, max });
        }
        Ok(())
    }

    /// The limits, then the small-signal sources, as one list of inputs.
    fn lower_inputs(&mut self) {
        let builder = self.builder;
        for limit in builder.limits.iter().map(KeptLimit::view) {
            self.buffer.input(InputSpec { name: limit.name, origin: limit.origin, kind: input::LIMIT });
        }
        for source in builder.small_signal_sources.iter().map(KeptSmallSignalSource::view) {
            let kind = match source.kind {
                SmallSignalSourceKind::Noise => input::NOISE,
                SmallSignalSourceKind::Stimulus => input::STIM,
            };
            self.buffer.input(InputSpec { name: source.name, origin: source.origin, kind });
        }
    }

    /// A watch with no event and the session's tolerances.
    fn watch_of<'w>(name: &'w str, origin: &'w str, kind: u32, layout: &'w ShapeLayout<'w>) -> WatchSpec<'w> {
        WatchSpec { name, origin, kind, layout, event: DEFAULT, ttol: DEFAULT, etol: DEFAULT }
    }

    /// The crossings, then one `CAP` watch per step-bound write, then the operating-point variables, then the traces,
    /// as one list of watches: the `CAP` watches sit where the plan put them before the authoring surface.
    fn lower_watches(&mut self) -> Result<(), ShapeRefused> {
        let builder = self.builder;
        for crossing in builder.crossings.iter().map(KeptCrossing::view) {
            let entry = format!("crossing {}", crossing.name);
            let event = LoweredPins::of(&self.pins.event, "event_pins", &entry, crossing.event_pin.position())?;
            let (ttol, etol) = (self.tolerance(crossing.time_tolerance, &entry)?, self.tolerance(crossing.value_tolerance, &entry)?);
            self.buffer.watch(WatchSpec { event, ttol, etol, ..Self::watch_of(crossing.name, crossing.origin, watch::CROSS, &F64) });
        }
        self.caps = CapWatches { next: builder.crossings.len() as u32, count: 0 };
        for function in builder.functions.iter().map(KeptFunction::view) {
            for (position, _) in function.writes.iter().enumerate().filter(|(_, typed)| typed.write.aspect() == Aspect::StepBound) {
                let name = format!("step_bound:{}:{position}", function.name);
                self.buffer.watch(Self::watch_of(&name, function.origin, watch::CAP, &F64));
                self.caps.count += 1;
            }
        }
        // Only a `CROSS` watch reads `event`. A `VAR` writes 0 there, as the worked example of the previous contract
        // (abi.md §11.2, the present diode) does; `TRACE` and `CAP` write `DEFAULT`, as the plan does.
        for variable in builder.operating_point_variables.iter().map(KeptLayoutRow::variable_view) {
            self.buffer.watch(WatchSpec { event: 0, ..Self::watch_of(variable.name, variable.origin, watch::VAR, variable.layout) });
        }
        for trace in builder.traces.iter().map(KeptLayoutRow::trace_view) {
            self.buffer.watch(Self::watch_of(trace.name, trace.origin, watch::TRACE, trace.layout));
        }
        Ok(())
    }

    // ─── Code ───────────────────────────────────────────────────────────────

    /// The present index of a row of a table that is not a pin table, checked against the table's length.
    fn row(entry: &str, table: &'static str, length: usize, position: u32, offset: usize) -> Result<u32, ShapeRefused> {
        if (position as usize) < length {
            Ok((offset + position as usize) as u32)
        } else {
            Err(ShapeRefused::IndexOutOfRange { entry: entry.to_string(), table, position })
        }
    }

    /// The present input index of a limit.
    fn limit(&self, entry: &str, position: u32) -> Result<u32, ShapeRefused> {
        Self::row(entry, "limits", self.builder.limits.len(), position, 0)
    }

    /// The present input index of a small-signal source, which follows every limit.
    fn source(&self, entry: &str, position: u32) -> Result<u32, ShapeRefused> {
        Self::row(entry, "small_signal_sources", self.builder.small_signal_sources.len(), position, self.builder.limits.len())
    }

    /// The `AMBIENT` index of an aspect of the call environment.
    fn ambient(aspect: Aspect) -> Option<u32> {
        match aspect {
            Aspect::Time => Some(ambient::TIME),
            Aspect::Frequency => Some(ambient::FREQ),
            Aspect::Equilibrium => Some(ambient::STATIC),
            Aspect::MinimumConductance => Some(ambient::GMIN),
            Aspect::SourceScale => Some(ambient::SOURCE_SCALE),
            Aspect::Tick => Some(ambient::TICK),
            Aspect::Horizon => Some(ambient::HORIZON),
            _ => None,
        }
    }

    /// The present cell a read names.
    fn read_cell(&self, read: &Read, entry: &str) -> Result<ShapeCell, ShapeRefused> {
        let index = read.index();
        let at = |kind: u32, index: u32, part: u32| ShapeCell { kind, index, part };
        let continuous = || LoweredPins::of(&self.pins.continuous, "continuous_pins", entry, index);
        let discrete = || LoweredPins::of(&self.pins.discrete, "discrete_pins", entry, index);
        match read.aspect() {
            Aspect::ContinuousPinValue => Ok(at(cell::PIN, continuous()?, part::VALUE)),
            Aspect::DiscretePinValue => Ok(at(cell::PIN, discrete()?, part::VALUE)),
            Aspect::DiscretePinPrevious => Ok(at(cell::PIN, discrete()?, part::PREVIOUS)),
            Aspect::DiscretePinChanged => Ok(at(cell::PIN, discrete()?, part::CHANGED)),
            Aspect::EventPinFired => Ok(at(cell::PIN, LoweredPins::of(&self.pins.event, "event_pins", entry, index)?, part::CHANGED)),
            Aspect::LimitValue => Ok(at(cell::INPUT, self.limit(entry, index)?, part::VALUE)),
            Aspect::LimitPrevious => Ok(at(cell::INPUT, self.limit(entry, index)?, part::LAST)),
            Aspect::LimitAge => Ok(at(cell::INPUT, self.limit(entry, index)?, part::AGE)),
            Aspect::SmallSignalSourceValue => Ok(at(cell::INPUT, self.source(entry, index)?, part::VALUE)),
            aspect => Self::ambient(aspect)
                .map(|constant| at(cell::AMBIENT, constant, part::VALUE))
                .ok_or(ShapeRefused::AspectNotAllowed { entry: entry.to_string(), aspect, access: "read" }),
        }
    }

    /// The reads of a function or reaction as cells, and their `elements`: empty when every read is of element 0.
    fn lower_reads(&self, reads: &[TypedRead], entry: &str) -> Result<(Vec<ShapeCell>, Vec<u64>), ShapeRefused> {
        let cells = reads.iter().map(|typed| self.read_cell(&typed.read, entry)).collect::<Result<Vec<_>, _>>()?;
        let elements = reads.iter().map(|typed| typed.read.element_number());
        let elements = if reads.iter().all(|typed| typed.read.element_number() == 0) { Vec::new() } else { elements.collect() };
        Ok((cells, elements))
    }

    /// The present cells one write names: one, or the two of a stimulus strength. A step bound names the next of the
    /// `CAP` watches `lower_watches` wrote, one per step-bound write, named for the function and the write.
    fn write_cells(&mut self, write: &Write, entry: &str) -> Result<Vec<ShapeCell>, ShapeRefused> {
        let index = write.index();
        let at = |kind: u32, index: u32, part: u32| vec![ShapeCell { kind, index, part }];
        let watches = (self.builder.crossings.len(), self.builder.operating_point_variables.len(), self.builder.traces.len());
        let before_variables = watches.0 + self.caps.count;
        match write.aspect() {
            Aspect::DiscretePinValue => Ok(at(cell::PIN, LoweredPins::of(&self.pins.discrete, "discrete_pins", entry, index)?, part::VALUE)),
            Aspect::EventPinFired => Ok(at(cell::PIN, LoweredPins::of(&self.pins.event, "event_pins", entry, index)?, part::CHANGED)),
            Aspect::TermValue => Ok(at(cell::TERM, Self::row(entry, "terms", self.builder.terms.len(), index, 0)?, part::VALUE)),
            Aspect::TermDelay => Ok(at(cell::TERM, Self::row(entry, "terms", self.builder.terms.len(), index, 0)?, part::TIME)),
            Aspect::LimitValue => Ok(at(cell::INPUT, self.limit(entry, index)?, part::LIMITED)),
            Aspect::LimitProposed => Ok(at(cell::INPUT, self.limit(entry, index)?, part::PROPOSED)),
            Aspect::SmallSignalSourceStrength => self.strength_cells(entry, index),
            Aspect::CrossingValue => Ok(at(cell::WATCH, Self::row(entry, "crossings", watches.0, index, 0)?, part::VALUE)),
            Aspect::OperatingPointVariableValue => {
                Ok(at(cell::WATCH, Self::row(entry, "operating_point_variables", watches.1, index, before_variables)?, part::VALUE))
            }
            Aspect::TraceRecord => Ok(at(cell::WATCH, Self::row(entry, "traces", watches.2, index, before_variables + watches.1)?, part::VALUE)),
            Aspect::StepBound => {
                let watch = self.caps.next;
                self.caps.next += 1;
                Ok(at(cell::WATCH, watch, part::VALUE))
            }
            aspect => Err(ShapeRefused::AspectNotAllowed { entry: entry.to_string(), aspect, access: "write" }),
        }
    }

    /// The cells of a strength: `PSD` for noise, `RE` and `IM` for a stimulus.
    fn strength_cells(&self, entry: &str, index: u32) -> Result<Vec<ShapeCell>, ShapeRefused> {
        let input = self.source(entry, index)?;
        let at = |part: u32| ShapeCell { kind: cell::INPUT, index: input, part };
        match self.builder.small_signal_sources[index as usize].view().kind {
            SmallSignalSourceKind::Noise => Ok(vec![at(part::PSD)]),
            SmallSignalSourceKind::Stimulus => Ok(vec![at(part::RE), at(part::IM)]),
        }
    }

    /// The writes of a function as cells, and where each write starts among them.
    fn lower_writes(&mut self, function: &FunctionSpecification<'_>, entry: &str) -> Result<LoweredWrites, ShapeRefused> {
        let mut lowered = LoweredWrites { cells: Vec::new(), starts: Vec::new() };
        for typed in &function.writes {
            let cells = self.write_cells(&typed.write, entry)?;
            lowered.starts.push((lowered.cells.len() as u32, cells.len() == 2));
            lowered.cells.extend(cells);
        }
        Ok(lowered)
    }

    /// A partial with its write moved to the present cell: past every earlier stimulus strength, and into the `IM`
    /// cell for a byte of the imaginary part.
    fn partial(partial: &PartialSpecification, writes: &LoweredWrites, entry: &str) -> Result<Partial, ShapeRefused> {
        let position = partial.write.position();
        let Some(&(start, split)) = writes.starts.get(position as usize) else {
            return Err(ShapeRefused::IndexOutOfRange { entry: entry.to_string(), table: "writes", position });
        };
        let imaginary = split && partial.write_offset >= Self::IMAGINARY_OFFSET;
        let (write, to) = if imaginary { (start + 1, partial.write_offset - Self::IMAGINARY_OFFSET) } else { (start, partial.write_offset) };
        Ok(Partial { write, to, read: partial.read.position(), at: partial.read_offset })
    }

    /// One function, its write indices and partials moved past every stimulus strength it writes.
    fn lower_function(&mut self, function: &FunctionSpecification<'_>) -> Result<(), ShapeRefused> {
        let entry = format!("function {}", function.name);
        let (reads, elements) = self.lower_reads(&function.reads, &entry)?;
        let writes = self.lower_writes(function, &entry)?;
        let partials = function.partials.iter().map(|partial| Self::partial(partial, &writes, &entry)).collect::<Result<Vec<_>, _>>()?;
        let flags = if function.owns_limit_correction { fn_flag::OWNS_CORRECTION } else { 0 };
        let name = function.name;
        self.buffer.function(ShapeFunctionSpec { name, origin: function.origin, flags, reads, writes: writes.cells, partials, elements });
        Ok(())
    }

    /// The statement of a commit site: its target pin, its byte range, `REPLACE`, and `LATER` for a minimum delay
    /// above zero.
    fn statement(&self, site: &CommitSiteSpecification, entry: &str) -> Result<ShapeStatement, ShapeRefused> {
        let index = site.target.index();
        let pin = match site.target.aspect() {
            Aspect::DiscretePinValue => LoweredPins::of(&self.pins.discrete, "discrete_pins", entry, index)?,
            Aspect::EventPinFired => LoweredPins::of(&self.pins.event, "event_pins", entry, index)?,
            aspect => return Err(ShapeRefused::AspectNotAllowed { entry: entry.to_string(), aspect, access: "commit target" }),
        };
        let later = if site.minimum_delay > 0.0 { statement_flag::LATER } else { 0 };
        let replace = if site.replaces_pending { statement_flag::REPLACE } else { 0 };
        let min_after = if later != 0 { site.minimum_delay } else { 0.0 };
        Ok(ShapeStatement { pin, offset: site.offset, len: site.length, flags: later | replace, min_after })
    }

    /// One reaction: its triggering events, reads and commit sites in present form.
    fn lower_reaction(&mut self, reaction: &ReactionSpecification<'_>) -> Result<(), ShapeRefused> {
        let entry = format!("reaction {}", reaction.name);
        let on = reaction
            .triggering_events
            .iter()
            .map(|event| LoweredPins::of(&self.pins.event, "event_pins", &entry, event.position()))
            .collect::<Result<Vec<_>, _>>()?;
        let (reads, elements) = self.lower_reads(&reaction.reads, &entry)?;
        let writes = reaction.commit_sites.iter().map(|site| self.statement(site, &entry)).collect::<Result<Vec<_>, _>>()?;
        let flags = if reaction.irreversible { reaction_flag::IRREVERSIBLE } else { 0 };
        self.buffer.reaction(ReactionSpec { name: reaction.name, origin: reaction.origin, flags, on, reads, writes, elements });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{BIT, BYTE, HIGH};
    use crate::raw::{Pin, RawShape};
    use crate::shape::index::{ContinuousPinIndex, EventPinIndex};
    use crate::shape::specification::{
        CrossingSpecification, LimitSpecification, OperatingPointVariableSpecification, SmallSignalSourceSpecification, TermSpecification,
        TraceSpecification,
    };

    /// Lowers a builder and reads the present shape it gives.
    struct Lowered {
        buffer: ShapeBuffer,
    }

    impl Lowered {
        fn of(builder: &ShapeBuilder) -> Lowered {
            Lowered { buffer: Lowering::of(builder).expect("the shape lowers").buffer }
        }

        fn shape(&self) -> &RawShape<'_> {
            self.buffer.shape()
        }

        fn pin(&self, index: u32) -> &Pin<'_> {
            self.shape().pins.get(index as usize).expect("the pin exists")
        }

        fn pin_names(&self) -> Vec<&str> {
            self.shape().pins.iter().map(|pin| pin.name.as_str()).collect()
        }

        fn function_writes(&self, function: usize) -> Vec<ShapeCell> {
            self.shape().functions.get(function).expect("the function exists").writes.iter().copied().collect()
        }

        fn cell(kind: u32, index: u32, part: u32) -> ShapeCell {
            ShapeCell { kind, index, part }
        }
    }

    #[test]
    fn the_three_pin_tables_lower_to_parameters_in_declared_order_then_the_rest_in_call_order_with_the_ports_by_position() {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("inner", Linkage::private()));
        builder.continuous_pin(ContinuousPinSpecification::new("second", Linkage::port(1)));
        builder.discrete_pin(DiscretePinSpecification::new("zeta", &F64, Linkage::parameter()));
        builder.discrete_pin(DiscretePinSpecification::new("first", &BIT, Linkage::port(0)));
        builder.discrete_pin(DiscretePinSpecification::new("alpha", &F64, Linkage::parameter()));
        builder.discrete_pin(DiscretePinSpecification::new("state", &BYTE, Linkage::private()));
        builder.event_pin(EventPinSpecification::new("third", Linkage::port(2)));
        builder.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        assert_eq!(Lowered::of(&builder).pin_names(), ["zeta", "alpha", "inner", "first", "second", "state", "third", "tick"]);
    }

    #[test]
    fn the_pins_that_are_not_parameters_keep_the_order_of_the_builder_calls_across_the_tables() {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("carrier", &BYTE, Linkage::private()));
        builder.event_pin(EventPinSpecification::new("changed", Linkage::private()));
        builder.continuous_pin(ContinuousPinSpecification::new("flow", Linkage::private()));
        builder.discrete_pin(DiscretePinSpecification::new("record", &F64, Linkage::private()));
        builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        assert_eq!(Lowered::of(&builder).pin_names(), ["carrier", "changed", "flow", "record", "start", "p"]);
    }

    #[test]
    fn a_linkage_lowers_to_a_role_and_a_global_and_optional_to_a_pin_flag() {
        let cases = [
            (Linkage::private(), role::PRIVATE, 0),
            (Linkage::parameter(), role::PARAM, 0),
            (Linkage::port(0), role::PORT, 0),
            (Linkage::temperature(), role::GLOBAL, global::TEMPERATURE),
            (Linkage::temperature_given(), role::GLOBAL, global::TEMPERATURE_GIVEN),
            (Linkage::resolution(), role::GLOBAL, global::RESOLUTION),
            (Linkage::analysis_dc(), role::GLOBAL, global::DC),
            (Linkage::analysis_transient(), role::GLOBAL, global::TRAN),
            (Linkage::analysis_ac(), role::GLOBAL, global::AC),
            (Linkage::analysis_noise(), role::GLOBAL, global::NOISE),
            (Linkage::start(), role::GLOBAL, global::START),
            (Linkage::settle(), role::GLOBAL, global::SETTLE),
            (Linkage::session_parameter(), role::GLOBAL, global::NAMED),
        ];
        for (linkage, role, global) in cases {
            for (linkage, flags) in [(linkage, 0), (linkage.optional(), pin_flag::OPTIONAL)] {
                let mut builder = ShapeBuilder::new();
                builder.discrete_pin(DiscretePinSpecification::new("p", &F64, linkage));
                let lowered = Lowered::of(&builder);
                let pin = lowered.pin(0);
                assert_eq!((pin.role, pin.global, pin.flags), (role, global, flags), "{linkage:?}");
            }
        }
    }

    #[test]
    fn the_discrete_pin_flags_lower_to_structural_quiet_relax_and_record() {
        let cases = [
            (DiscretePinFlag::Structural, pin_flag::STRUCTURAL),
            (DiscretePinFlag::Untracked, pin_flag::QUIET),
            (DiscretePinFlag::RelaxedLoopAllowed, pin_flag::RELAX),
            (DiscretePinFlag::RecordStream, pin_flag::RECORD),
        ];
        for (flag, present) in cases {
            let mut builder = ShapeBuilder::new();
            builder.discrete_pin(DiscretePinSpecification::new("d", &BYTE, Linkage::private()).flag(flag));
            assert_eq!(Lowered::of(&builder).pin(0).flags, present, "{flag:?}");
        }
    }

    #[test]
    fn a_where_condition_lowers_to_has_check_naming_the_pin_itself() {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("other", &BYTE, Linkage::private()));
        builder.discrete_pin(DiscretePinSpecification::new("condition", &BIT, Linkage::private()).flag(DiscretePinFlag::WhereCondition));
        let lowered = Lowered::of(&builder);
        assert_eq!((lowered.pin(1).flags, lowered.pin(1).check), (pin_flag::HAS_CHECK, 1));
        assert_eq!((lowered.pin(0).flags, lowered.pin(0).check), (0, 0));
    }

    #[test]
    fn present_values_lower_to_an_initial_value_flag_a_count_and_tolerances_and_absent_ones_to_zero() {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("held", Linkage::private()).hold_potential(1.5).potential_tolerance(1e-6).flow_tolerance(1e-12));
        builder.continuous_pin(ContinuousPinSpecification::new("bare", Linkage::private()));
        builder.discrete_pin(DiscretePinSpecification::new("array", &BYTE, Linkage::private()).initial_value(&HIGH).element_count(4));
        builder.discrete_pin(DiscretePinSpecification::new("plain", &BYTE, Linkage::private()));
        let lowered = Lowered::of(&builder);
        let (held, bare, array, plain) = (lowered.pin(0), lowered.pin(1), lowered.pin(2), lowered.pin(3));
        assert_eq!((held.flags, held.initial_value.as_slice(), held.abstol), (pin_flag::HAS_INIT, &1.5f64.to_le_bytes()[..], [1e-6, 1e-12]));
        assert_eq!((bare.flags, bare.initial_value.len(), bare.abstol), (0, 0, [0.0, 0.0]));
        assert_eq!((array.flags, array.initial_value.as_slice(), array.count), (pin_flag::HAS_INIT, &HIGH[..], 4));
        assert_eq!((plain.flags, plain.initial_value.len(), plain.count), (0, 0, 0));
    }

    #[test]
    fn a_session_default_lowers_to_default_and_a_tolerance_pin_to_its_present_index() {
        let mut builder = ShapeBuilder::new();
        let node = builder.continuous_pin(ContinuousPinSpecification::new("node", Linkage::port(0)));
        let tolerance = builder.discrete_pin(DiscretePinSpecification::new("tolerance", &F64, Linkage::private()));
        let derivative = TermSpecification::new("charge", TermOperator::TimeDerivative, TermEnd::Pin(node), TermEnd::Ground)
            .state_tolerance(ToleranceSource::Pin(tolerance));
        builder.term(derivative);
        builder.term(TermSpecification::new("current", TermOperator::Direct, TermEnd::Ground, TermEnd::Pin(node)));
        let lowered = Lowered::of(&builder);
        let (charge, current) = (lowered.shape().terms.get(0).expect("a term"), lowered.shape().terms.get(1).expect("a term"));
        assert_eq!((charge.op, charge.plus, charge.minus, charge.abstol, charge.max), (op::DDT, 0, GROUND, 1, DEFAULT));
        assert_eq!((current.op, current.plus, current.minus, current.abstol, current.max), (op::FLOW, GROUND, 0, DEFAULT, DEFAULT));
    }

    #[test]
    fn a_minimum_delay_above_zero_lowers_to_later_with_min_after() {
        let mut builder = ShapeBuilder::new();
        let output = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(0)));
        let clock = builder.event_pin(EventPinSpecification::new("clock", Linkage::port(1)));
        let mut reaction = ReactionSpecification::new("edge");
        reaction.triggered_by(clock);
        reaction.commit_site(CommitSiteSpecification::discrete_pin(output, 0, 1).minimum_delay(1e-9));
        reaction.commit_site(CommitSiteSpecification::discrete_pin(output, 0, 1));
        reaction.irreversible();
        builder.reaction(reaction);
        let lowered = Lowered::of(&builder);
        let edge = lowered.shape().reactions.get(0).expect("a reaction");
        let statements: Vec<(u32, f64)> = edge.writes.iter().map(|statement| (statement.flags, statement.min_after)).collect();
        assert_eq!(statements, [(statement_flag::LATER, 1e-9), (0, 0.0)]);
        assert_eq!((edge.flags, edge.on.iter().copied().collect::<Vec<_>>()), (reaction_flag::IRREVERSIBLE, vec![1]));
    }

    #[test]
    fn limits_then_small_signal_sources_lower_to_one_list_of_inputs_of_their_kind() {
        let mut builder = ShapeBuilder::new();
        builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
        builder.limit(LimitSpecification::new("junction"));
        builder.small_signal_source(SmallSignalSourceSpecification::new("stimulus", SmallSignalSourceKind::Stimulus));
        let lowered = Lowered::of(&builder);
        let inputs: Vec<(&str, u32)> = lowered.shape().inputs.iter().map(|input| (input.name.as_str(), input.kind)).collect();
        assert_eq!(inputs, [("junction", input::LIMIT), ("shot", input::NOISE), ("stimulus", input::STIM)]);
    }

    #[test]
    fn crossings_variables_and_traces_lower_to_one_list_of_watches_in_that_order() {
        let mut builder = ShapeBuilder::new();
        let tolerance = builder.discrete_pin(DiscretePinSpecification::new("time", &F64, Linkage::private()));
        let fired = builder.event_pin(EventPinSpecification::new("fired", Linkage::private()));
        builder.trace(TraceSpecification::new("record", &BYTE));
        builder.operating_point_variable(OperatingPointVariableSpecification::new("gm", &F64));
        builder.crossing(CrossingSpecification::new("above", fired).time_tolerance(ToleranceSource::Pin(tolerance)));
        let lowered = Lowered::of(&builder);
        let watches: Vec<(&str, u32, u32, u32, u32, u32)> = lowered
            .shape()
            .watches
            .iter()
            .map(|watch| (watch.name.as_str(), watch.kind, watch.layout.size, watch.event, watch.ttol, watch.etol))
            .collect();
        assert_eq!(watches, [
            ("above", watch::CROSS, 8, 1, 0, DEFAULT),
            ("gm", watch::VAR, 8, 0, DEFAULT, DEFAULT),
            ("record", watch::TRACE, 1, DEFAULT, DEFAULT, DEFAULT),
        ]);
    }

    #[test]
    fn each_step_bound_write_lowers_to_a_cap_watch_after_the_crossings_and_before_the_traces_and_a_write_to_it() {
        let mut builder = ShapeBuilder::new();
        builder.trace(TraceSpecification::new("record", &F64));
        let mut function = FunctionSpecification::new("bounds").origin("a.msl:1:1");
        function.write::<f64>(Write::step_bound());
        function.write::<f64>(Write::trace_record(crate::shape::index::TraceIndex::at(0)));
        function.write::<f64>(Write::step_bound());
        builder.function(function);
        let lowered = Lowered::of(&builder);
        let watches: Vec<(&str, u32, &str)> = lowered.shape().watches.iter().map(|watch| (watch.name.as_str(), watch.kind, watch.origin.as_str())).collect();
        assert_eq!(watches, [("step_bound:bounds:0", watch::CAP, "a.msl:1:1"), ("step_bound:bounds:2", watch::CAP, "a.msl:1:1"), ("record", watch::TRACE, "")]);
        assert_eq!(lowered.function_writes(0), [
            Lowered::cell(cell::WATCH, 0, part::VALUE),
            Lowered::cell(cell::WATCH, 2, part::VALUE),
            Lowered::cell(cell::WATCH, 1, part::VALUE),
        ]);
    }

    #[test]
    fn a_stimulus_strength_lowers_to_a_real_and_an_imaginary_cell_and_a_noise_strength_to_one_density_cell() {
        let mut builder = ShapeBuilder::new();
        builder.limit(LimitSpecification::new("junction"));
        let noise = builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
        let stimulus = builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus));
        let mut function = FunctionSpecification::new("sources");
        function.write::<[f64; 2]>(Write::small_signal_source_strength(stimulus));
        function.write::<f64>(Write::small_signal_source_strength(noise));
        builder.function(function);
        assert_eq!(Lowered::of(&builder).function_writes(0), [
            Lowered::cell(cell::INPUT, 2, part::RE),
            Lowered::cell(cell::INPUT, 2, part::IM),
            Lowered::cell(cell::INPUT, 1, part::PSD),
        ]);
    }

    #[test]
    fn a_write_after_a_stimulus_strength_and_a_partial_that_names_it_move_by_one() {
        let mut builder = ShapeBuilder::new();
        let node = builder.continuous_pin(ContinuousPinSpecification::new("node", Linkage::port(0)));
        let stimulus = builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus));
        let term = builder.term(TermSpecification::new("current", TermOperator::Direct, TermEnd::Pin(node), TermEnd::Ground));
        let mut function = FunctionSpecification::new("source");
        let potential = function.read::<f64>(Read::continuous_pin_value(node));
        let source = function.read::<f64>(Read::small_signal_source_value(stimulus));
        let strength = function.write::<[f64; 2]>(Write::small_signal_source_strength(stimulus));
        let current = function.write::<f64>(Write::term_value(term));
        function.partial(current, potential);
        function.partial(current, source);
        function.partial_at(strength, 8, potential, 0);
        builder.function(function);
        let lowered = Lowered::of(&builder);
        assert_eq!(lowered.function_writes(0), [
            Lowered::cell(cell::INPUT, 0, part::RE),
            Lowered::cell(cell::INPUT, 0, part::IM),
            Lowered::cell(cell::TERM, 0, part::VALUE),
        ]);
        let partials: Vec<Partial> = lowered.shape().functions.get(0).expect("a function").partials.iter().copied().collect();
        assert_eq!(partials, [
            Partial { write: 2, to: 0, read: 0, at: 0 },
            Partial { write: 2, to: 0, read: 1, at: 0 },
            Partial { write: 1, to: 0, read: 0, at: 0 },
        ]);
    }

    #[test]
    fn read_elements_lower_to_the_parallel_list_and_none_to_an_empty_one() {
        let mut builder = ShapeBuilder::new();
        let array = builder.discrete_pin(DiscretePinSpecification::new("memory", &BYTE, Linkage::private()).element_count(4));
        let clock = builder.event_pin(EventPinSpecification::new("clock", Linkage::private()));
        let mut elements = ReactionSpecification::new("elements");
        elements.triggered_by(clock);
        elements.read::<u8>(Read::discrete_pin_value(array).element(3));
        elements.read::<u8>(Read::event_pin_fired(clock));
        elements.read::<[u8; 32]>(Read::discrete_pin_value(array).whole_array());
        builder.reaction(elements);
        let mut plain = ReactionSpecification::new("plain");
        plain.read::<u8>(Read::event_pin_fired(clock));
        builder.reaction(plain);
        let lowered = Lowered::of(&builder);
        let of = |reaction: usize| lowered.shape().reactions.get(reaction).expect("a reaction").elements.iter().copied().collect::<Vec<u64>>();
        assert_eq!(of(0), [3, 0, Read::WHOLE_ARRAY]);
        assert!(of(1).is_empty());
    }

    #[test]
    fn the_fired_aspect_of_an_event_pin_lowers_to_its_changed_part_read_and_written() {
        let mut builder = ShapeBuilder::new();
        builder.event_pin(EventPinSpecification::new("other", Linkage::private()));
        let fired = builder.event_pin(EventPinSpecification::new("fired", Linkage::private()));
        let mut function = FunctionSpecification::new("relay");
        function.read::<u8>(Read::event_pin_fired(fired));
        function.write::<u8>(Write::event_pin_fired(fired));
        builder.function(function);
        let lowered = Lowered::of(&builder);
        let function = lowered.shape().functions.get(0).expect("a function");
        assert_eq!(function.reads.get(0).copied(), Some(Lowered::cell(cell::PIN, 1, part::CHANGED)));
        assert_eq!(function.writes.get(0).copied(), Some(Lowered::cell(cell::PIN, 1, part::CHANGED)));
    }

    #[test]
    fn a_parameter_lowers_to_the_pin_a_value_names_in_the_order_it_was_declared() {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let resistance = builder.discrete_pin(DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(&[0; 8]));
        let gain = builder.discrete_pin(DiscretePinSpecification::new("gain", &F64, Linkage::parameter()));
        let mut function = FunctionSpecification::new("uses");
        function.read::<f64>(Read::discrete_pin_value(resistance));
        function.read::<f64>(Read::discrete_pin_value(gain));
        builder.function(function);
        let lowered = Lowered::of(&builder);
        assert_eq!((lowered.pin(0).name.as_str(), lowered.pin(0).role), ("r", role::PARAM));
        assert_eq!((lowered.pin(1).name.as_str(), lowered.pin(1).role), ("gain", role::PARAM));
        let reads: Vec<u32> = lowered.shape().functions.get(0).expect("a function").reads.iter().map(|read| read.index).collect();
        assert_eq!(reads, [0, 1]);
    }

    #[test]
    fn a_commit_site_lowers_to_a_statement_on_its_target_an_array_one_on_the_array_pin() {
        let mut builder = ShapeBuilder::new();
        let memory = builder.discrete_pin(DiscretePinSpecification::new("memory", &BYTE, Linkage::private()).element_count(4));
        let single = builder.discrete_pin(DiscretePinSpecification::new("single", &F64, Linkage::private()));
        let done = builder.event_pin(EventPinSpecification::new("done", Linkage::private()));
        let mut reaction = ReactionSpecification::new("store");
        reaction.triggered_by(done);
        reaction.commit_site(CommitSiteSpecification::discrete_pin(memory, 0, 1).replaces_pending());
        reaction.commit_site(CommitSiteSpecification::discrete_pin(single, 4, 4));
        reaction.commit_site(CommitSiteSpecification::event_pin(done));
        builder.reaction(reaction);
        let lowered = Lowered::of(&builder);
        let statements: Vec<(u32, u32, u32, u32)> = lowered
            .shape()
            .reactions
            .get(0)
            .expect("a reaction")
            .writes
            .iter()
            .map(|statement| (statement.pin, statement.offset, statement.len, statement.flags))
            .collect();
        assert_eq!(statements, [(0, 0, 1, statement_flag::REPLACE), (1, 4, 4, 0), (2, 0, 0, 0)]);
        assert_eq!((lowered.pin(0).count, lowered.pin(1).count), (4, 0));
    }

    #[test]
    fn a_typed_index_past_its_table_is_refused_by_name() {
        let mut builder = ShapeBuilder::new();
        builder.term(TermSpecification::new("current", TermOperator::Direct, TermEnd::Pin(ContinuousPinIndex::at(2)), TermEnd::Ground));
        assert_eq!(
            Lowering::of(&builder).err(),
            Some(ShapeRefused::IndexOutOfRange { entry: "term current".into(), table: "continuous_pins", position: 2 })
        );
        let mut builder = ShapeBuilder::new();
        let mut function = FunctionSpecification::new("reader");
        function.read::<f64>(Read::discrete_pin_value(DiscretePinIndex::at(0)));
        builder.function(function);
        let mut reaction = ReactionSpecification::new("listener");
        reaction.triggered_by(EventPinIndex::at(0));
        builder.reaction(reaction);
        assert_eq!(
            Lowering::of(&builder).err(),
            Some(ShapeRefused::IndexOutOfRange { entry: "function reader".into(), table: "discrete_pins", position: 0 })
        );
    }

    #[test]
    fn port_positions_with_a_gap_or_a_repeat_are_refused() {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(2)));
        assert_eq!(Lowering::of(&builder).err(), Some(ShapeRefused::PortPositions { positions: vec![0, 2] }));
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("r", &F64, Linkage::parameter()));
        builder.discrete_pin(DiscretePinSpecification::new("r", &F64, Linkage::parameter()));
        assert_eq!(Lowering::of(&builder).err(), Some(ShapeRefused::ParameterNamedTwice { name: "r".into() }));
    }
}
