//! The reading view: a shape read in the vocabulary of the specification. A consumer reads the eleven tables as the
//! specifications an author gives the builder, each row at its typed index; the kind of each function; and the byte
//! length of any read and write.
//!
//! The view reads any raw shape, the builder's or a foreign producer's, before or without the validator: a list it
//! cannot read, or a constant the contract does not have, is refused by entry, never read as something else.

use std::fmt;

use crate::function_kind::FunctionKind;
use crate::raw::{
    List, RawCommitSite, RawContinuousPin, RawCrossing, RawDiscretePin, RawEventPin, RawFunction, RawLinkage, RawPartial, RawRead, RawReaction,
    RawShape, RawTerm, RawWrite, NO_LEAST_DELAY, SESSION_DEFAULT, commit_site_flag, function_flag, linkage_flag, reaction_flag,
};
use crate::shape::builder::{AspectLengths, SizedRows};
use crate::shape::write_floats::WriteFloats;
use crate::validate::aspect_facts::AspectFacts;
use crate::shape::index::{
    ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, LimitIndex, OperatingPointVariableIndex, ReactionIndex,
    ReadPosition, SmallSignalSourceIndex, TermIndex, TraceIndex, WritePosition,
};
use crate::shape::specification::{LeastDelay, 
    Aspect, CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification,
    FunctionSpecification, LimitSpecification, Linkage, LinkageKind, OperatingPointVariableSpecification, PartialSpecification, Read,
    ReactionSpecification, ShapeTables, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, DelayInterpolation,
    ToleranceSource, TraceSpecification, TypedRead, TypedWrite, Write,
};

/// A raw shape the view cannot read in the vocabulary of the specification: a list it cannot read, or a constant the
/// contract does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadableShape {
    /// The entry, as `continuous pin p`, `function f` or `reaction r`, or the list of the shape.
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

/// A shape read in the vocabulary of the specification: the eleven tables, each row at its typed index.
#[derive(Clone, Debug)]
pub struct ShapeView<'a> {
    /// The raw shape read.
    raw: &'a RawShape<'a>,
    /// The eleven tables read.
    tables: ShapeTables<'a>,
}

impl<'a> ShapeView<'a> {
    /// The bit of `RawContinuousPin.present` for each of its optional fields, in field order.
    const CONTINUOUS_PRESENT: [u32; 3] = [1 << 0, 1 << 1, 1 << 2];

    /// The bit of `RawDiscretePin.present` for its initial value, then for its element count.
    const DISCRETE_PRESENT: [u32; 2] = [1 << 0, 1 << 1];

