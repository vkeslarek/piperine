//! The shape of a body as rows of the table file: the section `TableSection::SHAPE` of an owner is the calls that build
//! its `ShapeBuilder`, in the order the plan made them, one record each (an opcode, then its operands). A shape is data,
//! so it is kept out of the Rust source, where `rustc` would type check, borrow check and optimize one statement per row.
//!
//! A text is a reference into the byte area; a `f64` and a `u64` are two words, low first; a term end and a tolerance
//! source are the `value()` of the ABI. The discrete pins stay the rows of the pin section and are declared where
//! `DISCRETE_PINS` stands.

use piperine_abi::device::Fault;
use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, status};
use piperine_abi::shape::builder::ShapeBuilder;
use piperine_abi::shape::index::{
    ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, LimitIndex, OperatingPointVariableIndex, ReadPosition,
    SmallSignalSourceIndex, TermIndex, TraceIndex, WritePosition,
};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DelayInterpolation, EventPinSpecification,
    FunctionSpecification, LeastDelay, LimitSpecification, Linkage, OperatingPointVariableSpecification, Read, ReactionSpecification,
    SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, ToleranceSource,
    TraceSpecification, Write,
};

use super::tables::{LibraryTables, PinRows, RowTable, TableSection};

/// The opcode of each record of a shape section.
#[derive(Debug)]
pub struct ShapeRecord;

impl ShapeRecord {
    /// name, origin, unit, linkage (3), present mask, then hold, potential and flow tolerance where the mask holds them.
    pub const CONTINUOUS_PIN: u32 = 1;
    /// name, origin, linkage (3).
    pub const EVENT_PIN: u32 = 2;
    /// No operand: the pins of the owner's pin section.
    pub const DISCRETE_PINS: u32 = 3;
    /// name, origin, operator, positive, negative, state tolerance, maximum delay, the two compaction tolerances,
    /// interpolation.
    pub const TERM: u32 = 4;
    /// name, origin.
    pub const LIMIT: u32 = 5;
    /// name, origin, kind.
    pub const SMALL_SIGNAL_SOURCE: u32 = 6;
    /// name, origin, event pin, time tolerance, value tolerance.
    pub const CROSSING: u32 = 7;
    /// name, origin, layout.
    pub const OPERATING_POINT_VARIABLE: u32 = 8;
    /// name, origin, layout.
    pub const TRACE: u32 = 9;
    /// name, origin, owns the limit correction, the reads, the writes, the partials.
    pub const FUNCTION: u32 = 10;
    /// name, origin, irreversible, the triggering events, the reads, the commit sites.
    pub const REACTION: u32 = 11;
}

/// The words of one shape section, read in order.
struct ShapeCursor<'t, 'a> {
    tables: &'t LibraryTables<'a>,
    rows: RowTable,
    at: usize,
}

impl<'t, 'a> ShapeCursor<'t, 'a> {
    /// Whether every record has been read.
    fn is_done(&self) -> bool {
        self.at >= self.rows.count()
    }

    /// The next word.
    fn word(&mut self) -> Result<u32, Fault> {
        let word = self.rows.cell(self.at, 0)?;
        self.at += 1;
        Ok(word)
    }

    /// The next two words as one number.
    fn long(&mut self) -> Result<u64, Fault> {
        let low = self.word()?;
        Ok(u64::from(low) | (u64::from(self.word()?) << 32))
    }

    /// The next two words as a real.
    fn real(&mut self) -> Result<f64, Fault> {
        Ok(f64::from_bits(self.long()?))
    }

