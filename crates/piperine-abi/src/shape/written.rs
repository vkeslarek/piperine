//! The shape a [`ShapeBuilder`] writes at `freeze`: the raw layout of the specification (ABI §3 to §7), and the
//! storage of everything it points to. Each string, byte string, field list and nested list lives in its own heap
//! box, written once; the tables are written last, so the raw view is complete when the shape is shared and nothing
//! moves until the last clone of the [`SharedShape`](crate::shape::builder::SharedShape) is dropped.

use std::marker::PhantomData;

use crate::raw::{
    Bytes, List, RawCommitSite, RawContinuousPin, RawCrossing, RawDiscretePin, RawEventPin, RawFunction, RawLimit, RawLinkage,
    RawOperatingPointVariable, RawPartial, RawRead, RawReaction, RawShape, RawSmallSignalSource, RawTerm, RawTrace, RawWrite, ShapeField,
    ShapeLayout, Str, commit_site_flag, function_flag, linkage_flag, reaction_flag,
};
use crate::shape::builder::ShapeBuilder;
use crate::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification,
    FunctionSpecification, LimitSpecification, Linkage, OperatingPointVariableSpecification, ReactionSpecification,
    SmallSignalSourceSpecification, TermSpecification, TraceSpecification, TypedRead, Write,
};

/// The owned text, bytes and field lists a raw shape points to.
#[derive(Debug, Default)]
pub(crate) struct ShapeStorage {
    /// Every name, origin and unit.
    texts: Vec<Box<str>>,
    /// Every initial value.
    bytes: Vec<Box<[u8]>>,
    /// The fields of every layout.
    fields: Vec<Box<[ShapeField<'static>]>>,
}

impl ShapeStorage {
    /// Stores a copy of `text` and returns a raw view of it.
    pub(crate) fn text(&mut self, text: &str) -> Str<'static> {
        if text.is_empty() {
            return Str::EMPTY;
        }
        let owned: Box<str> = text.into();
        let raw = Str { pointer: owned.as_ptr(), len: owned.len(), life: PhantomData };
        self.texts.push(owned);
        raw
    }

    /// Stores a copy of `bytes` and returns a raw view of it.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) -> Bytes<'static> {
        if bytes.is_empty() {
            return Bytes::EMPTY;
        }
        let owned: Box<[u8]> = bytes.into();
        let raw = Bytes { pointer: owned.as_ptr(), len: owned.len(), life: PhantomData };
        self.bytes.push(owned);
        raw
    }

    /// Stores a copy of a layout and its field names and returns its raw view.
    pub(crate) fn layout(&mut self, layout: &ShapeLayout<'_>) -> ShapeLayout<'static> {
        assert!(layout.fields.is_readable(), "a layout whose field list is unreadable (stride {})", layout.fields.stride());
        let fields: Vec<ShapeField<'static>> = layout
            .fields
            .iter()
            .map(|field| ShapeField { name: self.text(field.name.as_str()), leaf: field.leaf, offset: field.offset, count: field.count })
            .collect();
        let owned: Box<[ShapeField<'static>]> = fields.into();
        let list = List::detached(&owned);
        self.fields.push(owned);
        ShapeLayout { size: layout.size, align: layout.align, fields: list }
    }
}

/// The nested lists of the functions and the reactions, each in its own box.
#[derive(Debug, Default)]
struct CodeStorage {
    /// The reads of every function and reaction.
    reads: Vec<Box<[RawRead]>>,
    /// The writes of every function.
    writes: Vec<Box<[RawWrite]>>,
    /// The partials of every function.
    partials: Vec<Box<[RawPartial]>>,
    /// The triggering events of every reaction.
    triggering_events: Vec<Box<[u32]>>,
    /// The commit sites of every reaction.
    commit_sites: Vec<Box<[RawCommitSite]>>,
}

impl CodeStorage {
    /// Moves `items` into a box of `store` and returns a raw list over it.
    fn list<T: Copy>(store: &mut Vec<Box<[T]>>, items: Vec<T>) -> List<'static, T> {
        let owned: Box<[T]> = items.into();
        let list = List::detached(&owned);
        store.push(owned);
        list
    }
}