    /// Reads `raw` in the vocabulary of the specification; refuses a list it cannot read or a constant the contract
    /// does not have, by the entry that holds it.
    pub fn of(raw: &'a RawShape<'a>) -> Result<ShapeView<'a>, UnreadableShape> {
        let tables = ShapeTables {
            continuous_pins: Self::rows(&raw.continuous_pins, "continuous_pins", Self::continuous_pin)?,
            discrete_pins: Self::rows(&raw.discrete_pins, "discrete_pins", Self::discrete_pin)?,
            event_pins: Self::rows(&raw.event_pins, "event_pins", Self::event_pin)?,
            terms: Self::rows(&raw.terms, "terms", Self::term)?,
            limits: Self::rows(&raw.limits, "limits", |limit| Ok(LimitSpecification { name: limit.name.as_str(), origin: limit.origin.as_str() }))?,
            small_signal_sources: Self::rows(&raw.small_signal_sources, "small_signal_sources", |source| {
                let kind = SmallSignalSourceKind::of(source.small_signal_source_kind).ok_or_else(|| {
                    Self::unknown(&format!("small-signal source {}", source.name.as_str()), "small-signal source kind", source.small_signal_source_kind)
                })?;
                Ok(SmallSignalSourceSpecification { name: source.name.as_str(), origin: source.origin.as_str(), kind })
            })?,
            crossings: Self::rows(&raw.crossings, "crossings", Self::crossing)?,
            operating_point_variables: Self::rows(&raw.operating_point_variables, "operating_point_variables", |variable| {
                Ok(OperatingPointVariableSpecification { name: variable.name.as_str(), origin: variable.origin.as_str(), layout: &variable.layout })
            })?,
            traces: Self::rows(&raw.traces, "traces", |trace| {
                Ok(TraceSpecification { name: trace.name.as_str(), origin: trace.origin.as_str(), layout: &trace.layout })
            })?,
            functions: Vec::new(),
            reactions: Vec::new(),
        };
        let mut view = ShapeView { raw, tables };
        view.tables.functions = Self::rows(&raw.functions, "functions", |function| view.function(function))?;
        view.tables.reactions = Self::rows(&raw.reactions, "reactions", |reaction| view.reaction(reaction))?;
        Ok(view)
    }

    // ─── What a consumer reads ──────────────────────────────────────────────

    /// The raw shape the view reads.
    pub fn raw(&self) -> &'a RawShape<'a> {
        self.raw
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

    /// Where the floating-point values of a write of `write` are (ABI §7.1).
    pub fn write_floats(&self, write: Write) -> WriteFloats {
        let (stride, leaves) = AspectFacts::bytes(self.raw, write.aspect().value(), write.index(), false).floats();
        WriteFloats { stride, leaves }
    }

    // ─── Reading ─────────────────────────────────────────────────────────────

    /// Reads every row of `list`, the table `table`, with `read`; refuses a list it cannot read.
    fn rows<T: 'a, R>(list: &List<'a, T>, table: &str, read: impl FnMut(&'a T) -> Result<R, UnreadableShape>) -> Result<Vec<R>, UnreadableShape> {
        if !list.is_readable() {
            return Err(UnreadableShape::of(table, format!("the list cannot be read (stride {})", list.stride())));
        }
        list.iter().map(read).collect()
    }

    /// The refusal of a constant of a group the contract does not have.
    fn unknown(entry: &str, group: &str, value: u32) -> UnreadableShape {
        UnreadableShape::of(entry, format!("the {group} {value} is not one of the contract"))
    }

    /// The linkage of a pin.
    fn linkage(linkage: &RawLinkage, entry: &str) -> Result<Linkage, UnreadableShape> {
        let kind = LinkageKind::of(linkage.linkage_kind).ok_or_else(|| Self::unknown(entry, "linkage kind", linkage.linkage_kind))?;
        Ok(Linkage::held(kind, linkage.port_position, linkage.flags & linkage_flag::OPTIONAL != 0))
    }

    /// `value` when the presence bit `bit` of `present` is set.
    fn present<T>(present: u32, bit: u32, value: T) -> Option<T> {
        (present & bit != 0).then_some(value)
    }

    /// A row of the continuous pin table.
    fn continuous_pin(pin: &'a RawContinuousPin<'a>) -> Result<ContinuousPinSpecification<'a>, UnreadableShape> {
        let [hold, potential, flow] = Self::CONTINUOUS_PRESENT;
        Ok(ContinuousPinSpecification {
            name: pin.name.as_str(),
            origin: pin.origin.as_str(),
            unit: pin.unit.as_str(),
            linkage: Self::linkage(&pin.linkage, &format!("continuous pin {}", pin.name.as_str()))?,
            hold_potential: Self::present(pin.present, hold, pin.hold_potential),
            potential_tolerance: Self::present(pin.present, potential, pin.potential_tolerance),
            flow_tolerance: Self::present(pin.present, flow, pin.flow_tolerance),
        })
    }

    /// A row of the discrete pin table.
    fn discrete_pin(pin: &'a RawDiscretePin<'a>) -> Result<DiscretePinSpecification<'a>, UnreadableShape> {
        let [initial, count] = Self::DISCRETE_PRESENT;
        Ok(DiscretePinSpecification {
            name: pin.name.as_str(),
            origin: pin.origin.as_str(),
            unit: pin.unit.as_str(),
            layout: &pin.layout,
            linkage: Self::linkage(&pin.linkage, &format!("discrete pin {}", pin.name.as_str()))?,
            flags: pin.flags,
            initial_value: Self::present(pin.present, initial, pin.initial_value.as_slice()),
            element_count: Self::present(pin.present, count, pin.element_count),
        })
    }

    /// A row of the event pin table.
    fn event_pin(pin: &'a RawEventPin<'a>) -> Result<EventPinSpecification<'a>, UnreadableShape> {
        let linkage = Self::linkage(&pin.linkage, &format!("event pin {}", pin.name.as_str()))?;
        Ok(EventPinSpecification { name: pin.name.as_str(), origin: pin.origin.as_str(), linkage })
    }

    /// The end of a term: the reference node for `GROUND`.
    fn term_end(value: u32) -> TermEnd {
        if value == TermEnd::GROUND { TermEnd::Ground } else { TermEnd::Pin(ContinuousPinIndex::at(value)) }
    }

    /// A tolerance or bound: the session's own for `SESSION_DEFAULT`.
    fn tolerance(value: u32) -> ToleranceSource {
        if value == SESSION_DEFAULT { ToleranceSource::SessionDefault } else { ToleranceSource::Pin(DiscretePinIndex::at(value)) }
    }

    /// The promise of a commit site: none for `NO_LEAST_DELAY`.
    fn least_delay(value: u32) -> LeastDelay {
        if value == NO_LEAST_DELAY { LeastDelay::NotPromised } else { LeastDelay::Pin(DiscretePinIndex::at(value)) }
    }

    /// A row of the term table.
    fn term(term: &'a RawTerm<'a>) -> Result<TermSpecification<'a>, UnreadableShape> {
        let entry = format!("term {}", term.name.as_str());
        Ok(TermSpecification {
            name: term.name.as_str(),
            origin: term.origin.as_str(),
            operator: TermOperator::of(term.operator).ok_or_else(|| Self::unknown(&entry, "term operator", term.operator))?,
            positive: Self::term_end(term.positive),
            negative: Self::term_end(term.negative),
            state_tolerance: Self::tolerance(term.state_tolerance),
            maximum_delay: Self::tolerance(term.maximum_delay),
            compaction_relative_tolerance: Self::tolerance(term.compaction_relative_tolerance),
            compaction_absolute_tolerance: Self::tolerance(term.compaction_absolute_tolerance),
            interpolation: DelayInterpolation::of(term.interpolation).ok_or_else(|| Self::unknown(&entry, "delay interpolation", term.interpolation))?,
        })
    }

    /// A row of the crossing table.
    fn crossing(crossing: &'a RawCrossing<'a>) -> Result<CrossingSpecification<'a>, UnreadableShape> {
        Ok(CrossingSpecification {
            name: crossing.name.as_str(),
            origin: crossing.origin.as_str(),
            event_pin: EventPinIndex::at(crossing.event_pin),
            time_tolerance: Self::tolerance(crossing.time_tolerance),
            value_tolerance: Self::tolerance(crossing.value_tolerance),
        })
    }

    /// The aspect of a read or write at `position`; refuses a constant the contract does not have.
    fn aspect(value: u32, entry: &str, access: &str, position: usize) -> Result<Aspect, UnreadableShape> {
        Aspect::of(value).ok_or_else(|| UnreadableShape::of(entry, format!("{access} {position} names the aspect {value}, which is not one of the contract")))
    }

    /// The reads of an entry, each typed with its aspect's byte length (0 where the row it names does not exist).
    fn reads(&self, reads: &List<'a, RawRead>, entry: &str) -> Result<Vec<TypedRead>, UnreadableShape> {
        let reads: Vec<&RawRead> = Self::rows(reads, entry, Ok)?;
        let typed = reads.iter().enumerate().map(|(position, raw)| {
            let read = Read { aspect: Self::aspect(raw.aspect, entry, "read", position)?, index: raw.index, element: raw.element };
            Ok(TypedRead { read, byte_length: self.read_length(read).unwrap_or(0) })
        });
        typed.collect()
    }

    /// The write of a raw write.
    fn write_of(raw: &RawWrite, entry: &str, access: &str, position: usize) -> Result<Write, UnreadableShape> {
        Ok(Write { aspect: Self::aspect(raw.aspect, entry, access, position)?, index: raw.index })
    }

    /// A row of the function table.
    fn function(&self, function: &'a RawFunction<'a>) -> Result<FunctionSpecification<'a>, UnreadableShape> {
        let entry = format!("function {}", function.name.as_str());
        let writes: Vec<&RawWrite> = Self::rows(&function.writes, &entry, Ok)?;
        let writes = writes.iter().enumerate().map(|(position, raw)| {
            let write = Self::write_of(raw, &entry, "write", position)?;
            Ok(TypedWrite { write, byte_length: self.write_length(write).unwrap_or(0) })
        });
        let partials = Self::rows(&function.partials, &entry, |partial: &RawPartial| {
            Ok(PartialSpecification {
                write: WritePosition::at(partial.write),
                write_offset: partial.write_offset,
                read: ReadPosition::at(partial.read),
                read_offset: partial.read_offset,
            })
        })?;
        Ok(FunctionSpecification {
            name: function.name.as_str(),
            origin: function.origin.as_str(),
            owns_limit_correction: function.flags & function_flag::OWNS_LIMIT_CORRECTION != 0,
            reads: self.reads(&function.reads, &entry)?,
            writes: writes.collect::<Result<_, _>>()?,
            partials,
        })
    }

    /// A commit site of a reaction.
    fn commit_site(site: &RawCommitSite, entry: &str, position: usize) -> Result<CommitSiteSpecification, UnreadableShape> {
        Ok(CommitSiteSpecification {
            target: Self::write_of(&site.target, entry, "commit site", position)?,
            offset: site.offset,
            length: site.length,
            replaces_pending: site.flags & commit_site_flag::REPLACES_PENDING != 0,
            minimum_delay: Self::least_delay(site.minimum_delay),
        })
    }

    /// A row of the reaction table.
    fn reaction(&self, reaction: &'a RawReaction<'a>) -> Result<ReactionSpecification<'a>, UnreadableShape> {
        let entry = format!("reaction {}", reaction.name.as_str());
        let events = Self::rows(&reaction.triggering_events, &entry, |event: &u32| Ok(EventPinIndex::at(*event)))?;
        let sites: Vec<&RawCommitSite> = Self::rows(&reaction.commit_sites, &entry, Ok)?;
        let sites = sites.iter().enumerate().map(|(position, site)| Self::commit_site(site, &entry, position));
        Ok(ReactionSpecification {
            name: reaction.name.as_str(),
            origin: reaction.origin.as_str(),
            irreversible: reaction.flags & reaction_flag::IRREVERSIBLE != 0,
            triggering_events: events,
            reads: self.reads(&reaction.reads, &entry)?,
            commit_sites: sites.collect::<Result<_, _>>()?,
        })
    }
}