    /// The text the next word refers to.
    fn text(&mut self) -> Result<&'a str, Fault> {
        let offset = self.rows.cell_offset(self.at, 0);
        let reference = self.word()?;
        self.tables.text_at(reference, self.rows.section(), offset)
    }

    /// The fault of a record this runtime does not know.
    fn unknown(&self, what: &str, value: u32) -> Fault {
        Fault::new(status::FAULT, format!("the {} at offset {} names no {what}: {value}", self.rows.section(), self.rows.cell_offset(self.at.saturating_sub(1), 0)))
    }

    /// A linkage: kind, port position, optional.
    fn linkage(&mut self) -> Result<Linkage, Fault> {
        let (kind, port, optional) = (self.word()?, self.word()?, self.word()?);
        PinRows::linkage(kind, port, optional == 1).ok_or_else(|| self.unknown("linkage kind", kind))
    }

    /// A tolerance source.
    fn tolerance(&mut self) -> Result<ToleranceSource, Fault> {
        let value = self.word()?;
        Ok(if value == ToleranceSource::SESSION_DEFAULT { ToleranceSource::SessionDefault } else { ToleranceSource::Pin(DiscretePinIndex::at(value)) })
    }

    /// A term end.
    fn term_end(&mut self) -> Result<TermEnd, Fault> {
        let value = self.word()?;
        Ok(if value == TermEnd::GROUND { TermEnd::Ground } else { TermEnd::Pin(ContinuousPinIndex::at(value)) })
    }

    /// A layout's size, alignment and fields.
    fn layout(&mut self) -> Result<(u32, u32, Vec<ShapeField<'a>>), Fault> {
        let (size, align, count) = (self.word()?, self.word()?, self.word()?);
        let mut fields = Vec::new();
        for _ in 0..count {
            let name = self.text()?;
            let (leaf, offset, count) = (self.word()?, self.word()?, self.word()?);
            fields.push(ShapeField { name: Str::from_str(name), leaf, offset, count });
        }
        Ok((size, align, fields))
    }

    /// A read: aspect, index, element.
    fn read(&mut self) -> Result<Read, Fault> {
        let (aspect, index, element) = (self.word()?, self.word()?, self.long()?);
        let read = match aspect {
            1 => Read::continuous_pin_value(ContinuousPinIndex::at(index)),
            2 => Read::discrete_pin_value(DiscretePinIndex::at(index)),
            3 => Read::discrete_pin_previous(DiscretePinIndex::at(index)),
            4 => Read::discrete_pin_changed(DiscretePinIndex::at(index)),
            5 => Read::event_pin_fired(EventPinIndex::at(index)),
            8 => Read::limit_value(LimitIndex::at(index)),
            9 => Read::limit_previous(LimitIndex::at(index)),
            10 => Read::limit_age(LimitIndex::at(index)),
            12 => Read::small_signal_source_value(SmallSignalSourceIndex::at(index)),
            17 => Read::time(),
            18 => Read::frequency(),
            19 => Read::equilibrium(),
            20 => Read::minimum_conductance(),
            21 => Read::source_scale(),
            22 => Read::tick(),
            23 => Read::horizon(),
            25 => Read::term_kernel_lag(TermIndex::at(index)),
            29 => Read::term_output(TermIndex::at(index)),
            _ => return Err(self.unknown("read aspect", aspect)),
        };
        Ok(read.element(element))
    }

    /// A write: aspect, index.
    fn write(&mut self) -> Result<Write, Fault> {
        let (aspect, index) = (self.word()?, self.word()?);
        Ok(match aspect {
            2 => Write::discrete_pin_value(DiscretePinIndex::at(index)),
            5 => Write::event_pin_fired(EventPinIndex::at(index)),
            6 => Write::term_value(TermIndex::at(index)),
            7 => Write::term_delay(TermIndex::at(index)),
            8 => Write::limit_value(LimitIndex::at(index)),
            11 => Write::limit_proposed(LimitIndex::at(index)),
            13 => Write::small_signal_source_strength(SmallSignalSourceIndex::at(index)),
            14 => Write::crossing_value(CrossingIndex::at(index)),
            15 => Write::operating_point_variable_value(OperatingPointVariableIndex::at(index)),
            16 => Write::trace_record(TraceIndex::at(index)),
            24 => Write::step_bound(),
            26 => Write::term_kernel_value(TermIndex::at(index)),
            27 => Write::term_steady_gain(TermIndex::at(index)),
            28 => Write::term_response(TermIndex::at(index)),
            _ => return Err(self.unknown("write aspect", aspect)),
        })
    }

    /// A continuous pin.
    fn continuous_pin(&mut self, shape: &mut ShapeBuilder) -> Result<(), Fault> {
        let (name, origin, unit) = (self.text()?, self.text()?, self.text()?);
        let linkage = self.linkage()?;
        let present = self.word()?;
        let mut pin = ContinuousPinSpecification::new(name, linkage).origin(origin).unit(unit);
        if present & 1 != 0 {
            pin = pin.hold_potential(self.real()?);
        }
        if present & 2 != 0 {
            pin = pin.potential_tolerance(self.real()?);
        }
        if present & 4 != 0 {
            pin = pin.flow_tolerance(self.real()?);
        }
        shape.continuous_pin(pin);
        Ok(())
    }

    /// A term.
    fn term(&mut self, shape: &mut ShapeBuilder) -> Result<(), Fault> {
        let (name, origin) = (self.text()?, self.text()?);
        let operator = match self.word()? {
            value if value == TermOperator::Direct.value() => TermOperator::Direct,
            value if value == TermOperator::TimeDerivative.value() => TermOperator::TimeDerivative,
            value if value == TermOperator::Delay.value() => TermOperator::Delay,
            value if value == TermOperator::Convolution.value() => TermOperator::Convolution,
            value if value == TermOperator::LastAccepted.value() => TermOperator::LastAccepted,
            value => return Err(self.unknown("term operator", value)),
        };
        let (positive, negative) = (self.term_end()?, self.term_end()?);
        let mut term = TermSpecification::new(name, operator, positive, negative)
            .origin(origin)
            .state_tolerance(self.tolerance()?)
            .maximum_delay(self.tolerance()?)
            .compaction_relative_tolerance(self.tolerance()?)
            .compaction_absolute_tolerance(self.tolerance()?);
        term = term.interpolation(match self.word()? {
            value if value == DelayInterpolation::Linear.value() => DelayInterpolation::Linear,
            value if value == DelayInterpolation::Quadratic.value() => DelayInterpolation::Quadratic,
            value if value == DelayInterpolation::Mixed.value() => DelayInterpolation::Mixed,
            value => return Err(self.unknown("delay interpolation", value)),
        });
        shape.term(term);
        Ok(())
    }

    /// A small-signal source.
    fn source(&mut self, shape: &mut ShapeBuilder) -> Result<(), Fault> {
        let (name, origin) = (self.text()?, self.text()?);
        let kind = match self.word()? {
            value if value == SmallSignalSourceKind::Noise.value() => SmallSignalSourceKind::Noise,
            value if value == SmallSignalSourceKind::Stimulus.value() => SmallSignalSourceKind::Stimulus,
            value => return Err(self.unknown("small-signal source kind", value)),
        };
        shape.small_signal_source(SmallSignalSourceSpecification::new(name, kind).origin(origin));
        Ok(())
    }

    /// An operating-point variable or a trace, by `record`.
    fn value_row(&mut self, record: u32, shape: &mut ShapeBuilder) -> Result<(), Fault> {
        let (name, origin) = (self.text()?, self.text()?);
        let (size, align, fields) = self.layout()?;
        let layout = ShapeLayout { size, align, fields: List::from_slice(&fields) };
        if record == ShapeRecord::TRACE {
            shape.trace(TraceSpecification::new(name, &layout).origin(origin));
        } else {
            shape.operating_point_variable(OperatingPointVariableSpecification::new(name, &layout).origin(origin));
        }
        Ok(())
    }

    /// A function.
    fn function(&mut self, shape: &mut ShapeBuilder) -> Result<(), Fault> {
        let (name, origin) = (self.text()?, self.text()?);
        let mut function = FunctionSpecification::new(name).origin(origin);
        if self.word()? == 1 {
            function.owns_limit_correction();
        }
        for _ in 0..self.word()? {
            let read = self.read()?;
            function.read_bytes(read, self.word()?);
        }
        for _ in 0..self.word()? {
            let write = self.write()?;
            function.write_bytes(write, self.word()?);
        }
        for _ in 0..self.word()? {
            let (write, write_offset) = (self.word()?, self.word()?);
            let (read, read_offset) = (self.word()?, self.word()?);
            function.partial_at(WritePosition::at(write), write_offset, ReadPosition::at(read), read_offset);
        }
        shape.function(function);
        Ok(())
    }

    /// A reaction.
    fn reaction(&mut self, shape: &mut ShapeBuilder) -> Result<(), Fault> {
        let (name, origin) = (self.text()?, self.text()?);
        let mut reaction = ReactionSpecification::new(name).origin(origin);
        reaction.irreversible = self.word()? == 1;
        for _ in 0..self.word()? {
            reaction.triggered_by(EventPinIndex::at(self.word()?));
        }
        for _ in 0..self.word()? {
            let read = self.read()?;
            reaction.read_bytes(read, self.word()?);
        }
        for _ in 0..self.word()? {
            let target = self.write()?;
            let (offset, length, replaces) = (self.word()?, self.word()?, self.word()?);
            let mut site = CommitSiteSpecification::new(target, offset, length);
            let least_delay = self.word()?;
            if least_delay != LeastDelay::NO_LEAST_DELAY {
                site = site.minimum_delay(DiscretePinIndex::at(least_delay));
            }
            if replaces == 1 {
                site = site.replaces_pending();
            }
            reaction.commit_site(site);
        }
        shape.reaction(reaction);
        Ok(())
    }
}