/// The eleven tables of a written shape, each in its own box.
#[derive(Debug, Default)]
struct TableStorage {
    /// The continuous pin table.
    continuous_pins: Box<[RawContinuousPin<'static>]>,
    /// The discrete pin table.
    discrete_pins: Box<[RawDiscretePin<'static>]>,
    /// The event pin table.
    event_pins: Box<[RawEventPin<'static>]>,
    /// The term table.
    terms: Box<[RawTerm<'static>]>,
    /// The limit table.
    limits: Box<[RawLimit<'static>]>,
    /// The small-signal source table.
    small_signal_sources: Box<[RawSmallSignalSource<'static>]>,
    /// The crossing table.
    crossings: Box<[RawCrossing<'static>]>,
    /// The operating-point variable table.
    operating_point_variables: Box<[RawOperatingPointVariable<'static>]>,
    /// The trace table.
    traces: Box<[RawTrace<'static>]>,
    /// The function table.
    functions: Box<[RawFunction<'static>]>,
    /// The reaction table.
    reactions: Box<[RawReaction<'static>]>,
}

/// A shape in the raw layout of the specification and the storage it points into. The `'static` of the raw view
/// never leaves it but as a borrow of the shape (`raw`).
#[derive(Debug)]
pub(crate) struct WrittenShape {
    /// The raw shape, pointing into the storage below.
    shape: RawShape<'static>,
    /// The tables.
    tables: TableStorage,
    /// The lists of the functions and the reactions.
    code: CodeStorage,
    /// The text, bytes and layouts.
    storage: ShapeStorage,
}

impl WrittenShape {
    /// The bit of `RawContinuousPin.present` for its hold potential.
    const HOLD_POTENTIAL: u32 = 1 << 0;
    /// The bit of `RawContinuousPin.present` for its potential tolerance.
    const POTENTIAL_TOLERANCE: u32 = 1 << 1;
    /// The bit of `RawContinuousPin.present` for its flow tolerance.
    const FLOW_TOLERANCE: u32 = 1 << 2;
    /// The bit of `RawDiscretePin.present` for its initial value.
    const INITIAL_VALUE: u32 = 1 << 0;
    /// The bit of `RawDiscretePin.present` for its element count.
    const ELEMENT_COUNT: u32 = 1 << 1;

    /// Writes every table of `builder` in the raw layout, each row at its index.
    pub(crate) fn of(builder: &ShapeBuilder) -> WrittenShape {
        let tables = builder.tables();
        let mut written = WrittenShape { shape: RawShape::empty(), tables: TableStorage::default(), code: CodeStorage::default(), storage: ShapeStorage::default() };
        written.tables.continuous_pins = tables.continuous_pins.iter().map(|pin| written.continuous_pin(pin)).collect();
        written.tables.discrete_pins = tables.discrete_pins.iter().map(|pin| written.discrete_pin(pin)).collect();
        written.tables.event_pins = tables.event_pins.iter().map(|pin| written.event_pin(pin)).collect();
        written.tables.terms = tables.terms.iter().map(|term| written.term(term)).collect();
        written.tables.limits = tables.limits.iter().map(|limit| written.limit(limit)).collect();
        written.tables.small_signal_sources = tables.small_signal_sources.iter().map(|source| written.small_signal_source(source)).collect();
        written.tables.crossings = tables.crossings.iter().map(|crossing| written.crossing(crossing)).collect();
        written.tables.operating_point_variables = tables.operating_point_variables.iter().map(|variable| written.operating_point_variable(variable)).collect();
        written.tables.traces = tables.traces.iter().map(|trace| written.trace(trace)).collect();
        written.tables.functions = tables.functions.iter().map(|function| written.function(function)).collect();
        written.tables.reactions = tables.reactions.iter().map(|reaction| written.reaction(reaction)).collect();
        written.shape = written.tables.shape();
        written
    }

    /// The raw shape. Valid while this `WrittenShape` lives.
    pub(crate) fn raw(&self) -> &RawShape<'_> {
        &self.shape
    }

    /// The raw shape as a pointer, as `create` and a device type hand it out.
    pub(crate) fn as_raw(&self) -> *const RawShape<'static> {
        &self.shape
    }

    /// The raw linkage of `linkage`.
    fn linkage(linkage: Linkage) -> RawLinkage {
        let flags = if linkage.is_optional() { linkage_flag::OPTIONAL } else { 0 };
        RawLinkage { linkage_kind: linkage.kind().value(), port_position: linkage.port_position(), flags }
    }

    /// `bit` when `value` is given, else 0.
    fn presence<T>(value: Option<T>, bit: u32) -> u32 {
        if value.is_some() { bit } else { 0 }
    }

    /// A row of the continuous pin table.
    fn continuous_pin(&mut self, pin: &ContinuousPinSpecification<'_>) -> RawContinuousPin<'static> {
        let present = Self::presence(pin.hold_potential, Self::HOLD_POTENTIAL)
            | Self::presence(pin.potential_tolerance, Self::POTENTIAL_TOLERANCE)
            | Self::presence(pin.flow_tolerance, Self::FLOW_TOLERANCE);
        RawContinuousPin {
            name: self.storage.text(pin.name),
            origin: self.storage.text(pin.origin),
            unit: self.storage.text(pin.unit),
            linkage: Self::linkage(pin.linkage),
            present,
            hold_potential: pin.hold_potential.unwrap_or(0.0),
            potential_tolerance: pin.potential_tolerance.unwrap_or(0.0),
            flow_tolerance: pin.flow_tolerance.unwrap_or(0.0),
        }
    }

    /// A row of the discrete pin table.
    fn discrete_pin(&mut self, pin: &DiscretePinSpecification<'_>) -> RawDiscretePin<'static> {
        let present = Self::presence(pin.initial_value, Self::INITIAL_VALUE) | Self::presence(pin.element_count, Self::ELEMENT_COUNT);
        RawDiscretePin {
            name: self.storage.text(pin.name),
            origin: self.storage.text(pin.origin),
            unit: self.storage.text(pin.unit),
            layout: self.storage.layout(pin.layout),
            linkage: Self::linkage(pin.linkage),
            present,
            flags: pin.flags,
            initial_value: pin.initial_value.map_or(Bytes::EMPTY, |bytes| self.storage.bytes(bytes)),
            element_count: pin.element_count.unwrap_or(0),
        }
    }

    /// A row of the event pin table.
    fn event_pin(&mut self, pin: &EventPinSpecification<'_>) -> RawEventPin<'static> {
        RawEventPin { name: self.storage.text(pin.name), origin: self.storage.text(pin.origin), linkage: Self::linkage(pin.linkage) }
    }

    /// A row of the term table.
    fn term(&mut self, term: &TermSpecification<'_>) -> RawTerm<'static> {
        RawTerm {
            name: self.storage.text(term.name),
            origin: self.storage.text(term.origin),
            operator: term.operator.value(),
            positive: term.positive.value(),
            negative: term.negative.value(),
            state_tolerance: term.state_tolerance.value(),
            maximum_delay: term.maximum_delay.value(),
            compaction_relative_tolerance: term.compaction_relative_tolerance.value(),
            compaction_absolute_tolerance: term.compaction_absolute_tolerance.value(),
            interpolation: term.interpolation.value(),
        }
    }

    /// A row of the limit table.
    fn limit(&mut self, limit: &LimitSpecification<'_>) -> RawLimit<'static> {
        RawLimit { name: self.storage.text(limit.name), origin: self.storage.text(limit.origin) }
    }

    /// A row of the small-signal source table.
    fn small_signal_source(&mut self, source: &SmallSignalSourceSpecification<'_>) -> RawSmallSignalSource<'static> {
        RawSmallSignalSource {
            name: self.storage.text(source.name),
            origin: self.storage.text(source.origin),
            small_signal_source_kind: source.kind.value(),
        }
    }

    /// A row of the crossing table.
    fn crossing(&mut self, crossing: &CrossingSpecification<'_>) -> RawCrossing<'static> {
        RawCrossing {
            name: self.storage.text(crossing.name),
            origin: self.storage.text(crossing.origin),
            event_pin: crossing.event_pin.position(),
            time_tolerance: crossing.time_tolerance.value(),
            value_tolerance: crossing.value_tolerance.value(),
        }
    }

    /// A row of the operating-point variable table.
    fn operating_point_variable(&mut self, variable: &OperatingPointVariableSpecification<'_>) -> RawOperatingPointVariable<'static> {
        RawOperatingPointVariable {
            name: self.storage.text(variable.name),
            origin: self.storage.text(variable.origin),
            layout: self.storage.layout(variable.layout),
        }
    }

    /// A row of the trace table.
    fn trace(&mut self, trace: &TraceSpecification<'_>) -> RawTrace<'static> {
        RawTrace { name: self.storage.text(trace.name), origin: self.storage.text(trace.origin), layout: self.storage.layout(trace.layout) }
    }

    /// The raw reads of a function or a reaction.
    fn reads(&mut self, reads: &[TypedRead]) -> List<'static, RawRead> {
        let raw = reads.iter().map(|typed| RawRead { aspect: typed.read.aspect().value(), index: typed.read.index(), element: typed.read.element_number() });
        CodeStorage::list(&mut self.code.reads, raw.collect())
    }

    /// The raw write of `write`.
    fn write(write: Write) -> RawWrite {
        RawWrite { aspect: write.aspect().value(), index: write.index() }
    }

    /// A row of the function table.
    fn function(&mut self, function: &FunctionSpecification<'_>) -> RawFunction<'static> {
        let writes = function.writes.iter().map(|typed| Self::write(typed.write)).collect();
        let partials = function
            .partials
            .iter()
            .map(|partial| RawPartial {
                write: partial.write.position(),
                write_offset: partial.write_offset,
                read: partial.read.position(),
                read_offset: partial.read_offset,
            })
            .collect();
        RawFunction {
            name: self.storage.text(function.name),
            origin: self.storage.text(function.origin),
            flags: if function.owns_limit_correction { function_flag::OWNS_LIMIT_CORRECTION } else { 0 },
            reads: self.reads(&function.reads),
            writes: CodeStorage::list(&mut self.code.writes, writes),
            partials: CodeStorage::list(&mut self.code.partials, partials),
        }
    }

    /// The raw commit site of `site`.
    fn commit_site(site: &CommitSiteSpecification) -> RawCommitSite {
        RawCommitSite {
            target: Self::write(site.target),
            offset: site.offset,
            length: site.length,
            flags: if site.replaces_pending { commit_site_flag::REPLACES_PENDING } else { 0 },
            minimum_delay: site.minimum_delay.value(),
        }
    }

    /// A row of the reaction table.
    fn reaction(&mut self, reaction: &ReactionSpecification<'_>) -> RawReaction<'static> {
        let events = reaction.triggering_events.iter().map(|event| event.position()).collect();
        let sites = reaction.commit_sites.iter().map(Self::commit_site).collect();
        RawReaction {
            name: self.storage.text(reaction.name),
            origin: self.storage.text(reaction.origin),
            flags: if reaction.irreversible { reaction_flag::IRREVERSIBLE } else { 0 },
            triggering_events: CodeStorage::list(&mut self.code.triggering_events, events),
            reads: self.reads(&reaction.reads),
            commit_sites: CodeStorage::list(&mut self.code.commit_sites, sites),
        }
    }
}

impl TableStorage {
    /// The raw shape over the tables.
    fn shape(&self) -> RawShape<'static> {
        RawShape {
            size: size_of::<RawShape>() as u32,
            continuous_pins: List::detached(&self.continuous_pins),
            discrete_pins: List::detached(&self.discrete_pins),
            event_pins: List::detached(&self.event_pins),
            terms: List::detached(&self.terms),
            limits: List::detached(&self.limits),
            small_signal_sources: List::detached(&self.small_signal_sources),
            crossings: List::detached(&self.crossings),
            operating_point_variables: List::detached(&self.operating_point_variables),
            traces: List::detached(&self.traces),
            functions: List::detached(&self.functions),
            reactions: List::detached(&self.reactions),
        }
    }
}