impl SizedRows for ShapeView<'_> {
    fn discrete_pin_size(&self, row: usize) -> Option<u32> {
        self.raw.discrete_pins.get(row).map(|pin| pin.layout.size)
    }

    fn small_signal_source_kind(&self, row: usize) -> Option<SmallSignalSourceKind> {
        self.raw.small_signal_sources.get(row).and_then(|source| SmallSignalSourceKind::of(source.small_signal_source_kind))
    }

    fn operating_point_variable_size(&self, row: usize) -> Option<u32> {
        self.raw.operating_point_variables.get(row).map(|variable| variable.layout.size)
    }

    fn trace_size(&self, row: usize) -> Option<u32> {
        self.raw.traces.get(row).map(|trace| trace.layout.size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{BIT, BYTE, F64, HIGH};
    use crate::raw::RawArrayView;
    use crate::shape::builder::ShapeBuilder;
    use crate::raw::{RawRead, aspect};
    use crate::shape::written::WrittenShape;
    use crate::shape::specification::{
        CrossingSpecification, DiscretePinFlag, LimitSpecification, OperatingPointVariableSpecification, SmallSignalSourceSpecification, TermSpecification,
        TraceSpecification,
    };

    /// A builder written without the validator, so one test can hold rows no single device would.
    struct Written {
        written: WrittenShape,
    }

    impl Written {
        fn of(builder: &ShapeBuilder) -> Written {
            Written { written: WrittenShape::of(builder) }
        }

        fn view(&self) -> ShapeView<'_> {
            ShapeView::of(self.written.raw()).expect("the view reads the shape")
        }

        /// The view of the written builder reads back every table as the builder was given it.
        fn reads_back(builder: &ShapeBuilder) {
            let written = Written::of(builder);
            assert_eq!(written.view().tables(), &builder.tables());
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
            Linkage::analysis_dc_sweep(),
            Linkage::start().optional(),
            Linkage::settle(),
            Linkage::session_parameter(),
        ];
        for linkage in globals {
            builder.discrete_pin(DiscretePinSpecification::new("global", &F64, linkage));
        }
        builder.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        Written::reads_back(&builder);
    }

    #[test]
    fn the_analog_tables_read_back() {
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
        Written::reads_back(&builder);
    }

    #[test]
    fn an_analog_function_reads_back_with_its_strength_and_its_partials() {
        let builder = Written::analog_function_builder();
        Written::reads_back(&builder);
        let written = Written::of(&builder);
        let view = written.view();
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
        sample.commit_site(CommitSiteSpecification::discrete_pin(stored, 0, 8).replaces_pending().minimum_delay(stored));
        sample.commit_site(CommitSiteSpecification::new(Write::discrete_pin_value(bank), 8, 8));
        sample.commit_site(CommitSiteSpecification::event_pin(fall));
        sample.irreversible();
        builder.reaction(sample);
        Written::reads_back(&builder);
        let written = Written::of(&builder);
        let view = written.view();
        assert_eq!(view.function_kind(FunctionIndex::at(0)), Some(FunctionKind::Digital));
        assert_eq!(view.read_length(Read::discrete_pin_value(bank).whole_array()), Some(size_of::<RawArrayView>() as u32));
        assert_eq!(view.read_length(Read::discrete_pin_value(DiscretePinIndex::at(3))), None);
    }

    #[test]
    fn the_tables_iterate_each_row_with_its_index() {
        let builder = Written::analog_function_builder();
        let written = Written::of(&builder);
        let view = written.view();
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
    }

    #[test]
    fn a_constant_the_contract_does_not_have_is_refused_by_the_entry_that_holds_it() {
        let mut builder = ShapeBuilder::new();
        builder.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        let mut function = FunctionSpecification::new("f");
        function.read::<f64>(Read::time());
        builder.function(function);
        let written = WrittenShape::of(&builder);
        let mut raw = *written.raw();
        let mut pins = [*raw.event_pins.get(0).expect("one event pin")];
        pins[0].linkage.linkage_kind = 99;
        raw.event_pins = crate::raw::List::from_slice(&pins);
        assert_eq!(ShapeView::of(&raw).expect_err("kind 99").to_string(), "event pin tick: the linkage kind 99 is not one of the contract");
        let mut raw = *written.raw();
        let reads = [RawRead { aspect: aspect::TERM_OUTPUT + 1, index: 0, element: 0 }];
        let mut functions = [*raw.functions.get(0).expect("one function")];
        functions[0].reads = crate::raw::List::from_slice(&reads);
        raw.functions = crate::raw::List::from_slice(&functions);
        let refused = ShapeView::of(&raw).expect_err("aspect 29");
        assert_eq!((refused.entry.as_str(), refused.reason.as_str()), ("function f", "read 0 names the aspect 30, which is not one of the contract"));
    }
}