impl ShapeRecord {
    /// Declares into `shape` every row of the shape `owner` has in `tables`, in the order the plan made them, so each row
    /// keeps its index. A record the runtime cannot read is a fault naming the section and the offset.
    pub fn declare(tables: &LibraryTables<'_>, owner: u32, shape: &mut ShapeBuilder) -> Result<(), Fault> {
        let rows = tables.rows(TableSection::new(owner, TableSection::SHAPE))?;
        let mut cursor = ShapeCursor { tables, rows, at: 0 };
        while !cursor.is_done() {
            match cursor.word()? {
                ShapeRecord::CONTINUOUS_PIN => cursor.continuous_pin(shape)?,
                ShapeRecord::EVENT_PIN => {
                    let (name, origin) = (cursor.text()?, cursor.text()?);
                    shape.event_pin(EventPinSpecification::new(name, cursor.linkage()?).origin(origin));
                }
                ShapeRecord::DISCRETE_PINS => tables.pins(owner)?.declare(shape),
                ShapeRecord::TERM => cursor.term(shape)?,
                ShapeRecord::LIMIT => {
                    let (name, origin) = (cursor.text()?, cursor.text()?);
                    shape.limit(LimitSpecification::new(name).origin(origin));
                }
                ShapeRecord::SMALL_SIGNAL_SOURCE => cursor.source(shape)?,
                ShapeRecord::CROSSING => {
                    let (name, origin) = (cursor.text()?, cursor.text()?);
                    let crossing = CrossingSpecification::new(name, EventPinIndex::at(cursor.word()?)).origin(origin);
                    shape.crossing(crossing.time_tolerance(cursor.tolerance()?).value_tolerance(cursor.tolerance()?));
                }
                record @ (ShapeRecord::OPERATING_POINT_VARIABLE | ShapeRecord::TRACE) => cursor.value_row(record, shape)?,
                ShapeRecord::FUNCTION => cursor.function(shape)?,
                ShapeRecord::REACTION => cursor.reaction(shape)?,
                record => return Err(cursor.unknown("record", record)),
            }
        }
        Ok(())
    }
}
